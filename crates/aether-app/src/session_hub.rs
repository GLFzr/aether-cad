//! WP-19.1 — the `SessionHub`: one authoritative in-memory state for every open document, one
//! unified Undo/Redo transaction stack, and one event bus the GUI subscribes to.
//!
//! ## Why this module exists
//!
//! Before WP-19.1 the HTTP server held a single coarse `Mutex<AetherMcpServer>` (`server.rs:42`) and
//! nothing else: a second process (`aether eval`) evaluated in its own private workspace, so a
//! running `serve` was **completely unaware** of it, and there was no way for a terminal or an AI to
//! ask the GUI to change its camera, or for the GUI to tell the CLI which faces the human had
//! clicked. This module is the missing third party:
//!
//! ```text
//!   CLI / AI ──HTTP──┐
//!                    ├──► SessionHub ──SSE──► GUI (EventSource)
//!   GUI (mouse) ─HTTP┘        │
//!                             └── documents, undo/redo, ui mirror, jobs
//! ```
//!
//! ## The three contracts this file owns
//!
//! 1. **One document model, not two.** [`DocumentState`] is the only place a document's source,
//!    timeline summary, selection, active stage and dirty flag live. The GUI's tabs and the CLI's
//!    `--live` edits both address the same record by `doc_id`.
//! 2. **One Undo/Redo stack.** [`SessionHub::push_transaction`] is the *only* way history grows, and
//!    [`SessionHub::undo`] / [`SessionHub::redo`] are the only ways it moves. A `Ctrl+Z` in the GUI
//!    and a `aether ui undo` in a terminal therefore cannot disagree — they are the same call.
//!    Undoing restores the *source string*; the caller re-evaluates it through the kernel, so the
//!    restored timeline is the kernel's own result rather than a cached copy that could go stale.
//! 3. **One event stream.** Every mutation publishes a typed [`SessionEvent`] to every subscriber.
//!    `seq` is a hub-wide monotone counter, so a reconnecting client can tell "nothing happened"
//!    from "I missed something".
//!
//! ## What is deliberately *not* here
//!
//! No geometry: this module never touches a kernel. It stores the source string and the kernel's own
//! summary of what that source produced. That keeps the hub cheap enough to sit in front of
//! `/api/health` (the health route never takes this lock) and keeps "what the document is" in one
//! place instead of being derived twice.
//!
//! No new crate dependency: `std::sync`, `std::net`-free, `std::time` and the crate's own
//! dependency-free SHA-256 (`crate::sha256`) are the whole budget.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

/// The document a request belongs to when it does not name one.
pub const DEFAULT_DOC_ID: &str = "default";

/// How long `POST /api/ui/command` waits for the client's `POST /api/ui/ack` (plan: 5 s).
pub const ACK_TIMEOUT: Duration = Duration::from_secs(5);

/// Milliseconds since the Unix epoch (0 if the clock is before it — never panics).
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().min(u128::from(u64::MAX)) as u64)
        .unwrap_or(0)
}

/// A per-process monotone counter, so two tokens generated in the same millisecond still differ.
static ENTROPY_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// A 32-hex-character session token.
///
/// Entropy sources: the pid, the wall clock in nanoseconds, a per-process counter, and two
/// `RandomState` instances (whose SipHash keys come from the OS). SHA-256 of their concatenation is
/// the token, so this needs no RNG crate — and the value is never derived from anything a client can
/// observe.
pub fn new_session_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut state_a = std::collections::hash_map::RandomState::new().build_hasher();
    state_a.write_u64(now_ms());
    let seed_a = state_a.finish();
    let mut state_b = std::collections::hash_map::RandomState::new().build_hasher();
    state_b.write_u64(seed_a);
    let seed_b = state_b.finish();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let sequence = ENTROPY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let material = format!(
        "aether-session|{}|{}|{}|{}|{}",
        std::process::id(),
        nanos,
        sequence,
        seed_a,
        seed_b
    );
    crate::sha256::hex(material.as_bytes())[..32].to_string()
}

/// The default discovery record: `~/.aether/sessions/active.json`.
///
/// `AETHER_SESSION_FILE` overrides the whole path (tests, and any tool that wants its own session
/// directory). `HOME` (unix) / `USERPROFILE` (windows) locate the home directory; with neither set
/// the record is disabled and the hub says so instead of guessing a path.
pub fn default_session_file() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("AETHER_SESSION_FILE") {
        if !explicit.is_empty() {
            return Some(PathBuf::from(explicit));
        }
    }
    let home = std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .or_else(|| std::env::var_os("USERPROFILE").filter(|value| !value.is_empty()))?;
    Some(PathBuf::from(home).join(".aether").join("sessions").join("active.json"))
}

// ---------------------------------------------------------------------------
// The UI mirror the GUI reports
// ---------------------------------------------------------------------------

/// The viewport/selection mirror the GUI owns and the CLI reads.
///
/// Every field is what the plan names (`camera_pose`, `display_style`, `stage`, `active_tab`,
/// `selected_tnp_ids`, `sketch_dof`, `open_panels`). `camera_pose` is kept as an opaque JSON object
/// on purpose: WP-19.1 does not know which camera model WP-19.2's viewport will ship, so it forwards
/// exactly what the client reported rather than inventing a schema and dropping unknown keys.
#[derive(Debug, Clone, PartialEq)]
pub struct UiStateMirror {
    pub camera_pose: Value,
    pub display_style: String,
    pub stage: String,
    pub active_tab: String,
    pub selected_tnp_ids: Vec<String>,
    pub sketch_dof: Option<i64>,
    pub open_panels: Vec<String>,
}

impl Default for UiStateMirror {
    fn default() -> Self {
        Self {
            camera_pose: json!({ "view": "iso", "position": [1.0, 1.0, 1.0], "target": [0.0, 0.0, 0.0] }),
            display_style: "shaded_edges".to_string(),
            stage: "modeling".to_string(),
            active_tab: DEFAULT_DOC_ID.to_string(),
            selected_tnp_ids: Vec::new(),
            sketch_dof: None,
            open_panels: Vec::new(),
        }
    }
}

impl UiStateMirror {
    /// Merge the fields a client actually sent over the current mirror.
    ///
    /// * an **absent** key keeps the current value (`POST /api/ui/state` from a client that only
    ///   knows about the camera must not silently reset the display style);
    /// * a key that is present but of the wrong type is an error naming the field — a mirror is only
    ///   worth anything if it is what the client really reported;
    /// * `selected_tnp_ids` and `open_panels` are replaced wholesale (a selection is a set, not a
    ///   patch), which is how a GUI reports "everything is deselected".
    pub fn merge(&mut self, patch: &Value) -> Result<(), String> {
        let Value::Object(fields) = patch else {
            return Err("ui_state must be a JSON object".to_string());
        };
        if let Some(camera) = fields.get("camera_pose") {
            if !camera.is_object() && !camera.is_null() {
                return Err("ui_state.camera_pose must be an object".to_string());
            }
            self.camera_pose = camera.clone();
        }
        if let Some(style) = fields.get("display_style") {
            self.display_style = style
                .as_str()
                .ok_or_else(|| "ui_state.display_style must be a string".to_string())?
                .to_string();
        }
        if let Some(stage) = fields.get("stage") {
            self.stage = stage
                .as_str()
                .ok_or_else(|| "ui_state.stage must be a string".to_string())?
                .to_string();
        }
        if let Some(tab) = fields.get("active_tab") {
            self.active_tab = tab
                .as_str()
                .ok_or_else(|| "ui_state.active_tab must be a string".to_string())?
                .to_string();
        }
        if let Some(selection) = fields.get("selected_tnp_ids") {
            self.selected_tnp_ids = string_list(selection, "ui_state.selected_tnp_ids")?;
        }
        if let Some(panels) = fields.get("open_panels") {
            self.open_panels = string_list(panels, "ui_state.open_panels")?;
        }
        if let Some(dof) = fields.get("sketch_dof") {
            self.sketch_dof = if dof.is_null() {
                None
            } else {
                Some(dof.as_i64().ok_or_else(|| {
                    "ui_state.sketch_dof must be an integer or null (a sketch with no live solve has no DOF)"
                        .to_string()
                })?)
            };
        }
        Ok(())
    }

    pub fn to_json(&self) -> Value {
        json!({
            "camera_pose": self.camera_pose,
            "display_style": self.display_style,
            "stage": self.stage,
            "active_tab": self.active_tab,
            "selected_tnp_ids": self.selected_tnp_ids,
            "sketch_dof": self.sketch_dof,
            "open_panels": self.open_panels,
        })
    }
}

fn string_list(value: &Value, field: &str) -> Result<Vec<String>, String> {
    let Value::Array(items) = value else {
        return Err(format!("{field} must be an array of strings"));
    };
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{field} must contain only strings, found {item}"))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Documents
// ---------------------------------------------------------------------------

/// One constructive step, as the hub remembers it.
///
/// Deliberately **not** the whole `ConstructiveStepSnapshot`: the hub keeps the identity of the step
/// and the numbers a tree/inspector shows, while the heavy tessellation arrays stay in the kernel
/// (reachable from `GET /api/snapshot/:i/binary`). Copying megabytes of mesh into a hub that
/// `/api/health` sits in front of would be the same "coarse lock" mistake this WP is undoing.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotRef {
    pub step_index: usize,
    pub feature: String,
    pub op_kind: String,
    pub volume_after_mm3: f64,
    pub volume_delta_mm3: f64,
    pub watertight: bool,
}

impl SnapshotRef {
    pub fn to_json(&self) -> Value {
        json!({
            "step_index": self.step_index,
            "feature": self.feature,
            "op_kind": self.op_kind,
            "volume_after_mm3": self.volume_after_mm3,
            "volume_delta_mm3": self.volume_delta_mm3,
            "watertight": self.watertight,
        })
    }
}

/// Everything the hub knows about one open document.
///
/// The field list is the plan's (`doc_id`, `path`, `dirty`, `source_code`, `snapshots`,
/// `selected_tnp_ids`, `active_stage`) plus the two counters that make reconnection and staleness
/// observable (`eval_generation`, `updated_at_ms`).
#[derive(Debug, Clone)]
pub struct DocumentState {
    pub doc_id: String,
    pub path: Option<String>,
    pub dirty: bool,
    pub source_code: String,
    pub snapshots: Vec<SnapshotRef>,
    pub selected_tnp_ids: Vec<String>,
    pub active_stage: String,
    pub sketch_dof: Option<i64>,
    pub eval_generation: u64,
    pub updated_at_ms: u64,
}

impl DocumentState {
    pub fn new(doc_id: impl Into<String>) -> Self {
        let doc_id = doc_id.into();
        Self {
            doc_id,
            path: None,
            dirty: false,
            source_code: String::new(),
            snapshots: Vec::new(),
            selected_tnp_ids: Vec::new(),
            active_stage: "modeling".to_string(),
            sketch_dof: None,
            eval_generation: 0,
            updated_at_ms: now_ms(),
        }
    }

    /// The compact record `/api/session/state` and `doc_updated` publish.
    pub fn to_json(&self) -> Value {
        json!({
            "doc_id": self.doc_id,
            "path": self.path,
            "dirty": self.dirty,
            "source_code": self.source_code,
            "step_count": self.snapshots.len(),
            "snapshots": self.snapshots.iter().map(SnapshotRef::to_json).collect::<Vec<_>>(),
            "selected_tnp_ids": self.selected_tnp_ids,
            "active_stage": self.active_stage,
            "sketch_dof": self.sketch_dof,
            "eval_generation": self.eval_generation,
            "updated_at_ms": self.updated_at_ms,
        })
    }
}

/// The part of a document a transaction has to restore.
///
/// Source + selection + stage, and *not* the timeline: undoing re-evaluates the restored source, so
/// the snapshots the caller sees afterwards are the kernel's answer for that source rather than a
/// cached copy. `step_count` is kept only so the receipt can state what the hub expects.
#[derive(Debug, Clone, PartialEq)]
pub struct DocCheckpoint {
    pub source_code: String,
    pub step_count: usize,
    pub selected_tnp_ids: Vec<String>,
    pub active_stage: String,
}

impl DocCheckpoint {
    pub fn of(document: &DocumentState) -> Self {
        Self {
            source_code: document.source_code.clone(),
            step_count: document.snapshots.len(),
            selected_tnp_ids: document.selected_tnp_ids.clone(),
            active_stage: document.active_stage.clone(),
        }
    }
}

/// One entry of the unified Undo/Redo stack.
#[derive(Debug, Clone)]
pub struct Transaction {
    /// Human/agent-readable label (`"edit delete-feature 1"`, `"eval"`, `"ui select"`).
    pub label: String,
    /// Who asked: `"cli"`, `"gui"`, `"http"` or `"hub"`. Never rewritten after the fact.
    pub origin: String,
    pub doc_id: String,
    pub before: DocCheckpoint,
    pub after: DocCheckpoint,
}

impl Transaction {
    pub fn to_json(&self) -> Value {
        json!({
            "label": self.label,
            "origin": self.origin,
            "doc_id": self.doc_id,
            "before_step_count": self.before.step_count,
            "after_step_count": self.after.step_count,
        })
    }
}

// ---------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------

/// One event on the session stream.
#[derive(Debug, Clone)]
pub struct SessionEvent {
    pub seq: u64,
    /// The SSE `event:` name (`doc_updated`, `snapshot_ready`, `ui_command`, `job_progress`,
    /// `session_ready`).
    pub name: &'static str,
    pub payload: Value,
}

impl SessionEvent {
    /// The wire form: `id:`/`event:`/`data:` separated by blank lines, exactly as
    /// `text/event-stream` requires.
    pub fn to_sse(&self) -> String {
        format!(
            "id: {}\nevent: {}\ndata: {}\n\n",
            self.seq,
            self.name,
            serde_json::to_string(&self.payload).unwrap_or_else(|_| "{}".to_string())
        )
    }
}

struct Subscriber {
    id: u64,
    sender: Sender<SessionEvent>,
    /// Set when the hub dropped the subscriber because the write side failed; kept so
    /// `unsubscribe` stays idempotent.
    closed: bool,
}

// ---------------------------------------------------------------------------
// The hub
// ---------------------------------------------------------------------------

struct HubInner {
    documents: BTreeMap<String, DocumentState>,
    /// Insertion order of `documents`, so tab order is stable and `documents[0]` is meaningful.
    doc_order: Vec<String>,
    undo: Vec<Transaction>,
    redo: Vec<Transaction>,
    subscribers: Vec<Subscriber>,
    ui: UiStateMirror,
    active_doc: String,
    /// The last ack a client sent, kept so `GET /api/ui/state` can show the receipt too.
    last_ack: Option<Value>,
    next_subscriber: u64,
    next_sequence: u64,
    next_command: u64,
    pending: BTreeMap<String, Sender<Value>>,
}

/// The session hub. Cheap to clone behind an `Arc`; every method takes the lock for exactly one
/// mutation and never calls back into the kernel, so no hub operation can block on geometry.
pub struct SessionHub {
    token: String,
    pid: u32,
    started_at_ms: u64,
    session_file: Option<PathBuf>,
    published_port: Mutex<Option<u16>>,
    inner: Mutex<HubInner>,
}

impl std::fmt::Debug for SessionHub {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SessionHub")
            .field("pid", &self.pid)
            .field("started_at_ms", &self.started_at_ms)
            .field("session_file", &self.session_file)
            .finish_non_exhaustive()
    }
}

impl SessionHub {
    /// A hub that resolves its discovery path from the environment (see [`default_session_file`]).
    pub fn new() -> Self {
        Self::with_session_file(default_session_file())
    }

    /// A hub with an explicit discovery path (`None` disables the discovery record).
    pub fn with_session_file(session_file: Option<PathBuf>) -> Self {
        Self {
            token: new_session_token(),
            pid: std::process::id(),
            started_at_ms: now_ms(),
            session_file,
            published_port: Mutex::new(None),
            inner: Mutex::new(HubInner {
                documents: BTreeMap::new(),
                doc_order: Vec::new(),
                undo: Vec::new(),
                redo: Vec::new(),
                subscribers: Vec::new(),
                ui: UiStateMirror::default(),
                active_doc: DEFAULT_DOC_ID.to_string(),
                last_ack: None,
                next_subscriber: 0,
                next_sequence: 0,
                next_command: 0,
                pending: BTreeMap::new(),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HubInner> {
        // A panic in another request must not wedge the whole session: a poisoned hub is still a
        // perfectly good map, so recover instead of propagating the poison.
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn started_at_ms(&self) -> u64 {
        self.started_at_ms
    }

    pub fn session_file(&self) -> Option<&Path> {
        self.session_file.as_deref()
    }

    /// Whether `token` is this session's token. An empty/absent token never matches: the control
    /// surface is closed by default.
    pub fn authorises(&self, token: Option<&str>) -> bool {
        matches!(token, Some(candidate) if !candidate.is_empty() && candidate == self.token)
    }

    // -- discovery record ---------------------------------------------------

    /// Publish `{pid, port, token, started_at}` so `aether --live` can find this session.
    ///
    /// `port` must be the port the listener *actually* bound (`local_addr()`), which is what makes
    /// `--serve 0` usable: the caller asks for an ephemeral port and learns it here.
    pub fn publish_session_file(&self, port: u16) -> std::io::Result<Option<PathBuf>> {
        let Some(path) = self.session_file.clone() else {
            return Ok(None);
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if let Ok(mut slot) = self.published_port.lock() {
            *slot = Some(port);
        }
        let record = json!({
            "schema": "aether.session/1",
            "pid": self.pid,
            "port": port,
            "token": self.token,
            "started_at": self.started_at_ms,
            "started_at_ms": self.started_at_ms,
            "url": format!("http://127.0.0.1:{port}/"),
        });
        // Same discipline as `cli::write_atomic`: never leave a half-written record that a later
        // reader would treat as a live session.
        let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
        std::fs::write(&temporary, serde_json::to_vec(&record).unwrap_or_default())?;
        std::fs::rename(&temporary, &path)?;
        Ok(Some(path))
    }

    /// Remove the discovery record — but only if it is still *ours*.
    pub fn clear_session_file(&self) {
        let Some(path) = self.session_file.as_deref() else {
            return;
        };
        let Ok(raw) = std::fs::read_to_string(path) else {
            return;
        };
        let ours = serde_json::from_str::<Value>(&raw)
            .ok()
            .and_then(|record| record["pid"].as_u64())
            .is_some_and(|pid| pid == u64::from(self.pid));
        if ours {
            let _ = std::fs::remove_file(path);
        }
    }

    // -- subscribers --------------------------------------------------------

    /// Register an SSE client. The returned receiver yields every event published after this call.
    pub fn subscribe(&self) -> (u64, Receiver<SessionEvent>) {
        let (sender, receiver) = channel();
        let mut inner = self.lock();
        let id = inner.next_subscriber;
        inner.next_subscriber += 1;
        inner.subscribers.push(Subscriber {
            id,
            sender,
            closed: false,
        });
        (id, receiver)
    }

    pub fn unsubscribe(&self, id: u64) {
        let mut inner = self.lock();
        inner.subscribers.retain(|subscriber| subscriber.id != id);
    }

    pub fn subscriber_count(&self) -> usize {
        self.lock().subscribers.len()
    }

    /// Publish one event to every subscriber and return it (with its `seq`).
    ///
    /// A subscriber whose receiver is gone is dropped here, so a closed browser tab cannot grow the
    /// list without bound. Publication never blocks: the channel is unbounded and `send` on a
    /// disconnected receiver only returns `Err`.
    pub fn broadcast(&self, name: &'static str, mut payload: Value) -> SessionEvent {
        let mut inner = self.lock();
        inner.next_sequence += 1;
        let seq = inner.next_sequence;
        payload["seq"] = json!(seq);
        payload["type"] = json!(name);
        let event = SessionEvent { seq, name, payload };
        let mut dead: Vec<u64> = Vec::new();
        for subscriber in inner.subscribers.iter_mut() {
            if subscriber.sender.send(event.clone()).is_err() {
                subscriber.closed = true;
                dead.push(subscriber.id);
            }
        }
        if !dead.is_empty() {
            inner.subscribers.retain(|subscriber| !dead.contains(&subscriber.id));
        }
        event
    }

    // -- documents ----------------------------------------------------------

    /// Create (or return the existing) document record.
    pub fn ensure_document(&self, doc_id: &str) -> DocumentState {
        let mut inner = self.lock();
        Self::ensure_locked(&mut inner, doc_id)
    }

    fn ensure_locked(inner: &mut HubInner, doc_id: &str) -> DocumentState {
        if !inner.documents.contains_key(doc_id) {
            inner.doc_order.push(doc_id.to_string());
            let mut document = DocumentState::new(doc_id);
            document.selected_tnp_ids = inner.ui.selected_tnp_ids.clone();
            document.active_stage = inner.ui.stage.clone();
            document.sketch_dof = inner.ui.sketch_dof;
            inner.documents.insert(doc_id.to_string(), document);
        }
        inner
            .documents
            .get(doc_id)
            .cloned()
            .unwrap_or_else(|| DocumentState::new(doc_id))
    }

    pub fn document(&self, doc_id: &str) -> Option<DocumentState> {
        self.lock().documents.get(doc_id).cloned()
    }

    /// Every open document, in tab order.
    pub fn documents(&self) -> Vec<DocumentState> {
        let inner = self.lock();
        inner
            .doc_order
            .iter()
            .filter_map(|doc_id| inner.documents.get(doc_id).cloned())
            .collect()
    }

    pub fn active_doc_id(&self) -> String {
        self.lock().active_doc.clone()
    }

    pub fn set_active_doc(&self, doc_id: &str) {
        let mut inner = self.lock();
        Self::ensure_locked(&mut inner, doc_id);
        inner.active_doc = doc_id.to_string();
    }

    /// Replace one document's evaluated state after the kernel accepted `source`.
    ///
    /// Returns the events the caller must publish (`doc_updated` + one `snapshot_ready` per step),
    /// so the geometric facts are broadcast by whoever owns the kernel rather than by this map.
    pub fn record_evaluation(
        &self,
        doc_id: &str,
        source_code: &str,
        snapshots: Vec<SnapshotRef>,
        origin: &str,
    ) -> Vec<(&'static str, Value)> {
        let mut inner = self.lock();
        Self::ensure_locked(&mut inner, doc_id);
        let Some(document) = inner.documents.get_mut(doc_id) else {
            return Vec::new();
        };
        document.source_code = source_code.to_string();
        document.snapshots = snapshots;
        document.dirty = false;
        document.eval_generation += 1;
        document.updated_at_ms = now_ms();
        let generation = document.eval_generation;
        let doc_updated = json!({
            "doc_id": doc_id,
            "origin": origin,
            "source_code": document.source_code,
            "source_sha256": crate::sha256::hex(document.source_code.as_bytes()),
            "step_count": document.snapshots.len(),
            "eval_generation": generation,
            "selected_tnp_ids": document.selected_tnp_ids,
            "active_stage": document.active_stage,
            "dirty": document.dirty,
        });
        let mut events = vec![("doc_updated", doc_updated)];
        for snapshot in inner
            .documents
            .get(doc_id)
            .map(|document| document.snapshots.clone())
            .unwrap_or_default()
        {
            events.push((
                "snapshot_ready",
                json!({
                    "doc_id": doc_id,
                    "eval_generation": generation,
                    "step_index": snapshot.step_index,
                    "feature": snapshot.feature,
                    "op_kind": snapshot.op_kind,
                    "volume_after_mm3": snapshot.volume_after_mm3,
                    "watertight": snapshot.watertight,
                    "binary_path": format!("/api/snapshot/{}/binary", snapshot.step_index),
                }),
            ));
        }
        events
    }

    /// Mark a document's in-memory source as changed without an evaluation (a GUI keystroke).
    pub fn mark_dirty(&self, doc_id: &str, source_code: &str) {
        let mut inner = self.lock();
        Self::ensure_locked(&mut inner, doc_id);
        if let Some(document) = inner.documents.get_mut(doc_id) {
            document.source_code = source_code.to_string();
            document.dirty = true;
            document.updated_at_ms = now_ms();
        }
    }

    // -- unified undo / redo ------------------------------------------------

    /// Push one transaction. Returns the new `undo_depth`, or `None` when the transaction would not
    /// change anything (both checkpoints identical) — a no-op must not create a history entry, or
    /// `Ctrl+Z` would appear to do nothing on every second press.
    pub fn push_transaction(&self, transaction: Transaction) -> Option<usize> {
        if transaction.before == transaction.after {
            return None;
        }
        let mut inner = self.lock();
        inner.redo.clear();
        inner.undo.push(transaction);
        Some(inner.undo.len())
    }

    pub fn undo_depth(&self) -> usize {
        self.lock().undo.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.lock().redo.len()
    }

    /// The transaction the next `undo` would apply (for a UI tooltip / a dry run).
    pub fn peek_undo(&self) -> Option<Transaction> {
        self.lock().undo.last().cloned()
    }

    /// Pop the newest transaction and hand back the checkpoint to restore.
    ///
    /// The caller re-evaluates `before.source_code` and then calls [`Self::complete_undo`]; the entry
    /// only reaches the redo stack once the re-evaluation succeeded, so a failed undo cannot lose
    /// the user's work.
    pub fn take_undo(&self, doc_id: &str) -> Result<Transaction, String> {
        let mut inner = self.lock();
        match inner.undo.last() {
            None => Err("nothing to undo: the session's transaction stack is empty".to_string()),
            Some(transaction) if transaction.doc_id != doc_id => Err(format!(
                "the newest transaction belongs to document '{}', not '{doc_id}'",
                transaction.doc_id
            )),
            Some(_) => Ok(inner.undo.pop().expect("checked just above")),
        }
    }

    /// Move `transaction` onto the redo stack after its `before` checkpoint was really restored.
    pub fn complete_undo(&self, transaction: Transaction) -> usize {
        let mut inner = self.lock();
        inner.redo.push(transaction);
        inner.redo.len()
    }

    pub fn take_redo(&self, doc_id: &str) -> Result<Transaction, String> {
        let mut inner = self.lock();
        match inner.redo.last() {
            None => Err("nothing to redo: the session's redo stack is empty".to_string()),
            Some(transaction) if transaction.doc_id != doc_id => Err(format!(
                "the newest redo entry belongs to document '{}', not '{doc_id}'",
                transaction.doc_id
            )),
            Some(_) => Ok(inner.redo.pop().expect("checked just above")),
        }
    }

    pub fn complete_redo(&self, transaction: Transaction) -> usize {
        let mut inner = self.lock();
        inner.undo.push(transaction);
        inner.undo.len()
    }

    /// The history, newest first, for `GET /api/session/history` and the GUI's history panel.
    pub fn history(&self, limit: usize) -> Value {
        let inner = self.lock();
        json!({
            "undo_depth": inner.undo.len(),
            "redo_depth": inner.redo.len(),
            "undo": inner.undo.iter().rev().take(limit).map(Transaction::to_json).collect::<Vec<_>>(),
            "redo": inner.redo.iter().rev().take(limit).map(Transaction::to_json).collect::<Vec<_>>(),
        })
    }

    // -- UI mirror ----------------------------------------------------------

    pub fn ui_state(&self) -> UiStateMirror {
        self.lock().ui.clone()
    }

    pub fn last_ack(&self) -> Option<Value> {
        self.lock().last_ack.clone()
    }

    /// Merge a client-reported mirror and mirror it onto the active document.
    pub fn set_ui_state(&self, patch: &Value) -> Result<UiStateMirror, String> {
        let mut inner = self.lock();
        let mut mirror = inner.ui.clone();
        mirror.merge(patch)?;
        inner.ui = mirror.clone();
        let active = inner.active_doc.clone();
        Self::ensure_locked(&mut inner, &active);
        if let Some(document) = inner.documents.get_mut(&active) {
            document.selected_tnp_ids = mirror.selected_tnp_ids.clone();
            document.active_stage = mirror.stage.clone();
            document.sketch_dof = mirror.sketch_dof;
            document.updated_at_ms = now_ms();
        }
        Ok(mirror)
    }

    // -- UI command / ack ---------------------------------------------------

    /// Issue a UI command: mint a `cmd_id`, register the waiter, and return what the caller needs to
    /// publish and then block on.
    ///
    /// The name is generated **here** (not by the caller) so a `cmd_id` can never collide across two
    /// concurrent commands, and so an ack can only ever be matched to a command the hub really
    /// issued.
    pub fn issue_ui_command(&self) -> (String, Receiver<Value>) {
        let (sender, receiver) = channel();
        let mut inner = self.lock();
        inner.next_command += 1;
        let cmd_id = format!("cmd-{}-{}", inner.next_command, now_ms());
        inner.pending.insert(cmd_id.clone(), sender);
        (cmd_id, receiver)
    }

    /// Withdraw a waiter whose command timed out, so a late ack is answered with "unknown command"
    /// instead of being silently accepted.
    pub fn cancel_ui_command(&self, cmd_id: &str) {
        let mut inner = self.lock();
        inner.pending.remove(cmd_id);
    }

    pub fn pending_commands(&self) -> usize {
        self.lock().pending.len()
    }

    pub fn is_pending(&self, cmd_id: &str) -> bool {
        self.lock().pending.contains_key(cmd_id)
    }

    /// Deliver a client's ack to the blocked `POST /api/ui/command` caller.
    ///
    /// The ack's `ui_state` (when present) becomes the hub's mirror **before** the waiter is woken,
    /// so a caller that reads `/api/ui/state` right after its receipt sees what it was told was
    /// executed.
    pub fn complete_ui_command(&self, cmd_id: &str, ack: &Value) -> Result<Value, String> {
        let waiter = {
            let mut inner = self.lock();
            if !inner.pending.contains_key(cmd_id) {
                return Err(format!(
                    "unknown cmd_id '{cmd_id}': no UI command with that id is waiting for an ack \
                     (it either timed out after {} ms or was never issued by this session)",
                    ACK_TIMEOUT.as_millis()
                ));
            }
            // The acked mirror is adopted **before** the waiter is popped and woken, so a caller that
            // reads `GET /api/ui/state` right after its receipt cannot see the pre-command viewport.
            // A malformed mirror is refused here and does not consume the waiter: the command is
            // still waiting for a well-formed ack.
            if let Some(mirror) = ack.get("ui_state") {
                let mut next = inner.ui.clone();
                next.merge(mirror)?;
                inner.ui = next.clone();
                let active = inner.active_doc.clone();
                Self::ensure_locked(&mut inner, &active);
                if let Some(document) = inner.documents.get_mut(&active) {
                    document.selected_tnp_ids = next.selected_tnp_ids;
                    document.active_stage = next.stage;
                    document.sketch_dof = next.sketch_dof;
                    document.updated_at_ms = now_ms();
                }
            }
            let waiter = inner.pending.remove(cmd_id).expect("checked just above");
            inner.last_ack = Some(ack.clone());
            waiter
        };
        waiter
            .send(ack.clone())
            .map_err(|_| format!("cmd_id '{cmd_id}' was accepted but its caller has already gone away"))?;
        Ok(ack.clone())
    }

    /// The compact session record `GET /api/session` publishes.
    pub fn session_record(&self) -> Value {
        let inner = self.lock();
        json!({
            "schema": "aether.session/1",
            "pid": self.pid,
            "started_at": self.started_at_ms,
            "token_required": true,
            "documents": inner.doc_order.len(),
            "subscribers": inner.subscribers.len(),
            "pending_commands": inner.pending.len(),
            "undo_depth": inner.undo.len(),
            "redo_depth": inner.redo.len(),
            "next_sequence": inner.next_sequence,
        })
    }
}

impl Default for SessionHub {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for SessionHub {
    fn drop(&mut self) {
        self.clear_session_file();
    }
}

/// Read and validate the discovery record.
///
/// `pid`/`port`/`token`/`started_at` are all required: a record missing any of them is not a session
/// this client can talk to, and guessing a default would send a CLI to an arbitrary port.
pub fn parse_session_record(raw: &str) -> Result<Value, String> {
    let record: Value = serde_json::from_str(raw).map_err(|error| format!("session record is not JSON: {error}"))?;
    for field in ["pid", "port", "token", "started_at"] {
        if record.get(field).is_none() {
            return Err(format!("session record is missing '{field}': {raw}"));
        }
    }
    let port = record["port"].as_u64().unwrap_or(0);
    if port == 0 || port > u64::from(u16::MAX) {
        return Err(format!("session record has an unusable port {port}"));
    }
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hub() -> SessionHub {
        SessionHub::with_session_file(None)
    }

    #[test]
    fn token_is_per_session_and_authorises_only_itself() {
        let first = hub();
        let second = hub();
        assert_ne!(first.token(), second.token());
        assert_eq!(first.token().len(), 32);
        assert!(first.authorises(Some(first.token())));
        assert!(!first.authorises(Some(second.token())));
        assert!(!first.authorises(None));
        assert!(!first.authorises(Some("")));
    }

    #[test]
    fn undo_and_redo_are_one_stack_for_every_origin() {
        let hub = hub();
        hub.ensure_document(DEFAULT_DOC_ID);
        hub.record_evaluation(DEFAULT_DOC_ID, "let a = box(dx = 1.0mm);", Vec::new(), "http");

        let before = DocCheckpoint::of(&hub.document(DEFAULT_DOC_ID).expect("document"));
        hub.record_evaluation(DEFAULT_DOC_ID, "let a = box(dx = 2.0mm);", Vec::new(), "cli");
        let after = DocCheckpoint::of(&hub.document(DEFAULT_DOC_ID).expect("document"));
        let pushed = hub.push_transaction(Transaction {
            label: "edit".to_string(),
            origin: "cli".to_string(),
            doc_id: DEFAULT_DOC_ID.to_string(),
            before,
            after,
        });
        assert_eq!(pushed, Some(1));

        // A GUI-issued undo finds the CLI-issued transaction: one stack, not two.
        let transaction = hub.take_undo(DEFAULT_DOC_ID).expect("the cli edit is undoable");
        assert_eq!(transaction.origin, "cli");
        assert_eq!(transaction.before.source_code, "let a = box(dx = 1.0mm);");
        assert_eq!(hub.undo_depth(), 0);
        assert_eq!(
            hub.redo_depth(),
            0,
            "the entry only reaches redo after the restore succeeded"
        );

        hub.complete_undo(transaction);
        assert_eq!(hub.redo_depth(), 1);
        let redone = hub.take_redo(DEFAULT_DOC_ID).expect("redo is available");
        hub.complete_redo(redone);
        assert_eq!(hub.undo_depth(), 1);
        assert_eq!(hub.redo_depth(), 0);
    }

    #[test]
    fn an_identical_transaction_is_not_a_history_entry() {
        let hub = hub();
        let checkpoint = DocCheckpoint {
            source_code: "let a = box(dx = 1.0mm);".to_string(),
            step_count: 1,
            selected_tnp_ids: Vec::new(),
            active_stage: "modeling".to_string(),
        };
        let pushed = hub.push_transaction(Transaction {
            label: "no-op".to_string(),
            origin: "http".to_string(),
            doc_id: DEFAULT_DOC_ID.to_string(),
            before: checkpoint.clone(),
            after: checkpoint,
        });
        assert_eq!(pushed, None, "an edit that changed nothing must not be undoable");
        assert_eq!(hub.undo_depth(), 0);
    }

    #[test]
    fn undo_refuses_an_empty_stack_and_a_foreign_document() {
        let hub = hub();
        assert!(hub.take_undo(DEFAULT_DOC_ID).is_err());
        hub.ensure_document("other");
        let checkpoint = DocCheckpoint {
            source_code: "let b = box(dx = 1.0mm);".to_string(),
            step_count: 1,
            selected_tnp_ids: Vec::new(),
            active_stage: "modeling".to_string(),
        };
        hub.push_transaction(Transaction {
            label: "edit".to_string(),
            origin: "cli".to_string(),
            doc_id: "other".to_string(),
            before: checkpoint.clone(),
            after: DocCheckpoint {
                source_code: "let b = box(dx = 2.0mm);".to_string(),
                ..checkpoint
            },
        });
        let error = hub
            .take_undo(DEFAULT_DOC_ID)
            .expect_err("a foreign document must refuse");
        assert!(error.contains("'other'"), "{error}");
        assert_eq!(hub.undo_depth(), 1, "a refused undo must not pop the stack");
    }

    #[test]
    fn broadcast_reaches_every_subscriber_and_skips_closed_ones() {
        let hub = hub();
        let (first_id, first) = hub.subscribe();
        let (_second_id, second) = hub.subscribe();
        let event = hub.broadcast("doc_updated", json!({ "doc_id": DEFAULT_DOC_ID }));
        assert_eq!(event.seq, 1);
        assert_eq!(first.recv().expect("first subscriber").name, "doc_updated");
        assert_eq!(second.recv().expect("second subscriber").name, "doc_updated");

        drop(first);
        hub.unsubscribe(first_id);
        let second_event = hub.broadcast("job_progress", json!({ "job_id": "j-1" }));
        assert_eq!(second_event.seq, 2);
        assert_eq!(hub.subscriber_count(), 1);
        assert!(
            second.recv().is_ok(),
            "the remaining subscriber must still receive after another one went away"
        );
    }

    #[test]
    fn sse_frames_carry_id_event_and_data() {
        let event = SessionEvent {
            seq: 7,
            name: "ui_command",
            payload: json!({ "type": "ui_command", "cmd_id": "cmd-1" }),
        };
        let wire = event.to_sse();
        assert!(wire.starts_with("id: 7\nevent: ui_command\ndata: "), "{wire}");
        assert!(
            wire.ends_with("\n\n"),
            "an SSE frame is terminated by a blank line: {wire:?}"
        );
        assert!(wire.contains("\"cmd_id\":\"cmd-1\""), "{wire}");
    }

    #[test]
    fn ui_command_ack_matches_by_cmd_id_and_updates_the_mirror_first() {
        let hub = hub();
        let (cmd_id, waiter) = hub.issue_ui_command();
        assert!(hub.is_pending(&cmd_id));
        let ack = json!({
            "cmd_id": cmd_id,
            "executed": true,
            "ui_state": { "camera_pose": { "view": "top" }, "selected_tnp_ids": ["face:9"] }
        });
        hub.complete_ui_command(&cmd_id, &ack)
            .expect("the waiter accepts the ack");
        let received = waiter.recv().expect("the blocked caller receives the ack");
        assert_eq!(received["executed"], Value::Bool(true));
        assert!(!hub.is_pending(&cmd_id), "a delivered ack consumes the waiter");
        assert_eq!(
            hub.ui_state().camera_pose["view"],
            Value::String("top".to_string()),
            "the ack's mirror is applied before the caller is woken"
        );

        let late = hub
            .complete_ui_command(&cmd_id, &ack)
            .expect_err("a second ack must be refused");
        assert!(late.contains("unknown cmd_id"), "{late}");
    }

    #[test]
    fn a_cancelled_command_refuses_a_late_ack() {
        let hub = hub();
        let (cmd_id, _waiter) = hub.issue_ui_command();
        hub.cancel_ui_command(&cmd_id);
        let error = hub
            .complete_ui_command(&cmd_id, &json!({ "executed": true }))
            .expect_err("a timed-out command must not accept a late ack");
        assert!(error.contains(&cmd_id), "{error}");
    }

    #[test]
    fn the_ui_mirror_merges_instead_of_resetting() {
        let hub = hub();
        hub.set_ui_state(&json!({ "display_style": "wireframe", "stage": "sketch" }))
            .expect("a partial mirror is legal");
        hub.set_ui_state(&json!({ "camera_pose": { "view": "front" } }))
            .expect("a camera-only report is legal");
        let mirror = hub.ui_state();
        assert_eq!(
            mirror.display_style, "wireframe",
            "an absent key keeps the current value"
        );
        assert_eq!(mirror.stage, "sketch");
        assert_eq!(mirror.camera_pose["view"], Value::String("front".to_string()));

        let error = hub
            .set_ui_state(&json!({ "selected_tnp_ids": "face:1" }))
            .expect_err("a selection must be an array");
        assert!(error.contains("selected_tnp_ids"), "{error}");
    }

    #[test]
    fn the_session_file_is_published_and_only_removed_while_it_is_ours() {
        let directory = std::env::temp_dir().join(format!("aether-session-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        let path = directory.join("sessions").join("active.json");
        let hub = SessionHub::with_session_file(Some(path.clone()));
        hub.publish_session_file(0).expect("publish");
        let raw = std::fs::read_to_string(&path).expect("the record is written");
        let record = parse_session_record(&raw).expect_err("port 0 is not a usable session");
        assert!(record.contains("unusable port"), "{record}");

        hub.publish_session_file(51234).expect("publish the real port");
        let raw = std::fs::read_to_string(&path).expect("the record is rewritten");
        let record = parse_session_record(&raw).expect("a real port is a usable session");
        assert_eq!(record["port"], json!(51234));
        assert_eq!(record["pid"], json!(u64::from(std::process::id())));
        assert_eq!(record["token"], json!(hub.token()));
        assert!(record["started_at"].as_u64().is_some());

        // A record written by somebody else must never be deleted by this hub.
        std::fs::write(
            &path,
            json!({ "pid": 1, "port": 1, "token": "x", "started_at": 0 }).to_string(),
        )
        .expect("overwrite with a foreign record");
        hub.clear_session_file();
        assert!(path.exists(), "a foreign session record must be left alone");
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_session_record_missing_a_field_is_refused() {
        let error = parse_session_record("{\"pid\":1,\"port\":2}").expect_err("token/started_at are required");
        assert!(error.contains("token"), "{error}");
    }
}
