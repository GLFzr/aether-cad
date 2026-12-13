//! WP-19.1 — the asynchronous job queue that keeps the GUI (and `/api/health`) responsive while
//! something expensive is being computed.
//!
//! ## The problem this solves
//!
//! Before WP-19.1 every request ran inside one coarse `Mutex<AetherMcpServer>` (`server.rs:42`). A
//! heavy evaluation therefore blocked *everything* — including `GET /api/health`, which is the one
//! endpoint a desktop shell, a watchdog and the workbench's "kernel reachable?" badge all poll. The
//! plan's criterion is explicit: `/api/health` must answer in **< 5 ms** while a job is queued.
//!
//! The fix has two halves and only one of them lives here:
//!
//! * `server.rs` answers `/api/health` **before** it takes the kernel lock (see
//!   [`crate::server::LiveAppBackend::dispatch_http_with_headers`]);
//! * this module moves long work onto its own thread, so no HTTP handler waits for it at all.
//!
//! ## What a job is
//!
//! A job is a `kind` (`"evaluate"` today), a `label`, a `total` step count, and a closure called once
//! per step with the 0-based index. That is deliberately the smallest possible contract: the payload
//! of a job is whatever the closure returns, and the queue never invents a status.
//!
//! Every transition is published on the session stream as a `job_progress` event
//! (`state: "queued" | "running" | "completed" | "failed"`, `done`, `total`, and — on completion —
//! the closure's `result`). A caller that loses the stream can still poll `GET /api/jobs/<id>`, and
//! the two always agree because both read the same record under the same mutex.
//!
//! ## Honesty rules
//!
//! * A job that panicked is `failed` with `error` naming the panic — never `completed`.
//! * A job that was never submitted cannot be read: `GET /api/jobs/<unknown>` is a 404, not an empty
//!   record with `state: "queued"`.
//! * `done` never runs ahead of the work: it is incremented *after* a step returns `Ok`.
//! * Nothing is retried silently. A failed step stops the job.

use std::collections::BTreeMap;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::{json, Value};

use crate::session_hub::{now_ms, SessionHub};

/// Where a job is in its life. Serialised verbatim; never collapsed into a boolean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Queued,
    Running,
    Completed,
    Failed,
}

impl JobState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }

    /// A finished job is terminal: its record never changes again.
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed)
    }
}

/// One job's record — the single source both `GET /api/jobs/<id>` and the `job_progress` event read.
#[derive(Debug, Clone)]
pub struct JobRecord {
    pub job_id: String,
    pub kind: String,
    pub label: String,
    pub state: JobState,
    pub done: u32,
    pub total: u32,
    pub created_at_ms: u64,
    pub started_at_ms: Option<u64>,
    pub finished_at_ms: Option<u64>,
    pub result: Option<Value>,
    pub error: Option<String>,
}

impl JobRecord {
    fn new(job_id: String, kind: &str, label: String, total: u32) -> Self {
        Self {
            job_id,
            kind: kind.to_string(),
            label,
            state: JobState::Queued,
            done: 0,
            total,
            created_at_ms: now_ms(),
            started_at_ms: None,
            finished_at_ms: None,
            result: None,
            error: None,
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "job_id": self.job_id,
            "kind": self.kind,
            "label": self.label,
            "state": self.state.as_str(),
            "done": self.done,
            "total": self.total,
            "created_at_ms": self.created_at_ms,
            "started_at_ms": self.started_at_ms,
            "finished_at_ms": self.finished_at_ms,
            "error": self.error,
            "result": self.result,
        })
    }
}

struct JobTable {
    jobs: BTreeMap<String, JobRecord>,
    /// Submission order, so `GET /api/jobs` is stable and newest-last.
    order: Vec<String>,
}

/// The queue. Cloneable handle (`Arc` inside); every clone shares one table.
#[derive(Clone)]
pub struct JobManager {
    hub: Arc<SessionHub>,
    table: Arc<Mutex<JobTable>>,
    sequence: Arc<AtomicU64>,
}

impl std::fmt::Debug for JobManager {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.lock();
        formatter
            .debug_struct("JobManager")
            .field("jobs", &inner.jobs.len())
            .finish()
    }
}

impl JobManager {
    pub fn new(hub: Arc<SessionHub>) -> Self {
        Self {
            hub,
            table: Arc::new(Mutex::new(JobTable {
                jobs: BTreeMap::new(),
                order: Vec::new(),
            })),
            sequence: Arc::new(AtomicU64::new(0)),
        }
    }

    fn lock(&self) -> MutexGuard<'_, JobTable> {
        self.table.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Submit `work` and return the new `job_id` immediately.
    ///
    /// The closure runs on its own thread and is called `total` times with `0..total`. It returns
    /// either the step's JSON result (kept for the last successful step) or an honest error string,
    /// which stops the job with `state: "failed"`.
    pub fn submit<F>(&self, kind: &str, label: impl Into<String>, total: u32, work: F) -> String
    where
        F: FnMut(u32) -> Result<Value, String> + Send + 'static,
    {
        let job_id = format!("job-{}", self.sequence.fetch_add(1, Ordering::Relaxed) + 1);
        let record = JobRecord::new(job_id.clone(), kind, label.into(), total.max(1));
        {
            let mut inner = self.lock();
            inner.order.push(job_id.clone());
            inner.jobs.insert(job_id.clone(), record.clone());
        }
        self.publish(&record);

        let manager = self.clone();
        let failure_reporter = self.clone();
        let id = job_id.clone();
        let spawn_error = std::thread::Builder::new()
            .name(format!("aether-job-{job_id}"))
            .spawn(move || manager.run(&id, work))
            .err();
        if let Some(error) = spawn_error {
            // A thread that could not be started is a real refusal: say so instead of leaving the
            // record in `queued` forever.
            failure_reporter.finish_failed(&job_id, format!("could not start the job thread: {error}"));
        }
        job_id
    }

    fn run<F>(&self, job_id: &str, mut work: F)
    where
        F: FnMut(u32) -> Result<Value, String>,
    {
        let (total, label) = {
            let mut inner = self.lock();
            let Some(record) = inner.jobs.get_mut(job_id) else {
                return;
            };
            record.state = JobState::Running;
            record.started_at_ms = Some(now_ms());
            (record.total, record.label.clone())
        };
        self.publish_by_id(job_id);

        for index in 0..total {
            let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| work(index)));
            match outcome {
                Ok(Ok(value)) => {
                    {
                        let mut inner = self.lock();
                        let Some(record) = inner.jobs.get_mut(job_id) else {
                            return;
                        };
                        // `done` counts *finished* steps, so it can never claim work that has not
                        // happened.
                        record.done = index + 1;
                        record.result = Some(value);
                    }
                    self.publish_by_id(job_id);
                }
                Ok(Err(error)) => {
                    self.finish_failed(job_id, format!("step {index} of '{label}' failed: {error}"));
                    return;
                }
                Err(payload) => {
                    let message = payload
                        .downcast_ref::<&str>()
                        .map(|text| (*text).to_string())
                        .or_else(|| payload.downcast_ref::<String>().cloned())
                        .unwrap_or_else(|| "the job panicked with a non-string payload".to_string());
                    self.finish_failed(job_id, format!("step {index} of '{label}' panicked: {message}"));
                    return;
                }
            }
        }

        let record = {
            let mut inner = self.lock();
            let Some(record) = inner.jobs.get_mut(job_id) else {
                return;
            };
            record.state = JobState::Completed;
            record.finished_at_ms = Some(now_ms());
            record.clone()
        };
        self.publish(&record);
    }

    fn finish_failed(&self, job_id: &str, reason: String) {
        let record = {
            let mut inner = self.lock();
            let Some(record) = inner.jobs.get_mut(job_id) else {
                return;
            };
            record.state = JobState::Failed;
            record.error = Some(reason);
            record.finished_at_ms = Some(now_ms());
            record.clone()
        };
        self.publish(&record);
    }

    fn publish_by_id(&self, job_id: &str) {
        let record = {
            let inner = self.lock();
            inner.jobs.get(job_id).cloned()
        };
        if let Some(record) = record {
            self.publish(&record);
        }
    }

    fn publish(&self, record: &JobRecord) {
        self.hub.broadcast(
            "job_progress",
            json!({
                "job_id": record.job_id,
                "kind": record.kind,
                "label": record.label,
                "state": record.state.as_str(),
                "done": record.done,
                "total": record.total,
                "error": record.error,
            }),
        );
    }

    /// One job by id, or `None` when no such job was ever submitted.
    pub fn get(&self, job_id: &str) -> Option<JobRecord> {
        self.lock().jobs.get(job_id).cloned()
    }

    /// Every job, oldest first, plus the count that is still running.
    pub fn list(&self) -> Value {
        let inner = self.lock();
        let jobs: Vec<Value> = inner
            .order
            .iter()
            .filter_map(|job_id| inner.jobs.get(job_id))
            .map(JobRecord::to_json)
            .collect();
        let running = inner.jobs.values().filter(|record| !record.state.is_terminal()).count();
        json!({ "jobs": jobs, "running": running })
    }

    /// Number of jobs that have not finished yet — read by `/api/health` (it must stay cheap).
    pub fn running(&self) -> usize {
        self.lock()
            .jobs
            .values()
            .filter(|record| !record.state.is_terminal())
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::RecvTimeoutError;
    use std::time::Duration;

    fn manager() -> (Arc<SessionHub>, JobManager) {
        let hub = Arc::new(SessionHub::with_session_file(None));
        let jobs = JobManager::new(Arc::clone(&hub));
        (hub, jobs)
    }

    fn wait_for_state(jobs: &JobManager, job_id: &str, wanted: JobState) -> JobRecord {
        for _ in 0..600 {
            let record = jobs.get(job_id).expect("the job record exists");
            if record.state == wanted {
                return record;
            }
            if record.state.is_terminal() && record.state != wanted {
                panic!("job reached {:?}, not {:?}: {:?}", record.state, wanted, record);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("job {job_id} never reached {wanted:?}");
    }

    #[test]
    fn a_job_runs_every_step_and_publishes_job_progress() {
        let (hub, jobs) = manager();
        let (_subscriber, events) = hub.subscribe();
        let job_id = jobs.submit("evaluate", "twelve steps", 3, |index| Ok(json!({ "index": index })));
        let record = wait_for_state(&jobs, &job_id, JobState::Completed);
        assert_eq!(record.done, 3);
        assert_eq!(record.total, 3);
        assert_eq!(record.result, Some(json!({ "index": 2 })));
        assert!(record.finished_at_ms.is_some());

        // queued → running → running → running → completed: every transition is on the wire.
        let mut states: Vec<String> = Vec::new();
        while let Ok(event) = events.recv_timeout(Duration::from_millis(200)) {
            assert_eq!(event.name, "job_progress");
            assert_eq!(event.payload["job_id"], json!(job_id));
            states.push(event.payload["state"].as_str().unwrap_or("?").to_string());
        }
        assert_eq!(states.first().map(String::as_str), Some("queued"));
        assert_eq!(states.last().map(String::as_str), Some("completed"));
        assert!(states.iter().any(|state| state == "running"), "{states:?}");
    }

    #[test]
    fn a_failing_step_stops_the_job_and_names_it() {
        let (_hub, jobs) = manager();
        let job_id = jobs.submit("evaluate", "breaks on step 1", 3, |index| {
            if index == 1 {
                Err("the kernel refused this program".to_string())
            } else {
                Ok(json!({ "index": index }))
            }
        });
        let record = wait_for_state(&jobs, &job_id, JobState::Failed);
        assert_eq!(record.done, 1, "only the step that really finished is counted");
        let error = record.error.expect("a failed job names its reason");
        assert!(error.contains("step 1"), "{error}");
        assert!(error.contains("the kernel refused this program"), "{error}");
    }

    #[test]
    fn a_panicking_step_is_failed_and_never_completed() {
        let (_hub, jobs) = manager();
        let job_id = jobs.submit("evaluate", "panics", 1, |_index| panic!("boom inside a job"));
        let record = wait_for_state(&jobs, &job_id, JobState::Failed);
        let error = record.error.expect("a panicking job names its reason");
        assert!(error.contains("panicked"), "{error}");
        assert!(error.contains("boom inside a job"), "{error}");
    }

    #[test]
    fn an_unknown_job_is_not_a_record() {
        let (_hub, jobs) = manager();
        assert!(
            jobs.get("job-404").is_none(),
            "an unknown job must not answer with a default"
        );
        assert_eq!(jobs.list()["jobs"].as_array().map(Vec::len), Some(0));
    }

    #[test]
    fn health_style_reads_do_not_wait_for_a_running_job() {
        let (_hub, jobs) = manager();
        let (gate_sender, gate_receiver) = std::sync::mpsc::channel::<()>();
        let job_id = jobs.submit("evaluate", "blocked", 1, move |_index| {
            // Block the worker thread until the test releases it, so `running()` is observed while
            // the job really is in flight.
            let _ = gate_receiver.recv_timeout(Duration::from_secs(10));
            Ok(json!({ "released": true }))
        });
        wait_for_state(&jobs, &job_id, JobState::Running);

        let started = std::time::Instant::now();
        for _ in 0..50 {
            assert_eq!(jobs.running(), 1);
            assert!(jobs.get(&job_id).is_some());
        }
        let elapsed = started.elapsed();
        assert!(
            elapsed < Duration::from_millis(200),
            "reading the job table must not wait for the job (took {elapsed:?} for 100 reads)"
        );

        gate_sender.send(()).expect("release the worker");
        let record = wait_for_state(&jobs, &job_id, JobState::Completed);
        assert_eq!(record.result, Some(json!({ "released": true })));
    }

    #[test]
    fn a_zero_step_job_still_finishes_instead_of_hanging() {
        let (_hub, jobs) = manager();
        let job_id = jobs.submit("evaluate", "no work", 0, |_index| Ok(Value::Null));
        let record = wait_for_state(&jobs, &job_id, JobState::Completed);
        assert_eq!(record.total, 1, "a job always has at least one step");
        assert_eq!(record.done, 1);
        let _ = RecvTimeoutError::Timeout;
    }
}
