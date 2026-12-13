//! OpenCASCADE-backed geometry kernel for AETHER-CAD (Phase 15A).
//!
//! # What this backend owns
//!
//! Per contract D16, OCCT is authoritative for true-arc fillet, chamfer, inward shell, inertia,
//! the watertight proxy and STEP export. Everything else stays on the analytic fast path. This
//! kernel never silently approximates an operation it cannot express — it returns `Err`, and
//! every method that is not implemented by T1 says which task will implement it.
//!
//! # Handle table (contract D1)
//!
//! `cadrum::Solid` is `Send` but **not** `Sync`, so the table is
//! `Mutex<HashMap<u64, cadrum::Solid>>`. Every operation runs while the lock is held; a `&Solid`,
//! `&Edge` or `&Face` borrowed from the table never escapes the lock scope. `Face` has no
//! `Clone`, and `Edge::clone()` is a **deep copy** whose result is a *foreign* edge for the
//! source solid (`fillet_edges` then fails with `"MakeFillet did not complete"`), so topology is
//! always re-borrowed from the owning solid instead of being carried around.
//!
//! # Topology ids (contract D7.3)
//!
//! cadrum exposes `TopoShape` heap addresses as `u64`; they are only meaningful while that same
//! solid instance lives. `topology::FaceIndex` / `topology::EdgeIndex` remap them onto a
//! dense, 1-based `u32` in `iter_face()` / `iter_edge()` order, shared by the selector, the
//! metadata channels and the snapshot exporter. Nothing is truncated.
//!
//! # Feature gate (contract D14, task T10a)
//!
//! `cadrum` is an **optional** dependency behind the `occt` feature. This crate's own
//! `default = ["occt"]` keeps every current consumer building the OCCT backend unchanged, while
//! `--no-default-features` must still compile — the crate is a workspace member even on machines
//! that cannot provide the OCCT toolchain.
//!
//! With the feature **off**:
//!
//! - the eight implementation modules are not compiled, so **no `cadrum` type appears in this
//!   crate's public surface** (not even inside `OcctKernel`);
//! - [`OcctKernel`] still exists and still implements [`GeometryKernelTrait`], but every method
//!   returns `Err("built without occt feature")` — never a silent default value;
//! - the `pub(crate)` handle-table helpers do not exist at all, because their signatures name
//!   `cadrum::Solid`.
//!
//! Build either shape with `cargo build -p aether-kernel-occt [--no-default-features]`.

/// OCCT analysis bridge: section cuts, differential geometry, minimum distance, solid validity
/// and exact B-Rep extraction (WP-18.1).
///
/// The body crosses into `src/analysis_ffi.cpp` as OCCT's own `BinTools` binary B-Rep, so every
/// answer is measured on the real `TopoDS_Shape` — no tessellation, no bounding box. Compiled with
/// the `occt` feature; the five entry points refuse with an explicit `Err` when the native bridge
/// could not be built (`has_analysis_ffi` off).
#[cfg(feature = "occt")]
pub mod analysis_bridge;
#[cfg(feature = "occt")]
pub mod boolean;
/// Request-level wall-clock budget and partial-result ledger (R02/R03).
///
/// Deliberately independent of `cadrum`: this module compiles with and without the `occt` feature,
/// and `aether-kernel`'s `AutoKernel` reuses the exact same types for the product handle
/// namespace.
pub mod budget;
#[cfg(feature = "occt")]
pub mod features;
/// Involute gears, helical sweeps and metric threads (WP-I8, contract v3.9 D22).
///
/// Compiled with and without the `occt` feature: the specifications, their validation and the
/// closed-form definitions of the same bodies are backend-independent; the OCCT half degrades to
/// an explicit `Err` when the feature (or the native bridge) is absent. It never substitutes a
/// faceted flank for the involute profile.
pub mod gear;
#[cfg(feature = "occt")]
pub mod io;
#[cfg(feature = "occt")]
pub mod mesh;
#[cfg(feature = "occt")]
pub mod metrics;
/// NURBS control-net input (WP-K8, contract v3.6 D19).
///
/// Compiled with and without the `occt` feature: the validation half is backend-independent, and
/// the OCCT half degrades to an explicit `Err` when the feature (or the native bridge) is absent.
pub mod nurbs;
#[cfg(feature = "occt")]
pub mod primitives;
#[cfg(feature = "occt")]
pub mod selector;
#[cfg(feature = "occt")]
pub mod topology;

#[cfg(feature = "occt")]
use std::cell::Cell;
#[cfg(feature = "occt")]
use std::collections::HashMap;
#[cfg(not(feature = "occt"))]
use std::marker::PhantomData;
#[cfg(feature = "occt")]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(feature = "occt")]
use std::sync::{Mutex, MutexGuard, PoisonError};
#[cfg(feature = "occt")]
use std::time::Instant;

use crate::budget::BudgetedRequest;

use aether_contracts::{
    ConstructiveOpKind, ConstructiveStepSnapshot, EdgeMetadataContract, FaceMetadataContract, GeometryKernelTrait,
    SelfHealingWarningContract, SemanticSelectorContract, SolidMetricsContract, SourceSpanContract,
    TessellatedSolidContract,
};
#[cfg(feature = "occt")]
use cadrum::Solid;

/// Process-global serialisation of OCCT FFI calls.
///
/// `cadrum` wraps OpenCASCADE, whose C API and process-global state are **not thread-safe**. The
/// contract only requires `OcctKernel: Send + Sync` (D1) — it never claimed OCCT itself is
/// thread-safe, and it is not: two kernels (e.g. two test cases in one `cargo test` binary, or two
/// threads sharing one `AutoKernel`) calling into OCCT at the same time can corrupt the process
/// heap. That was observed as `0xc0000374 STATUS_HEAP_CORRUPTION` in the OCCT-mode test binary.
///
/// Every OCCT entry point therefore takes this process-wide lock. It is *re-entrant by thread*:
/// nested calls (a `solid_metrics` invoked from inside a `with_solid` closure, and the like) see
/// the depth counter and skip re-locking instead of deadlocking. The product is single-threaded, so
/// the uncontended lock costs one atomic and changes no behaviour; it only removes the race.
#[cfg(feature = "occt")]
static OCCT_PROCESS_LOCK: Mutex<()> = Mutex::new(());

#[cfg(feature = "occt")]
thread_local! {
    /// Nesting depth of [`OcctProcessGuard`] on the current thread (0 = does not hold the lock).
    static OCCT_LOCK_DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// RAII guard for [`OCCT_PROCESS_LOCK`]; see its documentation for why this exists.
///
/// Construct with [`OcctProcessGuard::acquire`]. The outermost acquisition locks the process mutex;
/// nested acquisitions on the same thread only bump the depth counter. Dropping the outermost guard
/// resets the depth and releases the mutex.
#[cfg(feature = "occt")]
pub(crate) struct OcctProcessGuard {
    /// `Some` only for the outermost acquisition on this thread.
    _root: Option<MutexGuard<'static, ()>>,
}

#[cfg(feature = "occt")]
impl OcctProcessGuard {
    /// Acquires the process-wide OCCT lock (re-entrant per thread).
    pub(crate) fn acquire() -> Self {
        let depth = OCCT_LOCK_DEPTH.with(Cell::get);
        if depth == 0 {
            let root = OCCT_PROCESS_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
            OCCT_LOCK_DEPTH.with(|depth| depth.set(1));
            Self { _root: Some(root) }
        } else {
            OCCT_LOCK_DEPTH.with(|depth| depth.set(depth.get() + 1));
            Self { _root: None }
        }
    }
}

#[cfg(feature = "occt")]
impl Drop for OcctProcessGuard {
    fn drop(&mut self) {
        if self._root.is_some() {
            OCCT_LOCK_DEPTH.with(|depth| depth.set(0));
            // `self._root` drops after this body and releases the process mutex.
        } else {
            OCCT_LOCK_DEPTH.with(|depth| depth.set(depth.get().saturating_sub(1)));
        }
    }
}

/// OCCT-backed kernel: a mutex-guarded handle table plus a monotonic id allocator.
///
/// Handles are allocated from 1, like the analytic kernel, but the two namespaces are unrelated;
/// `AutoKernel` (T5, contract D10) is the only component that may mix them.
#[cfg(feature = "occt")]
pub struct OcctKernel {
    solids: Mutex<HashMap<u64, Solid>>,
    next_id: AtomicU64,
    /// Workspace material density in kg/m³ (WP-D1 / M07). `None` = no material explicitly
    /// assigned: snapshots then use the documented default material (structural steel,
    /// 7850 kg/m³) and label it `density_source=assumed_default`.
    mass_density_kg_m3: Mutex<Option<f64>>,
}

/// Stateless stand-in for [`OcctKernel`] when this crate is built **without** the `occt` feature.
///
/// The type stays nameable and still implements [`GeometryKernelTrait`] so that code written
/// against the OCCT backend keeps type-checking, but it carries no solid table (a
/// `cadrum::Solid` field would not compile without `cadrum`) and every trait method fails with
/// `"built without occt feature"` instead of pretending to succeed.
///
/// The private marker field keeps the only constructor [`OcctKernel::new`], mirroring the shape of
/// the enabled configuration.
#[cfg(not(feature = "occt"))]
pub struct OcctKernel {
    _marker: PhantomData<()>,
}

impl Default for OcctKernel {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "occt")]
impl OcctKernel {
    pub fn new() -> Self {
        Self {
            solids: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            mass_density_kg_m3: Mutex::new(None),
        }
    }

    /// Material density of the workspace in kg/m³, or `None` when none is assigned (WP-D1 / M07).
    pub(crate) fn material_density(&self) -> Option<f64> {
        *self.mass_density_kg_m3.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Assigns (or clears) the material density in kg/m³. A non-finite or non-positive density is
    /// an `Err`: a mass computed from it would be meaningless.
    pub(crate) fn set_material_density(&self, density_kg_m3: Option<f64>) -> Result<(), String> {
        if let Some(density) = density_kg_m3 {
            if !density.is_finite() || density <= 0.0 {
                return Err(format!("mass density must be finite and > 0 kg/m³, got {density}"));
            }
        }
        *self.mass_density_kg_m3.lock().unwrap_or_else(PoisonError::into_inner) = density_kg_m3;
        Ok(())
    }

    /// Locks the handle table.
    ///
    /// The table maps ids to boxed OCCT shapes; a panic elsewhere cannot leave that mapping
    /// structurally inconsistent, so a poisoned lock is recovered instead of cascading a second
    /// panic into every later call (contract D1 asks for robustness, not panic-free semantics).
    fn table(&self) -> MutexGuard<'_, HashMap<u64, Solid>> {
        self.solids.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Stores `solid` under a fresh handle.
    pub(crate) fn insert_new(&self, solid: Solid) -> u64 {
        let _occt = OcctProcessGuard::acquire();
        let handle = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.table().insert(handle, solid);
        handle
    }

    /// Deep-copies the solid behind `handle`.
    ///
    /// Used by the two transforms that must *add* a handle instead of replacing one: the base
    /// handle stays valid, and its face/edge ids keep the meaning they had before the call.
    pub(crate) fn clone_solid(&self, handle: u64) -> Result<Solid, String> {
        self.with_solid(handle, Solid::clone)
    }

    /// Runs `f` with the solid behind `handle`, with the table lock held.
    ///
    /// The borrow never escapes this call: `cadrum::Solid` is `!Sync`, so handing `&Solid` to
    /// code that outlives the guard is not allowed.
    pub(crate) fn with_solid<T>(&self, handle: u64, f: impl FnOnce(&Solid) -> T) -> Result<T, String> {
        let _occt = OcctProcessGuard::acquire();
        let table = self.table();
        let solid = table.get(&handle).ok_or_else(|| invalid_handle(handle))?;
        Ok(f(solid))
    }

    /// Runs `f` with two solids borrowed under one table lock (booleans need both operands at once).
    pub(crate) fn with_two_solids<T>(
        &self,
        ha: u64,
        hb: u64,
        f: impl FnOnce(&Solid, &Solid) -> T,
    ) -> Result<T, String> {
        let _occt = OcctProcessGuard::acquire();
        let table = self.table();
        let a = table.get(&ha).ok_or_else(|| invalid_handle(ha))?;
        let b = table.get(&hb).ok_or_else(|| invalid_handle(hb))?;
        Ok(f(a, b))
    }

    /// Removes the solid behind `handle` so a consuming OCCT operation can run outside the lock.
    ///
    /// The caller owns the returned value and must put a result back with [`Self::put_back`]
    /// (contract D1: `remove` inside the lock → run unlocked → `insert` inside the lock).
    ///
    /// Unused by T1 (the transforms clone instead); provided so T3's consuming feature operations
    /// do not have to touch this file.
    #[allow(dead_code)]
    pub(crate) fn take(&self, handle: u64) -> Result<Solid, String> {
        self.table().remove(&handle).ok_or_else(|| invalid_handle(handle))
    }

    /// Re-inserts a solid under an existing handle (see [`Self::take`]).
    #[allow(dead_code)]
    pub(crate) fn put_back(&self, handle: u64, solid: Solid) {
        self.table().insert(handle, solid);
    }

    // ---- handle lifecycle (R04) -------------------------------------------

    /// Number of live solids in the handle table.
    ///
    /// A diagnostic accessor only (contract D10 keeps the tables private to the kernel layer):
    /// the OCCT feature tests use it to pin **R04** — a bridge intermediate must not survive the
    /// operation that created it, so after `n` OCCT-first features on an analytic base the table
    /// may hold at most the `n` results, never the `n` bridged inputs as well.
    pub fn handle_count(&self) -> usize {
        self.table().len()
    }

    /// Releases the solid behind `handle` (R04) and reports whether it existed.
    ///
    /// This is the only way to free a `cadrum::Solid` before the whole kernel is dropped. The
    /// returned `bool` keeps the call idempotent-friendly for RAII guards: dropping such a guard
    /// twice (or releasing an already-released handle) is a no-op, never an error.
    ///
    /// Safety of the remaining handles: OCCT `TopoDS_Shape` values are reference-counted handles,
    /// so a result shape keeps every sub-shape it references alive on its own; dropping the input
    /// solid only decrements those counts. `AutoKernel` relies on exactly that when it releases a
    /// bridge intermediate right after the feature call.
    pub fn release_handle(&self, handle: u64) -> bool {
        let _occt = OcctProcessGuard::acquire();
        // The `Solid` is dropped when the `MutexGuard` (and the temporary `Option<Solid>`) go out
        // of scope; the OCCT destructor runs refcount decrements, not a global teardown.
        let removed = self.table().remove(&handle);
        removed.is_some()
    }

    // ---- analysis bridge (WP-18.1) ----------------------------------------
    //
    // The five entry points below are the crate-level surface WP-18.2 routes its contract methods
    // (`section_cut`, `surface_analysis`, `min_distance_subshapes`, `extract_drafting_brep`, import
    // validation) onto. Each one serialises the handled body with `cadrum`'s `BinTools` writer,
    // hands the payload to `src/analysis_ffi.cpp` and answers from the real `TopoDS_Shape`; none of
    // them approximates. `OcctProcessGuard` is held for the whole call (the `BinTools` write is an
    // OCCT call too), and it is re-entrant, so nesting inside `with_solid` is safe.

    /// The `BinTools` (`Solid::write_brep`) payload of `handle`.
    ///
    /// This is OCCT's own lossless binary B-Rep, not a STEP approximation: the analysis bridge and
    /// any caller that wants to move a body across a process boundary can hand the bytes on and
    /// recover the identical shape with [`analysis_bridge::decode_brep`].
    pub fn occt_brep_bytes(&self, handle: u64) -> Result<Vec<u8>, String> {
        let _occt = OcctProcessGuard::acquire();
        self.with_solid(handle, analysis_bridge::encode_brep)?
    }

    /// Cuts `handle` with the plane through `origin` with direction `normal` (WP-18.2 `section_cut`).
    pub fn occt_section_slice(
        &self,
        handle: u64,
        origin: [f64; 3],
        normal: [f64; 3],
    ) -> Result<analysis_bridge::SectionSlice, String> {
        let _occt = OcctProcessGuard::acquire();
        let brep = self.occt_brep_bytes(handle)?;
        analysis_bridge::section_slice(&brep, origin, normal)
    }

    /// Surface value, normal and principal curvatures at `(u, v)` on `face_index` (WP-18.2
    /// `surface_analysis`).
    ///
    /// `face_index` is the 1-based `TopExp` face index, i.e. the same dense numbering
    /// [`GeometryKernelTrait::face_metadata`] reports as `face_id`.
    pub fn occt_surface_props(
        &self,
        handle: u64,
        face_index: u32,
        u: f64,
        v: f64,
    ) -> Result<analysis_bridge::SurfaceProps, String> {
        let _occt = OcctProcessGuard::acquire();
        let brep = self.occt_brep_bytes(handle)?;
        analysis_bridge::surface_props(&brep, face_index, u, v)
    }

    /// Minimum distance between two handled bodies (WP-18.2 `min_distance_subshapes` / `measure
    /// --faces a,b`).
    pub fn occt_min_distance(&self, a: u64, b: u64) -> Result<analysis_bridge::ShapeDistance, String> {
        let _occt = OcctProcessGuard::acquire();
        self.with_two_solids(a, b, |solid_a, solid_b| {
            let brep_a = analysis_bridge::encode_brep(solid_a)?;
            let brep_b = analysis_bridge::encode_brep(solid_b)?;
            analysis_bridge::dist_shapes(&brep_a, &brep_b)
        })?
    }

    /// `BRepCheck_Analyzer`, the shell count and the tolerance range of `handle`.
    ///
    /// The import path uses this to reject a body OCCT itself considers broken; it is also the
    /// primitive WP-18.2 needs before it hands a body to the IGES/HLR exporters.
    pub fn occt_check_solid(&self, handle: u64) -> Result<analysis_bridge::SolidCheck, String> {
        let _occt = OcctProcessGuard::acquire();
        let brep = self.occt_brep_bytes(handle)?;
        analysis_bridge::check_solid(&brep)
    }

    /// The full B-Rep report of `handle`: analytic/B-spline faces, 3D edges, 2D pcurves and
    /// inner/outer wires (WP-18.2 `extract_drafting_brep`, IGES type 126/128/144).
    pub fn occt_extract_brep_data(&self, handle: u64) -> Result<analysis_bridge::BrepData, String> {
        let _occt = OcctProcessGuard::acquire();
        let brep = self.occt_brep_bytes(handle)?;
        analysis_bridge::extract_brep_data(&brep)
    }

    // ---- request budget (R03) ---------------------------------------------

    /// Starts a request under `budget` (R03).
    ///
    /// The returned [`BudgetedRequest`] only orchestrates steps and records completed handles; the
    /// OCCT operations themselves become deadline-aware through the `*_with_deadline` methods
    /// below.
    pub fn request(&self, budget: crate::budget::RequestBudget) -> BudgetedRequest {
        BudgetedRequest::new(budget)
    }

    // ---- deadline-aware operations (R03) ----------------------------------

    /// [`GeometryKernelTrait::apply_fillet`] with a request wall-clock `deadline`.
    ///
    /// The deadline is checked before the selector runs and again immediately before
    /// `BRepFilletAPI_MakeFillet`; a long request therefore abandons the feature instead of
    /// running it past its budget.
    pub fn apply_fillet_with_deadline(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        radius_mm: f64,
        _feature_tag: &str,
        deadline: Option<Instant>,
    ) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
        features::apply_fillet(self, base_handle, selector, radius_mm, deadline)
    }

    /// [`GeometryKernelTrait::apply_chamfer`] with a request wall-clock `deadline` (R03).
    pub fn apply_chamfer_with_deadline(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        distance_mm: f64,
        _feature_tag: &str,
        deadline: Option<Instant>,
    ) -> Result<u64, String> {
        features::apply_chamfer(self, base_handle, selector, distance_mm, deadline)
    }

    /// [`GeometryKernelTrait::apply_shell`] with a request wall-clock `deadline` (R03).
    pub fn apply_shell_with_deadline(
        &self,
        base_handle: u64,
        open_faces: &SemanticSelectorContract,
        thickness_mm: f64,
        _feature_tag: &str,
        deadline: Option<Instant>,
    ) -> Result<u64, String> {
        features::apply_shell(self, base_handle, open_faces, thickness_mm, deadline)
    }

    /// [`GeometryKernelTrait::boolean_op`] with a request wall-clock `deadline` (R03).
    pub fn boolean_op_with_deadline(
        &self,
        base_handle: u64,
        tool_handle: u64,
        op: ConstructiveOpKind,
        _feature_tag: &str,
        deadline: Option<Instant>,
    ) -> Result<u64, String> {
        boolean::boolean_op(self, base_handle, tool_handle, op, deadline)
    }

    /// [`GeometryKernelTrait::read_step`] with a request wall-clock `deadline` (R03).
    ///
    /// The one-way analytic → OCCT bridge is `write_step` + `read_step`; both are deadline-aware so
    /// a request that already spent its budget does not pay for the bridge before failing.
    pub fn read_step_with_deadline(&self, bytes: &[u8], deadline: Option<Instant>) -> Result<u64, String> {
        io::read_step_with_deadline(self, bytes, deadline)
    }

    /// [`GeometryKernelTrait::write_step`] with a request wall-clock `deadline` (R03).
    pub fn write_step_with_deadline(&self, handle: u64, deadline: Option<Instant>) -> Result<Vec<u8>, String> {
        io::write_step_with_deadline(self, handle, deadline)
    }
}

#[cfg(not(feature = "occt"))]
impl OcctKernel {
    /// Creates a shell kernel: every operation on it fails with
    /// `Err("built without occt feature")` (see the crate-level feature-gate notes).
    pub fn new() -> Self {
        Self { _marker: PhantomData }
    }

    /// Starts a request under `budget`.
    ///
    /// The budget ledger itself does not depend on `cadrum`, so it stays available in the shell
    /// build; only the OCCT operations that would honour a deadline return the explicit
    /// `"built without occt feature"` error.
    pub fn request(&self, budget: crate::budget::RequestBudget) -> BudgetedRequest {
        BudgetedRequest::new(budget)
    }
}

#[cfg(feature = "occt")]
fn invalid_handle(handle: u64) -> String {
    // Same wording as the analytic kernel so routing diagnostics stay uniform.
    format!("Invalid solid handle {}", handle)
}

#[cfg(feature = "occt")]
impl GeometryKernelTrait for OcctKernel {
    // ---- Implemented by T1 -------------------------------------------------

    fn create_box(&self, dx: f64, dy: f64, dz: f64, _feature_tag: &str) -> Result<u64, String> {
        primitives::create_box(self, dx, dy, dz)
    }

    fn create_cylinder(
        &self,
        radius: f64,
        height: f64,
        center: [f64; 3],
        axis: [f64; 3],
        _feature_tag: &str,
    ) -> Result<u64, String> {
        primitives::create_cylinder(self, radius, height, center, axis)
    }

    fn mirror_solid(
        &self,
        base_handle: u64,
        plane_origin: [f64; 3],
        plane_normal: [f64; 3],
        merge_union: bool,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        primitives::mirror_solid(self, base_handle, plane_origin, plane_normal, merge_union)
    }

    // ---- Contract v3.5 (D18): closed analytic surface primitives (WP-K7) ---

    fn sphere_solid(&self, radius: f64, center: [f64; 3], _feature_tag: &str) -> Result<u64, String> {
        primitives::sphere_solid(self, radius, center)
    }

    fn cone_solid(
        &self,
        r1: f64,
        r2: f64,
        height: f64,
        center: [f64; 3],
        axis: [f64; 3],
        _feature_tag: &str,
    ) -> Result<u64, String> {
        primitives::cone_solid(self, r1, r2, height, center, axis)
    }

    fn torus_solid(
        &self,
        major_radius: f64,
        minor_radius: f64,
        center: [f64; 3],
        axis: [f64; 3],
        _feature_tag: &str,
    ) -> Result<u64, String> {
        primitives::torus_solid(self, major_radius, minor_radius, center, axis)
    }

    // ---- Contract v3.10 (D23, WP-22.1): free-form surfacing ----------------------------------
    //
    // Every one of these forwards to `features::surfacing`, which owns the OCCT `TKOffset` /
    // `TKFillet` / `TKTopAlgo` / `TKG3d` translation unit. The trait methods exist so the DSL and
    // `AutoKernel` can reach them; the measurements live in the `*_report` variants so a caller can
    // prove the result instead of trusting the return code.

    fn surface_pipe_shell(&self, spine: u64, profile: u64, frame: &str, make_solid: bool) -> Result<u64, String> {
        let frame = crate::features::surfacing::PipeFrame::parse(frame).ok_or_else(|| {
            format!(
                "surface_pipe_shell: unknown frame '{frame}' \
                 (corrected_frenet, frenet, constant_binormal, discrete)"
            )
        })?;
        crate::features::surfacing::pipe_shell(self, spine, profile, frame, make_solid).map(|body| body.handle)
    }

    fn surface_patch_hole(
        &self,
        body: u64,
        removed_faces: &[u32],
        continuity: &str,
        loop_index: usize,
        close_solid: bool,
    ) -> Result<u64, String> {
        self.surface_patch_report(body, removed_faces, continuity, loop_index, close_solid)
            .map(|(handle, _)| handle)
    }

    fn surface_patch_report(
        &self,
        body: u64,
        removed_faces: &[u32],
        continuity: &str,
        loop_index: usize,
        close_solid: bool,
    ) -> Result<(u64, [f64; 3]), String> {
        let continuity = crate::features::surfacing::PatchContinuity::parse(continuity)
            .ok_or_else(|| format!("surface_patch_hole: unknown continuity '{continuity}' (G0, G1, G2)"))?;
        let report =
            crate::features::surfacing::fill_patch(self, body, removed_faces, continuity, loop_index, close_solid)?;
        Ok((
            report.handle,
            [report.g0_error_mm, report.g1_error_rad, report.g2_error_per_mm],
        ))
    }

    fn surface_split(&self, object: u64, tool: u64) -> Result<Vec<u64>, String> {
        crate::features::surfacing::split(self, object, tool).map(|report| report.pieces)
    }

    fn surface_offset(&self, body: u64, offset_mm: f64) -> Result<u64, String> {
        crate::features::surfacing::offset_shape(self, body, offset_mm).map(|body| body.handle)
    }

    fn surface_thick_solid(&self, body: u64, thickness_mm: f64, closing_faces: &[u32]) -> Result<u64, String> {
        crate::features::surfacing::thick_solid(self, body, thickness_mm, closing_faces).map(|body| body.handle)
    }

    fn surface_variable_fillet(&self, body: u64, edges: &[u32], laws: &[Vec<f64>]) -> Result<u64, String> {
        self.surface_fillet_report(body, edges, laws)
            .map(|(handle, _, _, _)| handle)
    }

    fn surface_fillet_report(
        &self,
        body: u64,
        edges: &[u32],
        laws: &[Vec<f64>],
    ) -> Result<(u64, u32, u32, f64), String> {
        let report = crate::features::surfacing::fillet_variable(self, body, edges, laws)?;
        Ok((report.handle, report.contours, report.fillet_faces, report.volume_mm3))
    }

    fn surface_draft(
        &self,
        body: u64,
        direction: [f64; 3],
        angle_deg: f64,
        length_max_mm: f64,
        as_solid: bool,
    ) -> Result<u64, String> {
        crate::features::surfacing::draft(self, body, direction, angle_deg, length_max_mm, as_solid)
            .map(|body| body.handle)
    }

    fn surface_periodic_nurbs(
        &self,
        net: &aether_contracts::NurbsPatchInput<'_>,
        periodic_u: bool,
        thickness_mm: f64,
    ) -> Result<u64, String> {
        // The contract carries the **expanded** clamped knot vectors (one entry per multiplicity);
        // the OCCT constructor wants the distinct knots plus their multiplicities, so the runs are
        // compressed here. Nothing is normalised or repaired: a vector whose multiplicities cannot
        // be recovered as runs is refused.
        fn compress(op: &str, name: &str, knots: &[f64]) -> Result<(Vec<f64>, Vec<i32>), String> {
            let mut distinct: Vec<f64> = Vec::new();
            let mut mults: Vec<i32> = Vec::new();
            for knot in knots {
                if !knot.is_finite() {
                    return Err(format!("{op}: {name} contains a non-finite knot value"));
                }
                match distinct.last() {
                    Some(last) if *last == *knot => *mults.last_mut().expect("mult tracks distinct") += 1,
                    _ => {
                        distinct.push(*knot);
                        mults.push(1);
                    }
                }
            }
            Ok((distinct, mults))
        }
        let op = "surface_periodic_nurbs";
        let (knots_u, mult_u) = compress(op, "knots_u", net.knots_u)?;
        let (knots_v, mult_v) = compress(op, "knots_v", net.knots_v)?;
        let mut poles: Vec<f64> = Vec::with_capacity(net.control_points.len() * 3);
        for point in net.control_points {
            poles.extend_from_slice(point);
        }
        let periodic = crate::features::surfacing::PeriodicNet {
            poles: &poles,
            nu: net.nu,
            nv: net.nv,
            degree_u: net.degree_u,
            degree_v: net.degree_v,
            knots_u: &knots_u,
            mult_u: &mult_u,
            knots_v: &knots_v,
            mult_v: &mult_v,
            weights: net.weights,
        };
        crate::features::surfacing::nurbs_periodic(self, &periodic, periodic_u, thickness_mm)
            .map(|body| body.payload_handle)
    }

    fn surface_section_radii(&self, body: u64, origin: [f64; 3], normal: [f64; 3]) -> Result<(Vec<f64>, u32), String> {
        let (arcs, edges) = crate::features::surfacing::section_arc_radii(self, body, origin, normal)?;
        Ok((arcs.into_iter().map(|arc| arc.radius_mm).collect(), edges))
    }

    fn surface_brep_bytes(&self, handle: u64) -> Result<Vec<u8>, String> {
        crate::features::surfacing::brep_bytes(self, handle)
    }

    // ---- Contract v3.6 (D19): NURBS control-net input (WP-K8) ---------------

    fn nurbs_patch(
        &self,
        net: &aether_contracts::NurbsPatchInput<'_>,
        thickness_mm: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        nurbs::kernel_nurbs_patch(self, net, thickness_mm)
    }

    fn nurbs_surface_solid(
        &self,
        net: &aether_contracts::NurbsPatchInput<'_>,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        nurbs::kernel_nurbs_surface_solid(self, net)
    }

    // ---- Contract v3.9 (D22): involute gears / helical sweeps / metric threads (WP-I8) ----

    fn involute_gear_solid(
        &self,
        spec: &aether_contracts::InvoluteGearSpec,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        gear::kernel_involute_gear_solid(self, spec)
    }

    fn helical_solid(&self, spec: &aether_contracts::HelicalSweepSpec, _feature_tag: &str) -> Result<u64, String> {
        gear::kernel_helical_solid(self, spec)
    }

    fn metric_thread_solid(
        &self,
        spec: &aether_contracts::MetricThreadSpec,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        gear::kernel_metric_thread_solid(self, spec)
    }

    fn translate_solid(&self, base_handle: u64, delta: [f64; 3], _feature_tag: &str) -> Result<u64, String> {
        primitives::translate_solid(self, base_handle, delta)
    }

    fn rotate_solid(
        &self,
        base_handle: u64,
        axis: [f64; 3],
        angle_deg: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        primitives::rotate_solid(self, base_handle, axis, angle_deg)
    }

    fn scale_solid(&self, base_handle: u64, factor: f64, _feature_tag: &str) -> Result<u64, String> {
        primitives::scale_solid(self, base_handle, factor)
    }

    fn solid_metrics(&self, h: u64) -> Result<SolidMetricsContract, String> {
        metrics::solid_metrics(self, h)
    }

    // ---- Pending: T2 (boolean + STEP IO) -----------------------------------

    // ---- WP-K9 / R24: tolerance system (contract v3.7 D20) -----------------

    /// Contract v3.7 D20.1: an OCCT body's tolerance is `Precision::Confusion()`.
    ///
    /// Only the **body level** is reportable: `cadrum` exposes no `BRep_Tool::Tolerance`, so the
    /// per-entity lists are empty and the note names the limitation. Reporting a made-up per-face
    /// number would be exactly the kind of silent lie D17 forbids.
    fn tolerance_report(&self, handle: u64) -> Result<aether_contracts::ToleranceReportContract, String> {
        self.with_solid(handle, |_| ())?;
        let report = crate::mesh::occt_body_tolerance_report();
        report.validate()?;
        Ok(report)
    }

    /// Contract v3.7 D20.3: sew the body through OCCT's own sewing operator at the requested
    /// target tolerance.
    ///
    /// `cadrum::Solid::sew` succeeds only when the faces form **exactly one closed shell** (contract
    /// D6), so an `Ok` here is a real "OCCT closed it" answer, not a guess. What this backend cannot
    /// do is say *how many* gaps were absorbed and what the largest residual was — the bridge
    /// exposes no sewing diagnostics — so the report marks its accounting unavailable instead of
    /// reporting zeroes that a caller would read as "there was nothing to sew".
    fn sew_solid(
        &self,
        handle: u64,
        target_tolerance_mm: f64,
    ) -> Result<(u64, aether_contracts::SewReportContract), String> {
        if !target_tolerance_mm.is_finite() || target_tolerance_mm <= 0.0 {
            return Err(format!(
                "sew_solid: target tolerance must be finite and > 0 mm, got {target_tolerance_mm}"
            ));
        }
        if target_tolerance_mm > aether_contracts::MAX_ENTITY_TOLERANCE_MM {
            return Err(format!(
                "sew_solid: target tolerance {target_tolerance_mm} mm exceeds the maximum supported \
                 {} mm",
                aether_contracts::MAX_ENTITY_TOLERANCE_MM
            ));
        }
        let attempt = self.with_solid(handle, |solid| {
            cadrum::Solid::sew(solid.iter_face(), target_tolerance_mm)
        })?;
        match attempt {
            Ok(sewn) => {
                let new_handle = self.insert_new(sewn);
                let report = aether_contracts::SewReportContract {
                    target_tolerance_mm,
                    gaps_found: 0,
                    gaps_absorbed: 0,
                    gaps_remaining: 0,
                    max_residual_mm: 0.0,
                    vertices_merged: 0,
                    status: aether_contracts::SewStatusContract::Sealed,
                    warning: None,
                    accounting: "unavailable: cadrum exposes no sewing diagnostics; OCCT Sewing reported a \
                         single closed shell at the requested tolerance (contract D6), but the \
                         per-gap count and the largest residual are not measurable through the bridge"
                        .to_string(),
                    backend: "occt".to_string(),
                    result_representation: "occt_sewed_brep".to_string(),
                };
                report.validate()?;
                Ok((new_handle, report))
            }
            Err(error) => Err(format!(
                "sew_solid(handle {handle}, target {target_tolerance_mm} mm): OCCT sewing did not \
                 produce a single closed shell (cadrum: {error}); the body is left untouched"
            )),
        }
    }

    fn boolean_op(
        &self,
        _base_handle: u64,
        _tool_handle: u64,
        _op: ConstructiveOpKind,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        boolean::boolean_op(self, _base_handle, _tool_handle, _op, None)
    }

    fn write_step(&self, h: u64) -> Result<Vec<u8>, String> {
        io::write_step(self, h)
    }

    fn read_step(&self, bytes: &[u8]) -> Result<u64, String> {
        io::read_step(self, bytes)
    }

    // ---- Pending: T3 (features) --------------------------------------------

    fn apply_fillet(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        radius_mm: f64,
        _feature_tag: &str,
    ) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
        features::apply_fillet(self, base_handle, selector, radius_mm, None)
    }

    fn apply_chamfer(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        distance_mm: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        features::apply_chamfer(self, base_handle, selector, distance_mm, None)
    }

    fn apply_shell(
        &self,
        base_handle: u64,
        open_faces: &SemanticSelectorContract,
        thickness_mm: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        features::apply_shell(self, base_handle, open_faces, thickness_mm, None)
    }

    // ---- Pending: T4 (semantic selector) -----------------------------------

    fn query_selector(&self, handle: u64, selector: &SemanticSelectorContract) -> Result<Vec<u32>, String> {
        selector::query_selector(self, handle, selector)
    }

    // ---- Pending: T2m (mesh / metadata / snapshot) --------------------------

    fn solid_mesh(&self, h: u64) -> Result<TessellatedSolidContract, String> {
        mesh::solid_mesh(self, h)
    }

    fn face_metadata(&self, h: u64) -> Result<Vec<FaceMetadataContract>, String> {
        mesh::face_metadata(self, h)
    }

    fn edge_metadata(&self, h: u64) -> Result<Vec<EdgeMetadataContract>, String> {
        mesh::edge_metadata(self, h)
    }

    fn export_snapshot(
        &self,
        handle: u64,
        step_index: usize,
        feature_name: &str,
        op_kind: ConstructiveOpKind,
        span: SourceSpanContract,
    ) -> Result<ConstructiveStepSnapshot, String> {
        mesh::export_snapshot(self, handle, step_index, feature_name, op_kind, span)
    }

    fn set_mass_density_kg_m3(&self, density_kg_m3: Option<f64>) -> Result<(), String> {
        self.set_material_density(density_kg_m3)
    }

    fn mass_density_kg_m3(&self) -> Option<f64> {
        self.material_density()
    }

    // ---- Analytic-only in Phase 15A (contract D16 #3/#4/#6/#7/#8) -----------

    fn extrude_polygon(
        &self,
        _pts_2d: &[[f64; 2]],
        _plane_origin: [f64; 3],
        _plane_normal: [f64; 3],
        _distance: f64,
        _draft_deg: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(ANALYTIC_ONLY_EXTRUDE.into())
    }

    fn revolve_profile(
        &self,
        _profile_rz: &[[f64; 2]],
        _axis_origin: [f64; 3],
        _axis_dir: [f64; 3],
        _angle_deg: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(ANALYTIC_ONLY_REVOLVE.into())
    }

    fn sweep_profile(
        &self,
        _profile_2d: &[[f64; 2]],
        _path_3d: &[[f64; 3]],
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(ANALYTIC_ONLY_SWEEP.into())
    }

    fn loft_sections(&self, _sections: &[Vec<[f64; 3]>], _feature_tag: &str) -> Result<u64, String> {
        Err(ANALYTIC_ONLY_LOFT.into())
    }
}

// These four never route to OCCT in Phase 15A (contract D16 #3/#4/#6/#7/#8): they take no handle
// operand, the analytic kernel is the designated implementer, and `extrude_polygon` with draft is
// impossible here because cadrum has no draft API (contract D8). Returning an explicit error —
// rather than silently ignoring the call — keeps the routing matrix honest.
#[cfg(feature = "occt")]
pub(crate) const ANALYTIC_ONLY_EXTRUDE: &str =
    "T1: extrude_polygon is analytic-only in Phase 15A (contract D16 #3/#4); the OCCT backend does not implement it";
#[cfg(feature = "occt")]
pub(crate) const ANALYTIC_ONLY_REVOLVE: &str =
    "T1: revolve_profile is analytic-only in Phase 15A (contract D16 #6); the OCCT backend does not implement it";
#[cfg(feature = "occt")]
pub(crate) const ANALYTIC_ONLY_SWEEP: &str =
    "T1: sweep_profile is analytic-only in Phase 15A (contract D16 #7); the OCCT backend does not implement it";
#[cfg(feature = "occt")]
pub(crate) const ANALYTIC_ONLY_LOFT: &str =
    "T1: loft_sections is analytic-only in Phase 15A (contract D16 #8); the OCCT backend does not implement it";

// ---- Shell form: `--no-default-features` (cadrum is not linked) -------------
//
// `OcctKernel` must stay nameable and must keep implementing `GeometryKernelTrait`, but there is no
// OCCT behind it. Every method returns the same explicit error instead of inheriting the trait's
// defaults: `apply_chamfer`, `mirror_solid` and `translate_solid` default to `Ok(base_handle)`,
// which on a table-less kernel would be a silent no-op — exactly what contracts D12/D15 forbid.
// The shell needs no `#[allow(dead_code)]`: it has no state, no helper functions, and no constants
// that could go unused.

#[cfg(not(feature = "occt"))]
const BUILT_WITHOUT_OCCT: &str = "built without occt feature";

#[cfg(not(feature = "occt"))]
impl GeometryKernelTrait for OcctKernel {
    fn create_box(&self, _dx: f64, _dy: f64, _dz: f64, _feature_tag: &str) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn create_cylinder(
        &self,
        _radius: f64,
        _height: f64,
        _center: [f64; 3],
        _axis: [f64; 3],
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn extrude_polygon(
        &self,
        _pts_2d: &[[f64; 2]],
        _plane_origin: [f64; 3],
        _plane_normal: [f64; 3],
        _distance: f64,
        _draft_deg: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn boolean_op(
        &self,
        _base_handle: u64,
        _tool_handle: u64,
        _op: ConstructiveOpKind,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn tolerance_report(&self, _handle: u64) -> Result<aether_contracts::ToleranceReportContract, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn sew_solid(
        &self,
        _handle: u64,
        _target_tolerance_mm: f64,
    ) -> Result<(u64, aether_contracts::SewReportContract), String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn apply_fillet(
        &self,
        _base_handle: u64,
        _selector: &SemanticSelectorContract,
        _radius_mm: f64,
        _feature_tag: &str,
    ) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn apply_chamfer(
        &self,
        _base_handle: u64,
        _selector: &SemanticSelectorContract,
        _distance_mm: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn revolve_profile(
        &self,
        _profile_rz: &[[f64; 2]],
        _axis_origin: [f64; 3],
        _axis_dir: [f64; 3],
        _angle_deg: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn sweep_profile(
        &self,
        _profile_2d: &[[f64; 2]],
        _path_3d: &[[f64; 3]],
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn loft_sections(&self, _sections: &[Vec<[f64; 3]>], _feature_tag: &str) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn mirror_solid(
        &self,
        _base_handle: u64,
        _plane_origin: [f64; 3],
        _plane_normal: [f64; 3],
        _merge_union: bool,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn sphere_solid(&self, _radius: f64, _center: [f64; 3], _feature_tag: &str) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn cone_solid(
        &self,
        _r1: f64,
        _r2: f64,
        _height: f64,
        _center: [f64; 3],
        _axis: [f64; 3],
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn torus_solid(
        &self,
        _major_radius: f64,
        _minor_radius: f64,
        _center: [f64; 3],
        _axis: [f64; 3],
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn nurbs_patch(
        &self,
        _net: &aether_contracts::NurbsPatchInput<'_>,
        _thickness_mm: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn nurbs_surface_solid(
        &self,
        _net: &aether_contracts::NurbsPatchInput<'_>,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn involute_gear_solid(
        &self,
        _spec: &aether_contracts::InvoluteGearSpec,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn helical_solid(&self, _spec: &aether_contracts::HelicalSweepSpec, _feature_tag: &str) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn metric_thread_solid(
        &self,
        _spec: &aether_contracts::MetricThreadSpec,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn translate_solid(&self, _base_handle: u64, _delta: [f64; 3], _feature_tag: &str) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn rotate_solid(
        &self,
        _base_handle: u64,
        _axis: [f64; 3],
        _angle_deg: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn scale_solid(&self, _base_handle: u64, _factor: f64, _feature_tag: &str) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn apply_shell(
        &self,
        _base_handle: u64,
        _open_faces: &SemanticSelectorContract,
        _thickness_mm: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn query_selector(&self, _handle: u64, _selector: &SemanticSelectorContract) -> Result<Vec<u32>, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn export_snapshot(
        &self,
        _handle: u64,
        _step_index: usize,
        _feature_name: &str,
        _op_kind: ConstructiveOpKind,
        _span: SourceSpanContract,
    ) -> Result<ConstructiveStepSnapshot, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn solid_metrics(&self, _h: u64) -> Result<SolidMetricsContract, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn solid_mesh(&self, _h: u64) -> Result<TessellatedSolidContract, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn face_metadata(&self, _h: u64) -> Result<Vec<FaceMetadataContract>, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn edge_metadata(&self, _h: u64) -> Result<Vec<EdgeMetadataContract>, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn write_step(&self, _h: u64) -> Result<Vec<u8>, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }

    fn read_step(&self, _bytes: &[u8]) -> Result<u64, String> {
        Err(BUILT_WITHOUT_OCCT.into())
    }
}
