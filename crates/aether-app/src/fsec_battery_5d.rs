//! Five-dimensional (5D) physical verification reports for the FSEC 128S1P battery pack.
//!
//! Wrong question answered by the old audits: *"do any solids interpenetrate?"*. Zero clash does
//! **not** mean assembled. This module answers the four physical questions that the P0 defect list
//! (`docs/FSEC_BATTERY_PLAN_R2.md` §3.1) actually turned on:
//!
//! 1. [`AntiFloatReport`] — is every one of the 777 instances in contact with a support?
//! 2. [`CircuitTopologyReport`] — is the 16S string really continuous, polarity-correct and free of
//!    same-cell +/− busbar shorts?
//! 3. [`FlowSealReport`] — does the intake see the fin channels, are the wall penetrations sealed,
//!    does the O-ring groove sit inside the endplate, does the EPDM band close all round?
//! 4. [`ElectricalClearanceReport`] — is every HV part at least 12 mm from chassis/LV parts?
//!
//! # Design contract
//!
//! `fsec_battery.rs` owns the private model types (`MasterAsset`, `PlacedInstance`, ...). This
//! module deliberately owns **no** model type: the caller converts its live model into the
//! lightweight seam structs below ([`InstanceLite`], [`SeriesCellLite`], ...), all expressed in
//! **world millimetres**, and calls [`emit_reports`]. Geometry is analysed from triangle soups
//! (`TriLite` is byte-for-byte the workspace `aether_assembly::interference::Tri` layout), so the
//! numbers agree with the clash audit.
//!
//! # Honesty rules
//!
//! * Thresholds live only in the constants below, each citing its source clause.
//! * Every item that cannot be decided from the supplied geometry is reported as `Unknown`
//!   *never* as a pass; `passed` is `false` whenever any `Unknown`, marginal band or missing
//!   measurement exists.
//! * An empty input inventory is not a vacuous pass: reports that need input say so.
//! * No filesystem, no subprocess, no CATIA — pure serialisable analysis.
//!
//! # Wiring recipe (owner of `fsec_battery.rs`)
//!
//! 1. Convert the model once, after every instance has been placed:
//!    `let tris = transform_triangles(&local_tris_cache[&inst.part_number], &inst.pose);`
//!    `InstanceLite::from_world_mesh(name, part_number, subsystem, tris)`.
//! 2. Circuit seam: `cell_tab_local_boxes(...)` gives the two tab envelopes in the cell master
//!    frame; place them with `transform_aabb_box(local, rotation_rows(pose), translation(pose))`.
//!    Busbars become `BusbarLite::from_world_mesh(...)` from their world triangles.
//! 3. Flow/seal and electrical seams: see [`FlowSealInput`], [`ElectricalInput`].
//! 4. `let reports = emit_reports(&FiveDInput { instances, circuit: Some(..), flow_seal: Some(..),
//!    electrical: Some(..) });`
//! 5. Add the four report fields of [`FiveDReports`] to `FsecBuildReport` **as top-level fields**
//!    (`anti_float_report`, `circuit_topology_report`, `flow_seal_report`,
//!    `electrical_clearance_report`); nesting them under one key would hide them from
//!    `audit_spec_cad.py`.

use aether_assembly::interference::{evaluate_pair_bvh, mesh_min_distance, mesh_min_distance_bvh, TriBvh};
use nalgebra::Vector3;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// 1. Verdict thresholds — single source of truth
// ---------------------------------------------------------------------------

/// Anti-float support threshold.
///
/// Source: `.agents/skills/aether-cad-spec-modeling/references/spec-to-contract-checklist.md`
/// §2 维度2 (Anti-Float Gate): an instance only counts as supported when its minimum surface gap to
/// a neighbour is `d_min <= 0.05 mm`.
pub const CONTACT_MAX_GAP_MM: f64 = 0.05;

/// `FLOATING_PART` threshold.
///
/// Same source as [`CONTACT_MAX_GAP_MM`]: `d_min > 0.2 mm` is a floating defect. The open band
/// `(0.05, 0.2]` is *indeterminate* and is reported as [`SupportVerdict::Marginal`] — it is never
/// silently upgraded to a pass.
pub const FLOAT_MIN_GAP_MM: f64 = 0.2;

/// Welded busbar-to-tab face gap limit.
///
/// Source: `docs/FSEC_BATTERY_PLAN_R2.md` §五 L3-1 (P0-1): "焊面贴合间隙 `<= 0.05 mm`".
pub const WELD_FACE_MAX_GAP_MM: f64 = 0.05;

/// Minimum projected busbar/tab overlap (fraction of the tab footprint) that is treated as a
/// *potential* electrical contact. Any smaller overlap is considered stray geometry.
///
/// Source: §五 L3-1 — a busbar must not "同时覆盖同芯正负极耳"; the coverage test is a projected
/// (X-Y) footprint test, so a conservative 2 % floor is used to reject edge-touching only.
pub const COVERAGE_CONTACT_MIN_FRACTION: f64 = 0.02;

/// Fraction of a cell tab footprint that must sit under the busbar before a weld joint is claimed.
/// Majority coverage is required so a bar that merely grazes the tab cannot fake a series link.
pub const WELD_MIN_COVERAGE_FRACTION: f64 = 0.5;

/// High-voltage electrical clearance (3D Euclidean).
///
/// Source: checklist §2 维度3: `>= 12 mm` Euclidean; surface creepage (`>= 20 mm`) is explicitly
/// *not* computed — see [`ElectricalClearanceReport::creepage_status`].
pub const HV_MIN_CLEARANCE_MM: f64 = 12.0;

/// Minimum fraction of an intake opening projection that must see *down a fin channel* for the
/// intake to be judged unobstructed.
///
/// Source: `docs/FSEC_BATTERY_PLAN_R2.md` §五 L3-2 / checklist §2 维度4 — the solid fin base plate
/// must not face the intake. The fin comb is 1.2 mm metal at 4 mm pitch (~70 % open channel), so
/// requiring a majority of samples to see the full channel depth rejects a reversed base plate.
pub const INTAKE_MIN_CHANNEL_FRACTION: f64 = 0.5;

/// Default depth (mm) a +Z ray must travel unobstructed through the fin channel before it counts as
/// "seeing the fins". The fin height is 20 mm (P0-2), so 15 mm proves the channel is open rather
/// than the ray immediately hitting a base plate.
pub const INTAKE_DEFAULT_MIN_SIGHT_DEPTH_MM: f64 = 15.0;

/// Tolerance on the O-ring groove containment inside the endplate thickness interval.
/// Source: checklist §2 维度4 / §五 L3-5 — the groove must lie inside `[X_wall_start, X_wall_end]`;
/// zero tolerance (no default pass).
pub const ORING_CONTAIN_TOL_MM: f64 = 0.0;

/// EPDM seal band closure gap limit — same 0.05 mm contact rule as the anti-float gate.
/// Source: checklist §2 维度4 (密封带闭合) and `docs/FSEC_BATTERY_PLAN_R2.md` §一 L3.
pub const SEAL_CONTACT_MAX_GAP_MM: f64 = 0.05;

/// Numerical slack for comparing gaps/distances expressed in millimetres.
pub const GAP_EPS_MM: f64 = 1e-9;

/// Samples per axis used to test which fraction of a tab footprint is covered by a busbar.
pub const COVERAGE_SAMPLES_PER_AXIS: usize = 4;

const SOURCE_ANTI_FLOAT: &str =
    "checklist spec-to-contract-checklist.md §2 dim2: contact <= 0.05 mm, floating > 0.2 mm";
const SOURCE_CIRCUIT: &str =
    "PLAN_R2 §5 L3-1 (P0-1): weld face <= 0.05 mm, both tabs of one cell must not share a busbar";
const SOURCE_FLOW_SEAL: &str =
    "PLAN_R2 §5 L3-2/L3-5 + checklist §2 dim4: intake sees fin channels, no open wall holes, O-ring groove inside endplate, seal band closed";
const SOURCE_ELECTRICAL: &str =
    "checklist spec-to-contract-checklist.md §2 dim3: HV Euclidean clearance >= 12 mm (creepage = unknown)";

// ---------------------------------------------------------------------------
// 2. Seam types — the only interface between `fsec_battery.rs` and this module
// ---------------------------------------------------------------------------

/// World-space triangle, identical layout to `aether_assembly::interference::Tri`.
pub type TriLite = [[f64; 3]; 3];

/// World-space axis-aligned bounding box: `[xmin, ymin, zmin, xmax, ymax, zmax]` (mm).
pub type AabbLite = [f64; 6];

/// Sentinel for "no geometry": an inverted, non-finite box.
pub const EMPTY_AABB_LITE: AabbLite = [
    f64::INFINITY,
    f64::INFINITY,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NEG_INFINITY,
    f64::NEG_INFINITY,
];

/// 4x4 identity rotation expressed row-major, for [`transform_aabb`].
pub const IDENTITY_ROTATION_ROWS: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// One placed instance of the pack, already transformed into world millimetres.
///
/// `triangles` is the authoritative geometry. When it is empty the instance is treated as an
/// opaque AABB: that is enough to prove *floating* (a box gap is a lower bound of the surface gap)
/// but never enough to prove contact, so the analyses downgrade it to `Unknown`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceLite {
    pub instance_name: String,
    pub part_number: String,
    pub subsystem: String,
    /// World translation of the instance origin (mm). Informational only.
    pub translation: [f64; 3],
    /// Orientation as intrinsic Z-Y-X Euler angles (deg). Informational only — all geometric
    /// judgements use the already-transformed `triangles`/`aabb`.
    pub rotation_zyx_deg: [f64; 3],
    /// World AABB; recomputed from `triangles` when a triangle soup is supplied.
    pub aabb: AabbLite,
    /// World triangle soup of the placed solid.
    pub triangles: Vec<TriLite>,
}

impl InstanceLite {
    /// Build an instance from world-space triangles; the AABB is derived from the mesh.
    pub fn from_world_mesh(
        instance_name: impl Into<String>,
        part_number: impl Into<String>,
        subsystem: impl Into<String>,
        triangles: Vec<TriLite>,
    ) -> Self {
        let aabb = aabb_of_triangles(&triangles).unwrap_or(EMPTY_AABB_LITE);
        Self {
            instance_name: instance_name.into(),
            part_number: part_number.into(),
            subsystem: subsystem.into(),
            translation: [0.0; 3],
            rotation_zyx_deg: [0.0; 3],
            aabb,
            triangles,
        }
    }

    /// Build an AABB-only instance (no mesh): used only when a triangle soup is unavailable.
    pub fn from_world_aabb(
        instance_name: impl Into<String>,
        part_number: impl Into<String>,
        subsystem: impl Into<String>,
        aabb: AabbLite,
    ) -> Self {
        Self {
            instance_name: instance_name.into(),
            part_number: part_number.into(),
            subsystem: subsystem.into(),
            translation: [0.0; 3],
            rotation_zyx_deg: [0.0; 3],
            aabb,
            triangles: Vec::new(),
        }
    }

    /// True when an exact triangle mesh is available for this instance.
    pub fn has_mesh(&self) -> bool {
        !self.triangles.is_empty()
    }

    /// Usable world AABB: from the mesh when present, otherwise the declared box.
    pub fn effective_aabb(&self) -> Option<AabbLite> {
        if self.has_mesh() {
            aabb_of_triangles(&self.triangles)
        } else if aabb_is_valid(&self.aabb) {
            Some(self.aabb)
        } else {
            None
        }
    }
}

/// Transform a local AABB by a row-major rotation matrix and a translation.
///
/// All eight corners are transformed and re-boxed, so the result is a conservative world AABB for
/// any rigid rotation. Callers with a nalgebra `Isometry3<f64>` can flatten
/// `pose.rotation.to_rotation_matrix().matrix()` into the nine entries and pass
/// `[pose.translation.x, pose.translation.y, pose.translation.z]`.
pub fn transform_aabb(
    local_min: [f64; 3],
    local_max: [f64; 3],
    rotation_rows: [[f64; 3]; 3],
    translation: [f64; 3],
) -> AabbLite {
    let mut out = EMPTY_AABB_LITE;
    for &x in &[local_min[0], local_max[0]] {
        for &y in &[local_min[1], local_max[1]] {
            for &z in &[local_min[2], local_max[2]] {
                let wx = rotation_rows[0][0] * x + rotation_rows[0][1] * y + rotation_rows[0][2] * z + translation[0];
                let wy = rotation_rows[1][0] * x + rotation_rows[1][1] * y + rotation_rows[1][2] * z + translation[1];
                let wz = rotation_rows[2][0] * x + rotation_rows[2][1] * y + rotation_rows[2][2] * z + translation[2];
                out[0] = out[0].min(wx);
                out[1] = out[1].min(wy);
                out[2] = out[2].min(wz);
                out[3] = out[3].max(wx);
                out[4] = out[4].max(wy);
                out[5] = out[5].max(wz);
            }
        }
    }
    out
}

/// Transform a packed local box `[xmin, ymin, zmin, xmax, ymax, zmax]` — the layout returned by
/// [`cell_tab_local_boxes`] — into a world AABB.
pub fn transform_aabb_box(local: AabbLite, rotation_rows: [[f64; 3]; 3], translation: [f64; 3]) -> AabbLite {
    transform_aabb(
        [local[0], local[1], local[2]],
        [local[3], local[4], local[5]],
        rotation_rows,
        translation,
    )
}

/// Closed rectangular loop of points at a constant Z, sampled at about `step_mm` per edge.
///
/// Convenience for the [`SealBandLite`] interface loops: each edge excludes its end point (the next
/// edge starts there), so the returned sequence is a gap-free closed loop and the largest spacing
/// between consecutive points never exceeds `step_mm`.
pub fn rect_loop_points(x0: f64, y0: f64, x1: f64, y1: f64, z: f64, step_mm: f64) -> Vec<[f64; 3]> {
    let step = if step_mm > 0.0 { step_mm } else { 25.0 };
    let corners = [
        ([x0, y0], [x1, y0]),
        ([x1, y0], [x1, y1]),
        ([x1, y1], [x0, y1]),
        ([x0, y1], [x0, y0]),
    ];
    let mut out: Vec<[f64; 3]> = Vec::new();
    for (a, b) in corners {
        let len = ((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1])).sqrt();
        let count = (len / step).ceil().max(1.0) as usize;
        for index in 0..count {
            let t = index as f64 / count as f64;
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, z]);
        }
    }
    out
}

/// Local (cell master frame) AABB envelopes of the two electrode tabs, derived from the same
/// formulas as `build_cell_lod200()`:
/// `make_box_at(0.3, 14.0, tab_height + 0.2, [0.5*(t-0.3), cy +/- 18 - 7, cell_height - 0.2])`.
///
/// Returns `(positive_tab, negative_tab)` in the *unrotated* cell frame; use [`transform_aabb`]
/// with the instance pose to place them in world millimetres. Cells that are electrically flipped
/// are handled by the caller swapping the two boxes.
pub fn cell_tab_local_boxes(
    cell_thickness_mm: f64,
    cell_width_mm: f64,
    cell_height_mm: f64,
    tab_height_mm: f64,
    tab_y_pitch_mm: f64,
    tab_y_half_width_mm: f64,
) -> (AabbLite, AabbLite) {
    let tab_x0 = 0.5 * (cell_thickness_mm - 0.3);
    let tab_x1 = tab_x0 + 0.3;
    let cy = 0.5 * cell_width_mm;
    let z0 = cell_height_mm - 0.2;
    let z1 = z0 + tab_height_mm + 0.2;
    let pos = [
        tab_x0,
        cy + tab_y_pitch_mm - tab_y_half_width_mm,
        z0,
        tab_x1,
        cy + tab_y_pitch_mm + tab_y_half_width_mm,
        z1,
    ];
    let neg = [
        tab_x0,
        cy - tab_y_pitch_mm - tab_y_half_width_mm,
        z0,
        tab_x1,
        cy - tab_y_pitch_mm + tab_y_half_width_mm,
        z1,
    ];
    (pos, neg)
}

// ---------------------------------------------------------------------------
// 3. Small geometry helpers
// ---------------------------------------------------------------------------

fn aabb_is_valid(a: &AabbLite) -> bool {
    a.iter().all(|v| v.is_finite()) && a[0] <= a[3] && a[1] <= a[4] && a[2] <= a[5]
}

fn aabb_of_triangles(tris: &[TriLite]) -> Option<AabbLite> {
    let mut out = EMPTY_AABB_LITE;
    let mut any = false;
    for tri in tris {
        for p in tri {
            any = true;
            out[0] = out[0].min(p[0]);
            out[1] = out[1].min(p[1]);
            out[2] = out[2].min(p[2]);
            out[3] = out[3].max(p[0]);
            out[4] = out[4].max(p[1]);
            out[5] = out[5].max(p[2]);
        }
    }
    if any {
        Some(out)
    } else {
        None
    }
}

/// Euclidean distance between two AABBs (`0` when they overlap). Lower bound of the mesh distance.
fn aabb_distance(a: &AabbLite, b: &AabbLite) -> f64 {
    let mut sum = 0.0;
    for k in 0..3 {
        let d = (b[k] - a[k + 3]).max(a[k] - b[k + 3]).max(0.0);
        sum += d * d;
    }
    sum.sqrt()
}

fn aabb_overlaps(a: &AabbLite, b: &AabbLite) -> bool {
    a[0] <= b[3] + GAP_EPS_MM
        && b[0] <= a[3] + GAP_EPS_MM
        && a[1] <= b[4] + GAP_EPS_MM
        && b[1] <= a[4] + GAP_EPS_MM
        && a[2] <= b[5] + GAP_EPS_MM
        && b[2] <= a[5] + GAP_EPS_MM
}

fn finite_or_none(v: f64) -> Option<f64> {
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn normalize3(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if !len.is_finite() || len < 1e-9 {
        None
    } else {
        Some([v[0] / len, v[1] / len, v[2] / len])
    }
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn point_at(origin: [f64; 3], dir: [f64; 3], t: f64) -> [f64; 3] {
    [origin[0] + dir[0] * t, origin[1] + dir[1] * t, origin[2] + dir[2] * t]
}

/// A mesh BVH plus the mesh itself, kept together for point queries and pair distances.
struct MeshCache {
    aabbs: Vec<Option<AabbLite>>,
    meshes: Vec<Option<TriBvh>>,
}

impl MeshCache {
    fn build(instances: &[InstanceLite]) -> Self {
        Self {
            aabbs: instances.iter().map(InstanceLite::effective_aabb).collect(),
            meshes: instances
                .iter()
                .map(|inst| {
                    if inst.has_mesh() {
                        Some(TriBvh::build(&inst.triangles))
                    } else {
                        None
                    }
                })
                .collect(),
        }
    }

    fn bvh(&self, index: usize) -> Option<&TriBvh> {
        self.meshes.get(index).and_then(|mesh| mesh.as_ref())
    }

    fn aabb(&self, index: usize) -> Option<AabbLite> {
        self.aabbs.get(index).and_then(|a| *a)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GapMeasure {
    /// Exact triangle-mesh surface distance (BVH-accelerated, same primitive as the clash audit).
    ExactMesh,
    /// Closed meshes interpenetrate / one contains the other: gap is zero by definition.
    MeshOverlap,
    /// Only bounding boxes were available; the reported gap is a *lower bound* of the true gap.
    AabbLowerBound,
}

#[derive(Debug, Clone, Copy)]
struct MeasuredPair {
    gap_mm: f64,
    measure: GapMeasure,
}

fn measured_pair_gap(
    aabb_a: &AabbLite,
    aabb_b: &AabbLite,
    mesh_a: Option<&TriBvh>,
    mesh_b: Option<&TriBvh>,
) -> MeasuredPair {
    match (mesh_a, mesh_b) {
        (Some(ba), Some(bb)) => {
            if aabb_overlaps(aabb_a, aabb_b) && evaluate_pair_bvh(ba, bb).is_some() {
                MeasuredPair {
                    gap_mm: 0.0,
                    measure: GapMeasure::MeshOverlap,
                }
            } else {
                MeasuredPair {
                    gap_mm: mesh_min_distance_bvh(ba, bb),
                    measure: GapMeasure::ExactMesh,
                }
            }
        }
        _ => MeasuredPair {
            gap_mm: aabb_distance(aabb_a, aabb_b),
            measure: GapMeasure::AabbLowerBound,
        },
    }
}

/// Point-to-mesh distance (unsigned). `NaN` when the mesh is empty.
fn point_mesh_distance(mesh: &TriBvh, p: [f64; 3]) -> f64 {
    if mesh.is_empty() {
        return f64::NAN;
    }
    mesh.unsigned_distance(Vector3::new(p[0], p[1], p[2]))
}

/// Moller-Trumbore ray/triangle intersection; returns the ray parameter `t > 0`.
fn ray_triangle_t(origin: [f64; 3], dir: [f64; 3], tri: &TriLite) -> Option<f64> {
    let edge1 = [tri[1][0] - tri[0][0], tri[1][1] - tri[0][1], tri[1][2] - tri[0][2]];
    let edge2 = [tri[2][0] - tri[0][0], tri[2][1] - tri[0][1], tri[2][2] - tri[0][2]];
    let h = cross3(dir, edge2);
    let det = dot3(edge1, h);
    if det.abs() < 1e-14 {
        return None;
    }
    let inv_det = 1.0 / det;
    let s = [origin[0] - tri[0][0], origin[1] - tri[0][1], origin[2] - tri[0][2]];
    let u = dot3(s, h) * inv_det;
    if !(-1e-12..=1.0 + 1e-12).contains(&u) {
        return None;
    }
    let q = cross3(s, edge1);
    let v = dot3(dir, q) * inv_det;
    if v < -1e-12 || u + v > 1.0 + 1e-12 {
        return None;
    }
    let t = dot3(edge2, q) * inv_det;
    if t > 1e-9 {
        Some(t)
    } else {
        None
    }
}

/// Slab test: does the ray `origin + t*dir` intersect `aabb` for `t in [t_min, t_max]`?
fn ray_aabb_hit(origin: [f64; 3], dir: [f64; 3], aabb: &AabbLite, t_min: f64, t_max: f64) -> bool {
    let mut enter = t_min;
    let mut exit = t_max;
    for k in 0..3 {
        let o = origin[k];
        let d = dir[k];
        if d.abs() < 1e-15 {
            if o < aabb[k] || o > aabb[k + 3] {
                return false;
            }
            continue;
        }
        let inv = 1.0 / d;
        let mut t1 = (aabb[k] - o) * inv;
        let mut t2 = (aabb[k + 3] - o) * inv;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        enter = enter.max(t1);
        exit = exit.min(t2);
        if enter > exit {
            return false;
        }
    }
    exit >= 0.0
}

/// First triangle hit along a ray, as `(ray parameter, instance index)`.
fn first_ray_hit(
    instances: &[InstanceLite],
    cache: &MeshCache,
    origin: [f64; 3],
    dir: [f64; 3],
    t_limit: f64,
) -> Option<(f64, usize)> {
    let mut best: Option<(f64, usize)> = None;
    for (index, inst) in instances.iter().enumerate() {
        let Some(aabb) = cache.aabb(index) else {
            continue;
        };
        if cache.bvh(index).is_none() {
            continue;
        }
        let limit = match best {
            Some((best_t, _)) => best_t.min(t_limit),
            None => t_limit,
        };
        if !ray_aabb_hit(origin, dir, &aabb, 0.0, limit) {
            continue;
        }
        for tri in &inst.triangles {
            if let Some(t) = ray_triangle_t(origin, dir, tri) {
                if t <= limit {
                    match best {
                        Some((best_t, _)) if t >= best_t => {}
                        _ => best = Some((t, index)),
                    }
                }
            }
        }
    }
    best
}

/// First *meshless* instance whose declared AABB intersects the ray before `t_max`; such a body can
/// hide behind its box, so the line-of-sight answer becomes `Unknown`.
fn meshless_ray_obstruction(
    instances: &[InstanceLite],
    cache: &MeshCache,
    origin: [f64; 3],
    dir: [f64; 3],
    t_max: f64,
) -> Option<String> {
    for (index, inst) in instances.iter().enumerate() {
        if cache.bvh(index).is_some() {
            continue;
        }
        let Some(aabb) = cache.aabb(index) else {
            continue;
        };
        if ray_aabb_hit(origin, dir, &aabb, 0.0, t_max) {
            return Some(inst.instance_name.clone());
        }
    }
    None
}

fn aabb_triangles(aabb: &AabbLite) -> Vec<TriLite> {
    let [x0, y0, z0, x1, y1, z1] = *aabb;
    let c = [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    vec![
        [c[0], c[1], c[2]],
        [c[0], c[2], c[3]],
        [c[4], c[6], c[5]],
        [c[4], c[7], c[6]],
        [c[0], c[4], c[5]],
        [c[0], c[5], c[1]],
        [c[3], c[2], c[6]],
        [c[3], c[6], c[7]],
        [c[0], c[3], c[7]],
        [c[0], c[7], c[4]],
        [c[1], c[5], c[6]],
        [c[1], c[6], c[2]],
    ]
}

/// 3x3 interior sample grid fractions such as `[0.125, 0.375, 0.625, 0.875]`.
fn sample_fractions(samples_per_axis: usize) -> Vec<f64> {
    let n = samples_per_axis.max(1);
    (0..n).map(|i| (i as f64 + 0.5) / n as f64).collect()
}

fn edge_sign_local(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// 2D point-in-triangle test with a winding-agnostic sign test; degenerate projected triangles
/// (vertical faces, which project to a line) never cover a point.
fn point_in_tri_2d(p: [f64; 2], tri: &[[f64; 2]; 3]) -> bool {
    let a = tri[0];
    let b = tri[1];
    let c = tri[2];
    let area = edge_sign_local(a, b, c).abs();
    if area < 1e-12 {
        return false;
    }
    let eps = 1e-12;
    let s1 = edge_sign_local(p, a, b);
    let s2 = edge_sign_local(p, b, c);
    let s3 = edge_sign_local(p, c, a);
    let non_negative = s1 >= -eps && s2 >= -eps && s3 >= -eps;
    let non_positive = s1 <= eps && s2 <= eps && s3 <= eps;
    non_negative || non_positive
}

/// Histogram entry for `part_number -> count` aggregates (kept ordered, no HashMap in output).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HitPartCount {
    pub part_number: String,
    pub count: usize,
}

fn histogram_push(hist: &mut Vec<HitPartCount>, key: &str) {
    if let Some(entry) = hist.iter_mut().find(|e| e.part_number == key) {
        entry.count += 1;
    } else {
        hist.push(HitPartCount {
            part_number: key.to_string(),
            count: 1,
        });
    }
}

fn histogram_sorted_desc(mut hist: Vec<HitPartCount>) -> Vec<HitPartCount> {
    hist.sort_by(|a, b| b.count.cmp(&a.count).then(a.part_number.cmp(&b.part_number)));
    hist
}

// ---------------------------------------------------------------------------
// 4. Dimension 2 — anti-float / fastener pairing report
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportVerdict {
    /// Minimum measured gap `<= 0.05 mm`: the instance is supported.
    Contact,
    /// Gap in the open band `(0.05, 0.2]`: indeterminate, never a pass.
    Marginal,
    /// Minimum measured gap `> 0.2 mm`: `FLOATING_PART`.
    Floating,
    /// Geometry missing or an opaque neighbour could be closer: cannot decide honestly.
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupportCandidate {
    pub instance_name: String,
    pub part_number: String,
    pub gap_mm: Option<f64>,
    pub measure: GapMeasure,
    pub is_contact: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceGap {
    pub instance_name: String,
    pub part_number: String,
    pub subsystem: String,
    pub verdict: SupportVerdict,
    pub min_gap_mm: Option<f64>,
    pub measure: GapMeasure,
    pub note: String,
    pub support_candidates: Vec<SupportCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AntiFloatCriterion {
    pub contact_max_gap_mm: f64,
    pub float_min_gap_mm: f64,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AntiFloatReport {
    pub criterion: AntiFloatCriterion,
    pub method: String,
    pub instance_count: usize,
    pub contact_count: usize,
    pub marginal_count: usize,
    pub floating_count: usize,
    pub unknown_count: usize,
    /// 悬空清单 — every instance judged `FLOATING_PART`.
    pub floating_instances: Vec<InstanceGap>,
    pub marginal_instances: Vec<InstanceGap>,
    pub unknown_instances: Vec<InstanceGap>,
    /// Full per-instance table, one row per placed instance.
    pub instances: Vec<InstanceGap>,
    pub passed: bool,
}

/// Number of nearest neighbours that are always measured exactly, even when their AABB lower bound
/// is already beyond the floating threshold (used to report a meaningful nearest gap).
const NEAREST_MEASURED_NEIGHBOURS: usize = 6;

fn instance_geometryless(inst: &InstanceLite) -> bool {
    !inst.has_mesh() && !aabb_is_valid(&inst.aabb)
}

/// Dimension 2: for every instance, the minimum surface gap to any other instance.
///
/// Soundness:
/// * `AABB` gap is a lower bound of the surface gap, so `AABB gap > 0.2 mm` already proves floating.
/// * Contact is only ever claimed from an exact mesh measurement (or a detected overlap).
/// * A neighbour without a mesh leaves the verdict `Unknown`, never `Contact`.
pub fn anti_float_report(instances: &[InstanceLite]) -> AntiFloatReport {
    let cache = MeshCache::build(instances);
    let mut results: Vec<InstanceGap> = Vec::with_capacity(instances.len());

    for (index, inst) in instances.iter().enumerate() {
        let Some(aabb_self) = cache.aabb(index) else {
            results.push(InstanceGap {
                instance_name: inst.instance_name.clone(),
                part_number: inst.part_number.clone(),
                subsystem: inst.subsystem.clone(),
                verdict: SupportVerdict::Unknown,
                min_gap_mm: None,
                measure: GapMeasure::AabbLowerBound,
                note: "no geometry supplied (empty triangle mesh and invalid AABB)".to_string(),
                support_candidates: Vec::new(),
            });
            continue;
        };

        // Nearest neighbours by AABB lower bound.
        let mut neighbours: Vec<(usize, f64)> = Vec::with_capacity(instances.len().saturating_sub(1));
        for (other_index, _other) in instances.iter().enumerate() {
            if other_index == index {
                continue;
            }
            let Some(aabb_other) = cache.aabb(other_index) else {
                continue;
            };
            neighbours.push((other_index, aabb_distance(&aabb_self, &aabb_other)));
        }
        neighbours.sort_by(|a, b| a.1.total_cmp(&b.1));

        // Measure every AABB candidate that could possibly be within the floating band, plus the
        // nearest few overall so the reported minimum gap is meaningful for floating parts too.
        let mut measured: Vec<(usize, MeasuredPair)> = Vec::new();
        for (rank, &(other_index, aabb_gap)) in neighbours.iter().enumerate() {
            if aabb_gap > FLOAT_MIN_GAP_MM + GAP_EPS_MM && rank >= NEAREST_MEASURED_NEIGHBOURS {
                break;
            }
            let Some(aabb_other) = cache.aabb(other_index) else {
                continue;
            };
            let pair = measured_pair_gap(&aabb_self, &aabb_other, cache.bvh(index), cache.bvh(other_index));
            measured.push((other_index, pair));
        }

        let mut exact_best: Option<MeasuredPair> = None;
        let mut unresolved_opaque = false;
        let mut candidates: Vec<SupportCandidate> = Vec::new();
        for &(other_index, pair) in &measured {
            let other = &instances[other_index];
            let is_contact = pair.gap_mm <= CONTACT_MAX_GAP_MM && pair.measure != GapMeasure::AabbLowerBound;
            candidates.push(SupportCandidate {
                instance_name: other.instance_name.clone(),
                part_number: other.part_number.clone(),
                gap_mm: finite_or_none(pair.gap_mm),
                measure: pair.measure,
                is_contact,
            });
            match pair.measure {
                GapMeasure::AabbLowerBound => unresolved_opaque = true,
                GapMeasure::ExactMesh | GapMeasure::MeshOverlap => match exact_best {
                    Some(best) if best.gap_mm <= pair.gap_mm => {}
                    _ => exact_best = Some(pair),
                },
            }
        }
        candidates.sort_by(|a, b| {
            a.gap_mm
                .unwrap_or(f64::INFINITY)
                .total_cmp(&b.gap_mm.unwrap_or(f64::INFINITY))
        });
        candidates.truncate(NEAREST_MEASURED_NEIGHBOURS);

        let (verdict, min_gap, measure, note) = if neighbours.is_empty() {
            (
                SupportVerdict::Unknown,
                None,
                GapMeasure::AabbLowerBound,
                "no neighbour instance in the assembly: support cannot be assessed".to_string(),
            )
        } else if let Some(best) = exact_best {
            if best.gap_mm <= CONTACT_MAX_GAP_MM {
                (
                    SupportVerdict::Contact,
                    Some(best.gap_mm),
                    best.measure,
                    format!(
                        "contact: min surface gap {:.3} mm <= {:.2} mm",
                        best.gap_mm, CONTACT_MAX_GAP_MM
                    ),
                )
            } else if best.gap_mm > FLOAT_MIN_GAP_MM {
                if unresolved_opaque {
                    (
                        SupportVerdict::Unknown,
                        Some(best.gap_mm),
                        best.measure,
                        "nearest meshed neighbour is farther than 0.20 mm but an opaque (meshless) \
                         neighbour could be closer"
                            .to_string(),
                    )
                } else {
                    (
                        SupportVerdict::Floating,
                        Some(best.gap_mm),
                        best.measure,
                        format!(
                            "floating: min surface gap {:.3} mm > {:.2} mm (FLOATING_PART)",
                            best.gap_mm, FLOAT_MIN_GAP_MM
                        ),
                    )
                }
            } else if unresolved_opaque {
                (
                    SupportVerdict::Unknown,
                    Some(best.gap_mm),
                    best.measure,
                    "gap in the indeterminate (0.05, 0.2] band and an opaque neighbour is unresolved".to_string(),
                )
            } else {
                (
                    SupportVerdict::Marginal,
                    Some(best.gap_mm),
                    best.measure,
                    format!(
                        "indeterminate: min surface gap {:.3} mm lies in ({:.2}, {:.2}] mm",
                        best.gap_mm, CONTACT_MAX_GAP_MM, FLOAT_MIN_GAP_MM
                    ),
                )
            }
        } else if !inst.has_mesh() {
            // AABB-only instance: a box gap > 0.2 mm still proves floating; anything tighter is
            // unprovable without a mesh.
            let lower_bound = neighbours.first().map(|&(_, gap)| gap).unwrap_or(f64::INFINITY);
            if lower_bound > FLOAT_MIN_GAP_MM + GAP_EPS_MM {
                (
                    SupportVerdict::Floating,
                    finite_or_none(lower_bound),
                    GapMeasure::AabbLowerBound,
                    format!(
                        "floating (AABB lower bound {:.3} mm > {:.2} mm); exact mesh unavailable",
                        lower_bound, FLOAT_MIN_GAP_MM
                    ),
                )
            } else {
                (
                    SupportVerdict::Unknown,
                    finite_or_none(lower_bound),
                    GapMeasure::AabbLowerBound,
                    "AABB-only instance: box gap does not prove contact and no mesh is available".to_string(),
                )
            }
        } else {
            (
                SupportVerdict::Unknown,
                None,
                GapMeasure::AabbLowerBound,
                "no measurable neighbour".to_string(),
            )
        };

        results.push(InstanceGap {
            instance_name: inst.instance_name.clone(),
            part_number: inst.part_number.clone(),
            subsystem: inst.subsystem.clone(),
            verdict,
            min_gap_mm: min_gap,
            measure,
            note,
            support_candidates: candidates,
        });
    }

    let mut report = AntiFloatReport {
        criterion: AntiFloatCriterion {
            contact_max_gap_mm: CONTACT_MAX_GAP_MM,
            float_min_gap_mm: FLOAT_MIN_GAP_MM,
            source: SOURCE_ANTI_FLOAT.to_string(),
        },
        method: format!(
            "exact triangle-mesh surface distance via aether_assembly::interference::mesh_min_distance_bvh; \
             AABB lower bound when a mesh is missing; neighbours within {:.2} mm AABB gap are always measured",
            FLOAT_MIN_GAP_MM
        ),
        instance_count: results.len(),
        contact_count: 0,
        marginal_count: 0,
        floating_count: 0,
        unknown_count: 0,
        floating_instances: Vec::new(),
        marginal_instances: Vec::new(),
        unknown_instances: Vec::new(),
        instances: Vec::new(),
        passed: false,
    };
    for row in &results {
        match row.verdict {
            SupportVerdict::Contact => report.contact_count += 1,
            SupportVerdict::Marginal => {
                report.marginal_count += 1;
                report.marginal_instances.push(row.clone());
            }
            SupportVerdict::Floating => {
                report.floating_count += 1;
                report.floating_instances.push(row.clone());
            }
            SupportVerdict::Unknown => {
                report.unknown_count += 1;
                report.unknown_instances.push(row.clone());
            }
        }
    }
    report.instances = results;
    report.passed = report.instance_count > 0
        && report.floating_count == 0
        && report.marginal_count == 0
        && report.unknown_count == 0;
    report
}

// ---------------------------------------------------------------------------
// 5. Dimension 3a — circuit topology report (16S polarity / busbar coverage)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabPolarity {
    Pos,
    Neg,
}

impl TabPolarity {
    fn label(self) -> &'static str {
        match self {
            Self::Pos => "+",
            Self::Neg => "-",
        }
    }
}

/// One cell in electrical series order.
///
/// `pos_tab_aabb` / `neg_tab_aabb` are the **world** AABB envelopes of the positive and negative
/// electrode tabs. The caller is responsible for swapping them when a cell is physically flipped so
/// that the signs always denote electrode polarity, not geometric side.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesCellLite {
    pub instance_name: String,
    pub part_number: String,
    pub series_index: usize,
    pub pos_tab_aabb: AabbLite,
    pub neg_tab_aabb: AabbLite,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesChainLite {
    pub chain_id: String,
    pub expected_cell_count: Option<usize>,
    pub cells: Vec<SeriesCellLite>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusbarLite {
    pub instance_name: String,
    pub part_number: String,
    pub aabb: AabbLite,
    /// World triangle soup; required to test projected tab coverage.
    pub triangles: Vec<TriLite>,
    /// Optional caller assertion that this bar belongs to a chain.
    pub chain_id: Option<String>,
}

impl BusbarLite {
    /// Build a busbar seam from world-space triangles (the AABB is derived from the mesh).
    pub fn from_world_mesh(
        instance_name: impl Into<String>,
        part_number: impl Into<String>,
        triangles: Vec<TriLite>,
    ) -> Self {
        let aabb = aabb_of_triangles(&triangles).unwrap_or(EMPTY_AABB_LITE);
        Self {
            instance_name: instance_name.into(),
            part_number: part_number.into(),
            aabb,
            triangles,
            chain_id: None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CircuitInput {
    pub chains: Vec<SeriesChainLite>,
    pub busbars: Vec<BusbarLite>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CircuitCriterion {
    pub weld_face_max_gap_mm: f64,
    pub coverage_contact_min_fraction: f64,
    pub weld_min_coverage_fraction: f64,
    pub terminal_degree_expected: usize,
    pub interior_degree_expected: usize,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CellDegree {
    pub chain_id: String,
    pub instance_name: String,
    pub part_number: String,
    pub series_index: usize,
    pub expected_degree: usize,
    pub degree: usize,
    pub pos_tab_connected: bool,
    pub neg_tab_connected: bool,
    pub pos_tab_weld_gap_mm: Option<f64>,
    pub neg_tab_weld_gap_mm: Option<f64>,
    pub passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkAudit {
    pub busbar_instance: String,
    pub busbar_part_number: String,
    pub from_chain: String,
    pub from_cell: String,
    pub from_polarity: TabPolarity,
    pub to_chain: String,
    pub to_cell: String,
    pub to_polarity: TabPolarity,
    pub from_coverage_fraction: f64,
    pub to_coverage_fraction: f64,
    pub from_weld_gap_mm: Option<f64>,
    pub to_weld_gap_mm: Option<f64>,
    pub valid: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminalTap {
    pub busbar_instance: String,
    pub busbar_part_number: String,
    pub chain_id: String,
    pub cell_instance: String,
    pub series_index: usize,
    pub polarity: TabPolarity,
    pub coverage_fraction: f64,
    pub weld_gap_mm: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortCircuitPair {
    pub chain_id: String,
    pub cell_instance: String,
    pub busbar_instance: String,
    pub busbar_part_number: String,
    pub pos_coverage_fraction: f64,
    pub neg_coverage_fraction: f64,
    pub pos_weld_gap_mm: Option<f64>,
    pub neg_weld_gap_mm: Option<f64>,
    pub contact_proven: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissingConnection {
    pub chain_id: String,
    pub from_series_index: usize,
    pub from_cell: String,
    pub to_series_index: usize,
    pub to_cell: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusbarIssue {
    pub busbar_instance: String,
    pub busbar_part_number: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnconnectedTerminal {
    pub chain_id: String,
    pub cell_instance: String,
    pub series_index: usize,
    pub free_polarity: TabPolarity,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainAudit {
    pub chain_id: String,
    pub expected_cell_count: Option<usize>,
    pub cell_count: usize,
    pub missing_link_count: usize,
    pub degree_error_count: usize,
    pub complete: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CircuitTopologyReport {
    pub criterion: CircuitCriterion,
    pub method: String,
    pub chain_count: usize,
    pub cell_count: usize,
    pub busbar_count: usize,
    pub chains: Vec<ChainAudit>,
    pub cells: Vec<CellDegree>,
    pub valid_links: Vec<LinkAudit>,
    pub cross_chain_links: Vec<LinkAudit>,
    pub terminal_taps: Vec<TerminalTap>,
    pub invalid_links: Vec<LinkAudit>,
    pub invalid_busbars: Vec<BusbarIssue>,
    pub unwelded_busbars: Vec<String>,
    pub short_circuits: Vec<ShortCircuitPair>,
    pub missing_connections: Vec<MissingConnection>,
    pub unconnected_terminals: Vec<UnconnectedTerminal>,
    pub degree_errors: Vec<CellDegree>,
    pub unknown_items: Vec<String>,
    pub notes: Vec<String>,
    pub passed: bool,
}

impl CircuitTopologyReport {
    fn unavailable(reason: &str) -> Self {
        Self {
            criterion: CircuitCriterion {
                weld_face_max_gap_mm: WELD_FACE_MAX_GAP_MM,
                coverage_contact_min_fraction: COVERAGE_CONTACT_MIN_FRACTION,
                weld_min_coverage_fraction: WELD_MIN_COVERAGE_FRACTION,
                terminal_degree_expected: 1,
                interior_degree_expected: 2,
                source: SOURCE_CIRCUIT.to_string(),
            },
            method: "unavailable".to_string(),
            chain_count: 0,
            cell_count: 0,
            busbar_count: 0,
            chains: Vec::new(),
            cells: Vec::new(),
            valid_links: Vec::new(),
            cross_chain_links: Vec::new(),
            terminal_taps: Vec::new(),
            invalid_links: Vec::new(),
            invalid_busbars: Vec::new(),
            unwelded_busbars: Vec::new(),
            short_circuits: Vec::new(),
            missing_connections: Vec::new(),
            unconnected_terminals: Vec::new(),
            degree_errors: Vec::new(),
            unknown_items: vec![reason.to_string()],
            notes: Vec::new(),
            passed: false,
        }
    }
}

struct CellMeta {
    chain_index: usize,
    chain_id: String,
    instance_name: String,
    part_number: String,
    series_index: usize,
    chain_cell_count: usize,
    /// Global tab indices into `TabMeta`.
    pos_tab: usize,
    neg_tab: usize,
}

struct TabMeta {
    cell_index: usize,
    polarity: TabPolarity,
    aabb: AabbLite,
}

struct TabContact {
    tab_index: usize,
    coverage_fraction: f64,
    weld_gap_mm: Option<f64>,
    welded: bool,
}

fn tab_index_of(meta: &CellMeta, polarity: TabPolarity) -> usize {
    match polarity {
        TabPolarity::Pos => meta.pos_tab,
        TabPolarity::Neg => meta.neg_tab,
    }
}

pub fn circuit_topology_report(input: &CircuitInput) -> CircuitTopologyReport {
    let mut unknown_items: Vec<String> = Vec::new();
    let mut cells: Vec<CellMeta> = Vec::new();
    let mut tabs: Vec<TabMeta> = Vec::new();
    let mut chain_cell_indices: Vec<Vec<usize>> = Vec::with_capacity(input.chains.len());

    for (chain_index, chain) in input.chains.iter().enumerate() {
        if chain.cells.is_empty() {
            unknown_items.push(format!("chain '{}' has no cells", chain.chain_id));
            chain_cell_indices.push(Vec::new());
            continue;
        }
        let mut order: Vec<usize> = (0..chain.cells.len()).collect();
        order.sort_by_key(|&k| chain.cells[k].series_index);
        let mut chain_indices: Vec<usize> = Vec::with_capacity(order.len());
        let cell_count = order.len();
        for (expected_series, &k) in order.iter().enumerate() {
            let cell = &chain.cells[k];
            if cell.series_index != expected_series {
                unknown_items.push(format!(
                    "chain '{}': series_index {} is not contiguous (expected {})",
                    chain.chain_id, cell.series_index, expected_series
                ));
            }
            let pos_ok = aabb_is_valid(&cell.pos_tab_aabb);
            let neg_ok = aabb_is_valid(&cell.neg_tab_aabb);
            if !pos_ok || !neg_ok {
                unknown_items.push(format!(
                    "cell '{}' of chain '{}': missing/invalid tab AABB",
                    cell.instance_name, chain.chain_id
                ));
            }
            let cell_index = cells.len();
            let pos_tab = tabs.len();
            tabs.push(TabMeta {
                cell_index,
                polarity: TabPolarity::Pos,
                aabb: cell.pos_tab_aabb,
            });
            let neg_tab = tabs.len();
            tabs.push(TabMeta {
                cell_index,
                polarity: TabPolarity::Neg,
                aabb: cell.neg_tab_aabb,
            });
            cells.push(CellMeta {
                chain_index,
                chain_id: chain.chain_id.clone(),
                instance_name: cell.instance_name.clone(),
                part_number: cell.part_number.clone(),
                series_index: expected_series,
                chain_cell_count: cell_count,
                pos_tab,
                neg_tab,
            });
            chain_indices.push(cell_index);
        }
        chain_cell_indices.push(chain_indices);
    }

    // Projected busbar triangles (X-Y footprint) and 3D weld-gap measurements.
    let mut bar_contacts: Vec<Vec<TabContact>> = Vec::with_capacity(input.busbars.len());
    for bar in &input.busbars {
        if bar.triangles.is_empty() {
            unknown_items.push(format!(
                "busbar '{}' has no triangle mesh: projected coverage unknown",
                bar.instance_name
            ));
            bar_contacts.push(Vec::new());
            continue;
        }
        let projected: Vec<[[f64; 2]; 3]> = bar
            .triangles
            .iter()
            .map(|tri| [[tri[0][0], tri[0][1]], [tri[1][0], tri[1][1]], [tri[2][0], tri[2][1]]])
            .collect();
        let fractions = sample_fractions(COVERAGE_SAMPLES_PER_AXIS);
        let mut contacts: Vec<TabContact> = Vec::new();
        for (tab_index, tab) in tabs.iter().enumerate() {
            if !aabb_is_valid(&tab.aabb) {
                continue;
            }
            let x_range = [tab.aabb[0], tab.aabb[3]];
            let y_range = [tab.aabb[1], tab.aabb[4]];
            if x_range[1] - x_range[0] <= GAP_EPS_MM || y_range[1] - y_range[0] <= GAP_EPS_MM {
                unknown_items.push(format!(
                    "tab {} of cell '{}' is degenerate (zero projected footprint)",
                    tab_index, cells[tab.cell_index].instance_name
                ));
                continue;
            }
            let mut covered = 0usize;
            let mut total = 0usize;
            for fy in &fractions {
                for fx in &fractions {
                    let p = [
                        x_range[0] + (x_range[1] - x_range[0]) * fx,
                        y_range[0] + (y_range[1] - y_range[0]) * fy,
                    ];
                    total += 1;
                    if projected.iter().any(|tri| point_in_tri_2d(p, tri)) {
                        covered += 1;
                    }
                }
            }
            let coverage_fraction = if total == 0 { 0.0 } else { covered as f64 / total as f64 };
            if coverage_fraction < COVERAGE_CONTACT_MIN_FRACTION {
                continue;
            }
            let weld_gap_mm = {
                let tab_box = aabb_triangles(&tab.aabb);
                Some(mesh_min_distance(&tab_box, &bar.triangles))
            };
            let welded = coverage_fraction >= WELD_MIN_COVERAGE_FRACTION
                && weld_gap_mm.map(|gap| gap <= WELD_FACE_MAX_GAP_MM).unwrap_or(false);
            contacts.push(TabContact {
                tab_index,
                coverage_fraction,
                weld_gap_mm,
                welded,
            });
        }
        bar_contacts.push(contacts);
    }

    // Tabs welded by more than one bar are electrically ambiguous: fail closed.
    let mut tab_weld_counts: Vec<usize> = vec![0; tabs.len()];
    for contacts in &bar_contacts {
        for contact in contacts.iter().filter(|c| c.welded) {
            tab_weld_counts[contact.tab_index] += 1;
        }
    }
    let mut duplicate_tabs: Vec<bool> = vec![false; tabs.len()];
    for (tab_index, count) in tab_weld_counts.iter().enumerate() {
        if *count > 1 {
            duplicate_tabs[tab_index] = true;
            let cell = &cells[tabs[tab_index].cell_index];
            unknown_items.push(format!(
                "tab {} ({}) of cell '{}' is welded by {} busbars",
                tab_index,
                tabs[tab_index].polarity.label(),
                cell.instance_name,
                count
            ));
        }
    }

    // Same-cell + / - short circuit detection: one bar must never overlap both tabs of one cell.
    let mut short_circuits: Vec<ShortCircuitPair> = Vec::new();
    for (bar_index, bar) in input.busbars.iter().enumerate() {
        for cell in &cells {
            let pos = bar_contacts[bar_index]
                .iter()
                .find(|c| c.tab_index == tab_index_of(cell, TabPolarity::Pos));
            let neg = bar_contacts[bar_index]
                .iter()
                .find(|c| c.tab_index == tab_index_of(cell, TabPolarity::Neg));
            if let (Some(pos), Some(neg)) = (pos, neg) {
                if pos.coverage_fraction >= COVERAGE_CONTACT_MIN_FRACTION
                    && neg.coverage_fraction >= COVERAGE_CONTACT_MIN_FRACTION
                {
                    let contact_proven = pos.weld_gap_mm.unwrap_or(f64::INFINITY) <= WELD_FACE_MAX_GAP_MM
                        && neg.weld_gap_mm.unwrap_or(f64::INFINITY) <= WELD_FACE_MAX_GAP_MM;
                    short_circuits.push(ShortCircuitPair {
                        chain_id: cell.chain_id.clone(),
                        cell_instance: cell.instance_name.clone(),
                        busbar_instance: bar.instance_name.clone(),
                        busbar_part_number: bar.part_number.clone(),
                        pos_coverage_fraction: pos.coverage_fraction,
                        neg_coverage_fraction: neg.coverage_fraction,
                        pos_weld_gap_mm: pos.weld_gap_mm.and_then(finite_or_none),
                        neg_weld_gap_mm: neg.weld_gap_mm.and_then(finite_or_none),
                        contact_proven,
                    });
                }
            }
        }
    }

    // Classify welded busbars into series links / cross-chain links / terminal taps.
    let mut internal_tab_used: Vec<bool> = vec![false; tabs.len()];
    let mut external_tab_used: Vec<bool> = vec![false; tabs.len()];
    let mut valid_links: Vec<LinkAudit> = Vec::new();
    let mut cross_chain_links: Vec<LinkAudit> = Vec::new();
    let mut invalid_links: Vec<LinkAudit> = Vec::new();
    let mut invalid_busbars: Vec<BusbarIssue> = Vec::new();
    let mut terminal_taps: Vec<TerminalTap> = Vec::new();
    let mut unwelded_busbars: Vec<String> = Vec::new();
    let mut internal_link_pairs: Vec<(usize, usize)> = Vec::new();
    let mut cross_link_pairs: Vec<(usize, usize)> = Vec::new();

    for (bar_index, bar) in input.busbars.iter().enumerate() {
        let welded: Vec<&TabContact> = bar_contacts[bar_index]
            .iter()
            .filter(|contact| contact.welded)
            .collect();
        if welded.is_empty() {
            unwelded_busbars.push(bar.instance_name.clone());
            continue;
        }
        if welded.iter().any(|contact| duplicate_tabs[contact.tab_index]) {
            invalid_busbars.push(BusbarIssue {
                busbar_instance: bar.instance_name.clone(),
                busbar_part_number: bar.part_number.clone(),
                reason: "welded to a tab that another busbar also claims".to_string(),
            });
            continue;
        }
        if welded.len() > 2 {
            invalid_busbars.push(BusbarIssue {
                busbar_instance: bar.instance_name.clone(),
                busbar_part_number: bar.part_number.clone(),
                reason: format!(
                    "welded to {} tabs; a series busbar may only join two terminals",
                    welded.len()
                ),
            });
            continue;
        }
        if welded.len() == 1 {
            let contact = welded[0];
            let cell = &cells[tabs[contact.tab_index].cell_index];
            let polarity = tabs[contact.tab_index].polarity;
            let is_chain_endpoint = cell.series_index == 0 || cell.series_index + 1 == cell.chain_cell_count;
            if is_chain_endpoint {
                external_tab_used[contact.tab_index] = true;
                terminal_taps.push(TerminalTap {
                    busbar_instance: bar.instance_name.clone(),
                    busbar_part_number: bar.part_number.clone(),
                    chain_id: cell.chain_id.clone(),
                    cell_instance: cell.instance_name.clone(),
                    series_index: cell.series_index,
                    polarity,
                    coverage_fraction: contact.coverage_fraction,
                    weld_gap_mm: contact.weld_gap_mm.and_then(finite_or_none),
                });
            } else {
                let reason = format!(
                    "single-tab tap on interior cell '{}' (series_index {}): dangling connection",
                    cell.instance_name, cell.series_index
                );
                invalid_links.push(LinkAudit {
                    busbar_instance: bar.instance_name.clone(),
                    busbar_part_number: bar.part_number.clone(),
                    from_chain: cell.chain_id.clone(),
                    from_cell: cell.instance_name.clone(),
                    from_polarity: polarity,
                    to_chain: cell.chain_id.clone(),
                    to_cell: cell.instance_name.clone(),
                    to_polarity: polarity,
                    from_coverage_fraction: contact.coverage_fraction,
                    to_coverage_fraction: 0.0,
                    from_weld_gap_mm: contact.weld_gap_mm.and_then(finite_or_none),
                    to_weld_gap_mm: None,
                    valid: false,
                    reason,
                });
            }
            continue;
        }

        let contact_a = welded[0];
        let contact_b = welded[1];
        let tab_a = &tabs[contact_a.tab_index];
        let tab_b = &tabs[contact_b.tab_index];
        let cell_a = &cells[tab_a.cell_index];
        let cell_b = &cells[tab_b.cell_index];
        let mut link = LinkAudit {
            busbar_instance: bar.instance_name.clone(),
            busbar_part_number: bar.part_number.clone(),
            from_chain: cell_a.chain_id.clone(),
            from_cell: cell_a.instance_name.clone(),
            from_polarity: tab_a.polarity,
            to_chain: cell_b.chain_id.clone(),
            to_cell: cell_b.instance_name.clone(),
            to_polarity: tab_b.polarity,
            from_coverage_fraction: contact_a.coverage_fraction,
            to_coverage_fraction: contact_b.coverage_fraction,
            from_weld_gap_mm: contact_a.weld_gap_mm.and_then(finite_or_none),
            to_weld_gap_mm: contact_b.weld_gap_mm.and_then(finite_or_none),
            valid: false,
            reason: String::new(),
        };

        let same_chain = cell_a.chain_index == cell_b.chain_index;
        let opposite_polarity = tab_a.polarity != tab_b.polarity;
        let adjacent_series = cell_a.series_index.abs_diff(cell_b.series_index) == 1;
        let endpoint_a = cell_a.series_index == 0 || cell_a.series_index + 1 == cell_a.chain_cell_count;
        let endpoint_b = cell_b.series_index == 0 || cell_b.series_index + 1 == cell_b.chain_cell_count;

        if same_chain && opposite_polarity && adjacent_series {
            link.valid = true;
            link.reason = "series link: adjacent cells, opposite polarity, welded".to_string();
            internal_tab_used[contact_a.tab_index] = true;
            internal_tab_used[contact_b.tab_index] = true;
            internal_link_pairs.push((tab_a.cell_index, tab_b.cell_index));
            valid_links.push(link);
        } else if !same_chain && opposite_polarity && endpoint_a && endpoint_b {
            link.valid = true;
            link.reason = "cross-chain link between two chain terminals (series)".to_string();
            external_tab_used[contact_a.tab_index] = true;
            external_tab_used[contact_b.tab_index] = true;
            cross_link_pairs.push((tab_a.cell_index, tab_b.cell_index));
            cross_chain_links.push(link);
        } else {
            let reason = if tab_a.polarity == tab_b.polarity {
                "same-polarity busbar: would parallel two cells instead of connecting them in series".to_string()
            } else if same_chain {
                format!(
                    "cells are not adjacent in the series chain (series_index {} vs {})",
                    cell_a.series_index, cell_b.series_index
                )
            } else {
                "cross-chain busbar does not terminate on two chain endpoints".to_string()
            };
            link.reason = reason;
            invalid_links.push(link);
        }
    }

    // Per-cell degree (connections inside its own chain) and tube connectivity expectations.
    let mut cell_degrees: Vec<CellDegree> = Vec::with_capacity(cells.len());
    for cell in &cells {
        let pos_connected = internal_tab_used[cell.pos_tab];
        let neg_connected = internal_tab_used[cell.neg_tab];
        let degree = usize::from(pos_connected) + usize::from(neg_connected);
        let endpoint = cell.series_index == 0 || cell.series_index + 1 == cell.chain_cell_count;
        let expected_degree = if endpoint { 1 } else { 2 };
        let pos_gap = bar_contacts
            .iter()
            .flat_map(|contacts| contacts.iter())
            .filter(|contact| contact.tab_index == cell.pos_tab && contact.welded)
            .filter_map(|contact| contact.weld_gap_mm)
            .fold(None::<f64>, |acc, gap| Some(acc.map_or(gap, |best: f64| best.min(gap))));
        let neg_gap = bar_contacts
            .iter()
            .flat_map(|contacts| contacts.iter())
            .filter(|contact| contact.tab_index == cell.neg_tab && contact.welded)
            .filter_map(|contact| contact.weld_gap_mm)
            .fold(None::<f64>, |acc, gap| Some(acc.map_or(gap, |best: f64| best.min(gap))));
        cell_degrees.push(CellDegree {
            chain_id: cell.chain_id.clone(),
            instance_name: cell.instance_name.clone(),
            part_number: cell.part_number.clone(),
            series_index: cell.series_index,
            expected_degree,
            degree,
            pos_tab_connected: pos_connected,
            neg_tab_connected: neg_connected,
            pos_tab_weld_gap_mm: pos_gap.and_then(finite_or_none),
            neg_tab_weld_gap_mm: neg_gap.and_then(finite_or_none),
            passed: degree == expected_degree,
        });
    }

    // Missing consecutive links inside each chain.
    let mut missing_connections: Vec<MissingConnection> = Vec::new();
    for chain_indices in &chain_cell_indices {
        for window in chain_indices.windows(2) {
            let (a, b) = (window[0], window[1]);
            let linked = internal_link_pairs
                .iter()
                .any(|&(x, y)| (x == a && y == b) || (x == b && y == a));
            if !linked {
                missing_connections.push(MissingConnection {
                    chain_id: cells[a].chain_id.clone(),
                    from_series_index: cells[a].series_index,
                    from_cell: cells[a].instance_name.clone(),
                    to_series_index: cells[b].series_index,
                    to_cell: cells[b].instance_name.clone(),
                });
            }
        }
    }

    // Free terminals of chain endpoints must be brought out (cross link or terminal tap), otherwise
    // the module string is electrically dead-ended (PLAN_R2 P0-1 inter-module bridging).
    let mut unconnected_terminals: Vec<UnconnectedTerminal> = Vec::new();
    for cell in &cells {
        let endpoint = cell.series_index == 0 || cell.series_index + 1 == cell.chain_cell_count;
        if !endpoint {
            continue;
        }
        let pos_internal = internal_tab_used[cell.pos_tab];
        let neg_internal = internal_tab_used[cell.neg_tab];
        if usize::from(pos_internal) + usize::from(neg_internal) != 1 {
            continue; // degree error already reported
        }
        let free_polarity = if pos_internal {
            TabPolarity::Neg
        } else {
            TabPolarity::Pos
        };
        let free_tab = tab_index_of(cell, free_polarity);
        if !external_tab_used[free_tab] {
            unconnected_terminals.push(UnconnectedTerminal {
                chain_id: cell.chain_id.clone(),
                cell_instance: cell.instance_name.clone(),
                series_index: cell.series_index,
                free_polarity,
                note: format!(
                    "chain terminal {} tab is neither cross-linked to the next module nor tapped by a terminal busbar",
                    free_polarity.label()
                ),
            });
        }
    }

    let degree_errors: Vec<CellDegree> = cell_degrees.iter().filter(|degree| !degree.passed).cloned().collect();

    let mut chains: Vec<ChainAudit> = Vec::new();
    for (chain_index, chain) in input.chains.iter().enumerate() {
        let cell_count = chain_cell_indices.get(chain_index).map_or(0, std::vec::Vec::len);
        if let Some(expected) = chain.expected_cell_count {
            if expected != cell_count {
                unknown_items.push(format!(
                    "chain '{}' has {} cells; caller declared {}",
                    chain.chain_id, cell_count, expected
                ));
            }
        }
        let missing = missing_connections
            .iter()
            .filter(|missing| missing.chain_id == chain.chain_id)
            .count();
        let degree_errors_here = degree_errors
            .iter()
            .filter(|degree| degree.chain_id == chain.chain_id)
            .count();
        chains.push(ChainAudit {
            chain_id: chain.chain_id.clone(),
            expected_cell_count: chain.expected_cell_count,
            cell_count,
            missing_link_count: missing,
            degree_error_count: degree_errors_here,
            complete: missing == 0 && degree_errors_here == 0,
        });
    }

    let mut report = CircuitTopologyReport {
        criterion: CircuitCriterion {
            weld_face_max_gap_mm: WELD_FACE_MAX_GAP_MM,
            coverage_contact_min_fraction: COVERAGE_CONTACT_MIN_FRACTION,
            weld_min_coverage_fraction: WELD_MIN_COVERAGE_FRACTION,
            terminal_degree_expected: 1,
            interior_degree_expected: 2,
            source: SOURCE_CIRCUIT.to_string(),
        },
        method: format!(
            "projected X-Y footprint coverage of each tab by {}x{} interior samples against the busbar triangle mesh; \
             weld overlap by exact tab-box/busbar mesh distance; 3D contact by aether_assembly mesh primitives",
            COVERAGE_SAMPLES_PER_AXIS, COVERAGE_SAMPLES_PER_AXIS
        ),
        chain_count: input.chains.len(),
        cell_count: cells.len(),
        busbar_count: input.busbars.len(),
        chains,
        cells: cell_degrees,
        valid_links,
        cross_chain_links,
        terminal_taps,
        invalid_links,
        invalid_busbars,
        unwelded_busbars,
        short_circuits,
        missing_connections,
        unconnected_terminals,
        degree_errors,
        unknown_items,
        notes: vec![
            "cross-module link necessity is inferred from the busbar geometry: every chain terminal \
             outside the pack ends must be cross-linked or tapped, otherwise it is reported"
                .to_string(),
            "series order is taken from each chain's `series_index`; the caller is responsible for \
             mapping physical cells to the electrical order"
                .to_string(),
        ],
        passed: false,
    };
    report.passed = report.chain_count > 0
        && report.cell_count > 0
        && report.busbar_count > 0
        && report.unknown_items.is_empty()
        && report.short_circuits.is_empty()
        && report.missing_connections.is_empty()
        && report.unconnected_terminals.is_empty()
        && report.invalid_links.is_empty()
        && report.invalid_busbars.is_empty()
        && report.degree_errors.is_empty();
    report
}

// ---------------------------------------------------------------------------
// 6. Dimension 4 — flow / seal report
// ---------------------------------------------------------------------------

/// One bottom intake opening whose projected area must see the cold-plate fin channels.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntakeLite {
    pub opening_id: String,
    pub x_range_mm: [f64; 2],
    pub y_range_mm: [f64; 2],
    /// Z of the ray start plane, just outside the intake (mm).
    pub ray_origin_z_mm: f64,
    /// Unobstructed +Z travel required before a hit counts as "seeing down the channel" (mm).
    pub min_sight_depth_mm: f64,
    /// Part number of the fin array that must be seen (`THM-FIN-01`).
    pub fin_part_number: String,
    /// Instance the solid fin base plate must contact (e.g. `Thm_ColdPlate_Tray`); `None` = unknown.
    pub base_plate_mate_instance: Option<String>,
    /// Interior samples per axis (0 -> 5).
    pub sample_grid: usize,
}

impl IntakeLite {
    /// Convenience constructor with the FSEC defaults filled in.
    pub fn new(
        opening_id: impl Into<String>,
        x_range_mm: [f64; 2],
        y_range_mm: [f64; 2],
        ray_origin_z_mm: f64,
    ) -> Self {
        Self {
            opening_id: opening_id.into(),
            x_range_mm,
            y_range_mm,
            ray_origin_z_mm,
            min_sight_depth_mm: INTAKE_DEFAULT_MIN_SIGHT_DEPTH_MM,
            fin_part_number: "THM-FIN-01".to_string(),
            base_plate_mate_instance: None,
            sample_grid: 5,
        }
    }
}

/// One through-wall penetration that must be sealed (e.g. the four phi25 process bores).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WallOpeningLite {
    pub opening_id: String,
    pub host_instance: String,
    pub center_mm: [f64; 3],
    /// Unit vector through the wall; `[0, 1, 0]` for a side wall, `[1, 0, 0]` for an end plate.
    pub axis: [f64; 3],
    pub diameter_mm: f64,
    /// Through-wall depth (plate thickness) in mm.
    pub depth_mm: f64,
}

/// One HV panel connector whose O-ring groove must sit inside the endplate thickness.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OringSeatLite {
    pub connector_instance: String,
    pub part_number: String,
    pub host_instance: String,
    /// Connector axis (unit vector, usually `[1, 0, 0]`).
    pub axis: [f64; 3],
    /// World coordinate interval along `axis` occupied by the O-ring groove.
    pub groove_axial_range_mm: [f64; 2],
    /// World coordinate interval along `axis` occupied by the endplate thickness.
    pub wall_axial_range_mm: [f64; 2],
}

/// EPDM seal band closure check.
///
/// The caller supplies the ordered contact point loops on the seal surface that must be compressed
/// against the lid (groove floor) and against the box rim. Both loops are treated as closed rings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealBandLite {
    pub instance_name: String,
    pub lid_instance: String,
    pub box_instance: String,
    /// Ordered loop of points on the seal's lid-facing interface.
    pub lid_interface_points_mm: Vec<[f64; 3]>,
    /// Ordered loop of points on the seal's box-facing interface.
    pub box_interface_points_mm: Vec<[f64; 3]>,
    /// No consecutive loop samples may be farther apart than this (0 -> skip spacing check).
    pub max_sample_spacing_mm: f64,
    /// Mating gap ceiling; 0 -> [`SEAL_CONTACT_MAX_GAP_MM`].
    pub contact_tol_mm: f64,
    /// How far a supplied interface point may be from the seal solid and still be considered on it.
    pub band_surface_tol_mm: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FlowSealInput {
    pub intakes: Vec<IntakeLite>,
    pub wall_openings: Vec<WallOpeningLite>,
    /// Set true only when `wall_openings` is the exhaustive penetration inventory.
    pub wall_openings_inventory_complete: bool,
    pub oring_seats: Vec<OringSeatLite>,
    pub seal_band: Option<SealBandLite>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntakeSightStatus {
    Direct,
    Blocked,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntakeAudit {
    pub opening_id: String,
    pub x_range_mm: [f64; 2],
    pub y_range_mm: [f64; 2],
    pub sample_count: usize,
    pub channel_sight_count: usize,
    pub shallow_fin_hit_count: usize,
    pub blocked_count: usize,
    pub no_hit_count: usize,
    pub unknown_count: usize,
    pub channel_sight_fraction: f64,
    pub first_hit_parts: Vec<HitPartCount>,
    pub status: IntakeSightStatus,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpeningSealStatus {
    Sealed,
    Open,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WallOpeningAudit {
    pub opening_id: String,
    pub host_instance: String,
    pub center_mm: [f64; 3],
    pub axis: [f64; 3],
    pub diameter_mm: f64,
    pub depth_mm: f64,
    pub ray_count: usize,
    pub sealed_ray_count: usize,
    pub escaping_ray_count: usize,
    pub blocking_parts: Vec<HitPartCount>,
    pub status: OpeningSealStatus,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OringSeatStatus {
    Seated,
    Exposed,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OringSeatAudit {
    pub connector_instance: String,
    pub part_number: String,
    pub host_instance: String,
    pub axis: [f64; 3],
    pub groove_axial_range_mm: [f64; 2],
    pub wall_axial_range_mm: [f64; 2],
    pub protrusion_outside_mm: Option<f64>,
    pub status: OringSeatStatus,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SealBandStatus {
    Closed,
    Open,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealBandAudit {
    pub instance_name: String,
    pub lid_instance: String,
    pub box_instance: String,
    pub lid_points: usize,
    pub lid_contact_points: usize,
    pub box_points: usize,
    pub box_contact_points: usize,
    pub max_lid_gap_mm: Option<f64>,
    pub max_box_gap_mm: Option<f64>,
    pub max_band_surface_gap_mm: Option<f64>,
    pub max_point_spacing_mm: Option<f64>,
    pub failing_points: Vec<String>,
    pub status: SealBandStatus,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MateContact {
    pub a_instance: String,
    pub b_instance: String,
    pub gap_mm: Option<f64>,
    pub measure: GapMeasure,
    pub at_contact: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowSealCriterion {
    pub intake_min_channel_fraction: f64,
    pub intake_default_min_sight_depth_mm: f64,
    pub oring_contain_tol_mm: f64,
    pub seal_contact_max_gap_mm: f64,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowSealReport {
    pub criterion: FlowSealCriterion,
    pub method: String,
    pub intakes: Vec<IntakeAudit>,
    pub intakes_passed: bool,
    pub wall_openings: Vec<WallOpeningAudit>,
    pub open_wall_holes: Vec<String>,
    pub wall_openings_inventory_complete: bool,
    pub wall_openings_passed: bool,
    pub oring_seats: Vec<OringSeatAudit>,
    pub oring_passed: bool,
    pub seal_band: Option<SealBandAudit>,
    pub seal_band_passed: bool,
    pub fin_base_contacts: Vec<MateContact>,
    pub fin_base_contacts_passed: bool,
    pub unknown_items: Vec<String>,
    pub passed: bool,
}

impl FlowSealReport {
    fn unavailable(reason: &str) -> Self {
        Self {
            criterion: FlowSealCriterion {
                intake_min_channel_fraction: INTAKE_MIN_CHANNEL_FRACTION,
                intake_default_min_sight_depth_mm: INTAKE_DEFAULT_MIN_SIGHT_DEPTH_MM,
                oring_contain_tol_mm: ORING_CONTAIN_TOL_MM,
                seal_contact_max_gap_mm: SEAL_CONTACT_MAX_GAP_MM,
                source: SOURCE_FLOW_SEAL.to_string(),
            },
            method: "unavailable".to_string(),
            intakes: Vec::new(),
            intakes_passed: false,
            wall_openings: Vec::new(),
            open_wall_holes: Vec::new(),
            wall_openings_inventory_complete: false,
            wall_openings_passed: false,
            oring_seats: Vec::new(),
            oring_passed: false,
            seal_band: None,
            seal_band_passed: false,
            fin_base_contacts: Vec::new(),
            fin_base_contacts_passed: false,
            unknown_items: vec![reason.to_string()],
            passed: false,
        }
    }
}

fn instance_index_by_name(instances: &[InstanceLite], name: &str) -> Option<usize> {
    instances.iter().position(|inst| inst.instance_name == name)
}

fn measure_instance_pair(
    _instances: &[InstanceLite],
    cache: &MeshCache,
    a_index: usize,
    b_index: usize,
) -> MeasuredPair {
    let aabb_a = cache.aabb(a_index);
    let aabb_b = cache.aabb(b_index);
    match (aabb_a, aabb_b) {
        (Some(aabb_a), Some(aabb_b)) => measured_pair_gap(&aabb_a, &aabb_b, cache.bvh(a_index), cache.bvh(b_index)),
        _ => MeasuredPair {
            gap_mm: f64::NAN,
            measure: GapMeasure::AabbLowerBound,
        },
    }
}

fn audit_intake(intake: &IntakeLite, instances: &[InstanceLite], cache: &MeshCache) -> IntakeAudit {
    let grid = if intake.sample_grid == 0 { 5 } else { intake.sample_grid };
    let fractions = sample_fractions(grid);
    let mut channel_sight_count = 0usize;
    let mut shallow_fin_hit_count = 0usize;
    let mut blocked_count = 0usize;
    let mut no_hit_count = 0usize;
    let mut unknown_count = 0usize;
    let mut first_hit_parts: Vec<HitPartCount> = Vec::new();
    let mut unknown_sources: Vec<String> = Vec::new();
    let mut sample_count = 0usize;

    for fy in &fractions {
        for fx in &fractions {
            let x = intake.x_range_mm[0] + (intake.x_range_mm[1] - intake.x_range_mm[0]) * fx;
            let y = intake.y_range_mm[0] + (intake.y_range_mm[1] - intake.y_range_mm[0]) * fy;
            let origin = [x, y, intake.ray_origin_z_mm];
            let dir = [0.0, 0.0, 1.0];
            sample_count += 1;
            let hit = first_ray_hit(instances, cache, origin, dir, 5000.0);
            let t_limit = hit.map_or(5000.0, |(t, _)| t);
            if let Some(part) = meshless_ray_obstruction(instances, cache, origin, dir, t_limit) {
                unknown_count += 1;
                if !unknown_sources.contains(&part) {
                    unknown_sources.push(part);
                }
                continue;
            }
            match hit {
                Some((t, index)) => {
                    let part = instances[index].part_number.clone();
                    histogram_push(&mut first_hit_parts, &part);
                    if part == intake.fin_part_number {
                        if t >= intake.min_sight_depth_mm {
                            channel_sight_count += 1;
                        } else {
                            shallow_fin_hit_count += 1;
                        }
                    } else {
                        blocked_count += 1;
                    }
                }
                None => no_hit_count += 1,
            }
        }
    }

    let channel_sight_fraction = if sample_count == 0 {
        0.0
    } else {
        channel_sight_count as f64 / sample_count as f64
    };
    let (status, note) = if sample_count == 0 {
        (
            IntakeSightStatus::Unknown,
            "intake opening has no sample points".to_string(),
        )
    } else if unknown_count > 0 {
        (
            IntakeSightStatus::Unknown,
            format!(
                "{} of {} sight lines pass a meshless instance ({}); line of sight cannot be proven",
                unknown_count,
                sample_count,
                unknown_sources.join(", ")
            ),
        )
    } else if channel_sight_fraction >= INTAKE_MIN_CHANNEL_FRACTION && blocked_count == 0 {
        (
            IntakeSightStatus::Direct,
            format!(
                "{:.0}% of the opening projection sees {:.1}+ mm down a {} channel",
                channel_sight_fraction * 100.0,
                intake.min_sight_depth_mm,
                intake.fin_part_number
            ),
        )
    } else {
        let histogram = histogram_sorted_desc(first_hit_parts.clone());
        let top = histogram
            .first()
            .map(|hit| format!("{}: {}", hit.part_number, hit.count))
            .unwrap_or_else(|| "nothing hit".to_string());
        (
            IntakeSightStatus::Blocked,
            format!(
                "only {:.0}% of sight lines reach {:.1} mm through a {} channel; first-hit histogram [{}]; \
                 a solid base plate or foreign part faces the intake",
                channel_sight_fraction * 100.0,
                intake.min_sight_depth_mm,
                intake.fin_part_number,
                top
            ),
        )
    };

    IntakeAudit {
        opening_id: intake.opening_id.clone(),
        x_range_mm: intake.x_range_mm,
        y_range_mm: intake.y_range_mm,
        sample_count,
        channel_sight_count,
        shallow_fin_hit_count,
        blocked_count,
        no_hit_count,
        unknown_count,
        channel_sight_fraction,
        first_hit_parts: histogram_sorted_desc(first_hit_parts),
        status,
        note,
    }
}

fn perpendicular_basis(axis: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let helper = if axis[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = normalize3(cross3(axis, helper)).unwrap_or([1.0, 0.0, 0.0]);
    let v = cross3(axis, u);
    (u, v)
}

fn audit_wall_opening(opening: &WallOpeningLite, instances: &[InstanceLite], cache: &MeshCache) -> WallOpeningAudit {
    let axis = normalize3(opening.axis);
    let mut audit = WallOpeningAudit {
        opening_id: opening.opening_id.clone(),
        host_instance: opening.host_instance.clone(),
        center_mm: opening.center_mm,
        axis: opening.axis,
        diameter_mm: opening.diameter_mm,
        depth_mm: opening.depth_mm,
        ray_count: 0,
        sealed_ray_count: 0,
        escaping_ray_count: 0,
        blocking_parts: Vec::new(),
        status: OpeningSealStatus::Unknown,
        note: String::new(),
    };
    let Some(axis) = axis else {
        audit.note = "opening axis is degenerate".to_string();
        return audit;
    };
    if !(opening.diameter_mm.is_finite()
        && opening.diameter_mm > 0.0
        && opening.depth_mm.is_finite()
        && opening.depth_mm > 0.0)
    {
        audit.note = "opening diameter/depth must be finite and > 0".to_string();
        return audit;
    }
    let entry_clearance = 5.0;
    let radius = 0.5 * opening.diameter_mm;
    let start = point_at(opening.center_mm, axis, -(0.5 * opening.depth_mm + entry_clearance));
    let exit_limit = 0.5 * opening.depth_mm + entry_clearance + opening.depth_mm + 2.0;
    let (u, v) = perpendicular_basis(axis);
    let offsets = [
        [0.0, 0.0],
        [0.7 * radius, 0.0],
        [-0.7 * radius, 0.0],
        [0.0, 0.7 * radius],
        [0.0, -0.7 * radius],
    ];
    let mut unknown_sources: Vec<String> = Vec::new();
    for offset in &offsets {
        let origin = [
            start[0] + u[0] * offset[0] + v[0] * offset[1],
            start[1] + u[1] * offset[0] + v[1] * offset[1],
            start[2] + u[2] * offset[0] + v[2] * offset[1],
        ];
        audit.ray_count += 1;
        let hit = first_ray_hit(instances, cache, origin, axis, exit_limit);
        if let Some(part) = meshless_ray_obstruction(instances, cache, origin, axis, exit_limit) {
            if !unknown_sources.contains(&part) {
                unknown_sources.push(part);
            }
            continue;
        }
        match hit {
            Some((t, index)) if t <= exit_limit => {
                audit.sealed_ray_count += 1;
                histogram_push(&mut audit.blocking_parts, &instances[index].part_number);
            }
            _ => audit.escaping_ray_count += 1,
        }
    }
    audit.blocking_parts = histogram_sorted_desc(audit.blocking_parts.clone());
    if !unknown_sources.is_empty() {
        audit.status = OpeningSealStatus::Unknown;
        audit.note = format!(
            "{} sight lines pass a meshless instance ({}): sealing cannot be proven",
            unknown_sources.len(),
            unknown_sources.join(", ")
        );
    } else if audit.escaping_ray_count == 0 && audit.sealed_ray_count == audit.ray_count {
        audit.status = OpeningSealStatus::Sealed;
        audit.note = "every ray is stopped inside/over the bore: opening is plugged or closed".to_string();
    } else {
        audit.status = OpeningSealStatus::Open;
        audit.note = format!(
            "{} of {} rays pass straight through the hole: open penetration in '{}'",
            audit.escaping_ray_count, audit.ray_count, opening.host_instance
        );
    }
    audit
}

fn audit_oring_seat(seat: &OringSeatLite) -> OringSeatAudit {
    let mut audit = OringSeatAudit {
        connector_instance: seat.connector_instance.clone(),
        part_number: seat.part_number.clone(),
        host_instance: seat.host_instance.clone(),
        axis: seat.axis,
        groove_axial_range_mm: seat.groove_axial_range_mm,
        wall_axial_range_mm: seat.wall_axial_range_mm,
        protrusion_outside_mm: None,
        status: OringSeatStatus::Unknown,
        note: String::new(),
    };
    if normalize3(seat.axis).is_none() {
        audit.note = "connector axis is degenerate".to_string();
        return audit;
    }
    let mut groove = seat.groove_axial_range_mm;
    if groove[0] > groove[1] {
        groove.swap(0, 1);
    }
    let mut wall = seat.wall_axial_range_mm;
    if wall[0] > wall[1] {
        wall.swap(0, 1);
    }
    let start_ok = groove[0] >= wall[0] - ORING_CONTAIN_TOL_MM - GAP_EPS_MM;
    let end_ok = groove[1] <= wall[1] + ORING_CONTAIN_TOL_MM + GAP_EPS_MM;
    let protrusion = (wall[0] - groove[0]).max(0.0) + (groove[1] - wall[1]).max(0.0);
    audit.protrusion_outside_mm = finite_or_none(protrusion);
    if start_ok && end_ok {
        audit.status = OringSeatStatus::Seated;
        audit.note = format!(
            "groove [{:.2}, {:.2}] lies inside endplate thickness [{:.2}, {:.2}]",
            groove[0], groove[1], wall[0], wall[1]
        );
    } else {
        audit.status = OringSeatStatus::Exposed;
        audit.note = format!(
            "groove [{:.2}, {:.2}] protrudes {:.2} mm outside endplate thickness [{:.2}, {:.2}]: \
             the O-ring would seal outside the box",
            groove[0], groove[1], protrusion, wall[0], wall[1]
        );
    }
    audit
}

fn loop_max_spacing(points: &[[f64; 3]]) -> Option<f64> {
    if points.len() < 2 {
        return None;
    }
    let mut worst: f64 = 0.0;
    for index in 0..points.len() {
        let next = (index + 1) % points.len();
        let delta = [
            points[next][0] - points[index][0],
            points[next][1] - points[index][1],
            points[next][2] - points[index][2],
        ];
        worst = worst.max((delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt());
    }
    finite_or_none(worst)
}

fn audit_seal_band(band: &SealBandLite, instances: &[InstanceLite], cache: &MeshCache) -> SealBandAudit {
    let contact_tol = if band.contact_tol_mm > 0.0 {
        band.contact_tol_mm
    } else {
        SEAL_CONTACT_MAX_GAP_MM
    };
    let mut audit = SealBandAudit {
        instance_name: band.instance_name.clone(),
        lid_instance: band.lid_instance.clone(),
        box_instance: band.box_instance.clone(),
        lid_points: band.lid_interface_points_mm.len(),
        lid_contact_points: 0,
        box_points: band.box_interface_points_mm.len(),
        box_contact_points: 0,
        max_lid_gap_mm: None,
        max_box_gap_mm: None,
        max_band_surface_gap_mm: None,
        max_point_spacing_mm: None,
        failing_points: Vec::new(),
        status: SealBandStatus::Unknown,
        note: String::new(),
    };

    let seal_index = instance_index_by_name(instances, &band.instance_name);
    let lid_index = instance_index_by_name(instances, &band.lid_instance);
    let box_index = instance_index_by_name(instances, &band.box_instance);
    let (Some(seal_index), Some(lid_index), Some(box_index)) = (seal_index, lid_index, box_index) else {
        audit.note = "seal, lid or box instance not present in the supplied instance list".to_string();
        return audit;
    };
    let (Some(seal_mesh), Some(lid_mesh), Some(box_mesh)) =
        (cache.bvh(seal_index), cache.bvh(lid_index), cache.bvh(box_index))
    else {
        audit.note = "seal/lid/box triangle mesh unavailable: band closure is unverifiable".to_string();
        return audit;
    };
    if audit.lid_points == 0 || audit.box_points == 0 {
        audit.note = "interface point loops are empty: band closure is unverifiable".to_string();
        return audit;
    }

    let mut max_lid: f64 = 0.0;
    let mut max_box: f64 = 0.0;
    let mut max_band: f64 = 0.0;
    let mut lid_failures: Vec<usize> = Vec::new();
    let mut box_failures: Vec<usize> = Vec::new();

    for (index, point) in band.lid_interface_points_mm.iter().enumerate() {
        let lid_gap = point_mesh_distance(lid_mesh, *point);
        let band_gap = point_mesh_distance(seal_mesh, *point);
        if lid_gap.is_finite() {
            max_lid = max_lid.max(lid_gap);
        }
        if band_gap.is_finite() {
            max_band = max_band.max(band_gap);
        }
        let on_band = band_gap <= band.band_surface_tol_mm + GAP_EPS_MM;
        if lid_gap <= contact_tol + GAP_EPS_MM && on_band {
            audit.lid_contact_points += 1;
        } else {
            lid_failures.push(index);
        }
    }
    for (index, point) in band.box_interface_points_mm.iter().enumerate() {
        let box_gap = point_mesh_distance(box_mesh, *point);
        let band_gap = point_mesh_distance(seal_mesh, *point);
        if box_gap.is_finite() {
            max_box = max_box.max(box_gap);
        }
        if band_gap.is_finite() {
            max_band = max_band.max(band_gap);
        }
        let on_band = band_gap <= band.band_surface_tol_mm + GAP_EPS_MM;
        if box_gap <= contact_tol + GAP_EPS_MM && on_band {
            audit.box_contact_points += 1;
        } else {
            box_failures.push(index);
        }
    }
    audit.max_lid_gap_mm = finite_or_none(max_lid);
    audit.max_box_gap_mm = finite_or_none(max_box);
    audit.max_band_surface_gap_mm = finite_or_none(max_band);

    let lid_spacing = loop_max_spacing(&band.lid_interface_points_mm);
    let box_spacing = loop_max_spacing(&band.box_interface_points_mm);
    let spacing = match (lid_spacing, box_spacing) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };
    audit.max_point_spacing_mm = spacing;
    let spacing_ok = band.max_sample_spacing_mm <= 0.0
        || match spacing {
            Some(value) => value <= band.max_sample_spacing_mm + GAP_EPS_MM,
            None => true,
        };

    for index in lid_failures.iter().take(16) {
        let point = band.lid_interface_points_mm[*index];
        audit.failing_points.push(format!(
            "lid interface point #{index} at ({:.2}, {:.2}, {:.2}) is not in contact",
            point[0], point[1], point[2]
        ));
    }
    for index in box_failures.iter().take(16) {
        let point = band.box_interface_points_mm[*index];
        audit.failing_points.push(format!(
            "box interface point #{index} at ({:.2}, {:.2}, {:.2}) is not in contact",
            point[0], point[1], point[2]
        ));
    }

    if !spacing_ok {
        audit.status = SealBandStatus::Open;
        audit.note = format!(
            "interface sampling leaves gaps up to {:?} mm (limit {:.2} mm): the band is not proven \
             continuous around the whole perimeter",
            audit.max_point_spacing_mm, band.max_sample_spacing_mm
        );
    } else if lid_failures.is_empty() && box_failures.is_empty() {
        audit.status = SealBandStatus::Closed;
        audit.note = format!(
            "all {} lid / {} box interface points are in contact (max gaps {:.3} / {:.3} mm)",
            audit.lid_points, audit.box_points, max_lid, max_box
        );
    } else {
        audit.status = SealBandStatus::Open;
        audit.note = format!(
            "{} lid and {} box interface points are out of contact (max gaps {:.3} / {:.3} mm): \
             the seal band is open",
            lid_failures.len(),
            box_failures.len(),
            max_lid,
            max_box
        );
    }
    audit
}

pub fn flow_seal_report(input: &FlowSealInput, instances: &[InstanceLite]) -> FlowSealReport {
    let cache = MeshCache::build(instances);
    let mut unknown_items: Vec<String> = Vec::new();
    for inst in instances {
        if instance_geometryless(inst) {
            unknown_items.push(format!(
                "instance '{}' ({}) carries no geometry",
                inst.instance_name, inst.part_number
            ));
        }
    }

    let mut intakes: Vec<IntakeAudit> = input
        .intakes
        .iter()
        .map(|intake| audit_intake(intake, instances, &cache))
        .collect();
    let intakes_passed = !intakes.is_empty() && intakes.iter().all(|audit| audit.status == IntakeSightStatus::Direct);

    // Fin base plate must sit against the cold plate (conductive contact, not fin-tip line contact).
    let mut fin_base_contacts: Vec<MateContact> = Vec::new();
    let mut seen_pairs: Vec<(String, String)> = Vec::new();
    for intake in &input.intakes {
        let Some(mate_name) = intake.base_plate_mate_instance.as_deref() else {
            unknown_items.push(format!(
                "intake '{}' declares no fin base-plate mating instance",
                intake.opening_id
            ));
            continue;
        };
        for (fin_index, fin) in instances.iter().enumerate() {
            if fin.part_number != intake.fin_part_number {
                continue;
            }
            let Some(mate_index) = instance_index_by_name(instances, mate_name) else {
                unknown_items.push(format!(
                    "fin base-plate mate '{}' is not in the instance list",
                    mate_name
                ));
                continue;
            };
            let key = (fin.instance_name.clone(), mate_name.to_string());
            if seen_pairs.contains(&key) {
                continue;
            }
            seen_pairs.push(key);
            let pair = measure_instance_pair(instances, &cache, fin_index, mate_index);
            let at_contact = if pair.gap_mm.is_finite() {
                Some(pair.gap_mm <= CONTACT_MAX_GAP_MM)
            } else {
                None
            };
            fin_base_contacts.push(MateContact {
                a_instance: fin.instance_name.clone(),
                b_instance: mate_name.to_string(),
                gap_mm: finite_or_none(pair.gap_mm),
                measure: pair.measure,
                at_contact,
            });
        }
    }
    let fin_base_contacts_passed =
        !fin_base_contacts.is_empty() && fin_base_contacts.iter().all(|contact| contact.at_contact == Some(true));

    // Wall penetrations.
    let mut wall_openings: Vec<WallOpeningAudit> = input
        .wall_openings
        .iter()
        .map(|opening| audit_wall_opening(opening, instances, &cache))
        .collect();
    wall_openings.sort_by(|a, b| a.opening_id.cmp(&b.opening_id));
    let open_wall_holes: Vec<String> = wall_openings
        .iter()
        .filter(|audit| audit.status == OpeningSealStatus::Open)
        .map(|audit| audit.opening_id.clone())
        .collect();
    let wall_openings_passed = input.wall_openings_inventory_complete
        && wall_openings
            .iter()
            .all(|audit| audit.status == OpeningSealStatus::Sealed);

    // O-ring seat containment.
    let oring_seats: Vec<OringSeatAudit> = input.oring_seats.iter().map(audit_oring_seat).collect();
    let oring_passed = !oring_seats.is_empty() && oring_seats.iter().all(|seat| seat.status == OringSeatStatus::Seated);

    // Seal band closure.
    let seal_band = input
        .seal_band
        .as_ref()
        .map(|band| audit_seal_band(band, instances, &cache));
    let seal_band_passed = seal_band
        .as_ref()
        .map(|audit| audit.status == SealBandStatus::Closed)
        .unwrap_or(false);
    if seal_band.is_none() {
        unknown_items.push("no seal band interface declared".to_string());
    }

    let mut report = FlowSealReport {
        criterion: FlowSealCriterion {
            intake_min_channel_fraction: INTAKE_MIN_CHANNEL_FRACTION,
            intake_default_min_sight_depth_mm: INTAKE_DEFAULT_MIN_SIGHT_DEPTH_MM,
            oring_contain_tol_mm: ORING_CONTAIN_TOL_MM,
            seal_contact_max_gap_mm: SEAL_CONTACT_MAX_GAP_MM,
            source: SOURCE_FLOW_SEAL.to_string(),
        },
        method: "exact ray/triangle line-of-sight (+Z for intakes, wall normal for penetrations) against world triangle meshes; \
                 point-to-mesh distances for the seal band; the fin base plate is judged by exact mesh contact"
            .to_string(),
        intakes: std::mem::take(&mut intakes),
        intakes_passed,
        wall_openings,
        open_wall_holes,
        wall_openings_inventory_complete: input.wall_openings_inventory_complete,
        wall_openings_passed,
        oring_seats,
        oring_passed,
        seal_band,
        seal_band_passed,
        fin_base_contacts,
        fin_base_contacts_passed,
        unknown_items,
        passed: false,
    };
    report.passed = report.intakes_passed
        && report.wall_openings_passed
        && report.oring_passed
        && report.seal_band_passed
        && report.fin_base_contacts_passed
        && report.unknown_items.is_empty();
    report
}

// ---------------------------------------------------------------------------
// 7. Dimension 3b — HV electrical clearance report
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ElectricalInput {
    /// HV live instance names (preferred selector when available).
    pub hv_instance_names: Vec<String>,
    /// HV live part numbers (selector fallback).
    pub hv_part_numbers: Vec<String>,
    /// Declared insulating interfaces (FR4 plates, PET film) excluded from the clearance field.
    /// These are *declarations*: they are echoed in the report, never silently dropped.
    pub dielectric_interface_instances: Vec<String>,
    /// Minimum clearance in mm; `0` -> [`HV_MIN_CLEARANCE_MM`].
    pub min_clearance_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairDistance {
    pub a_instance: String,
    pub b_instance: String,
    pub a_part_number: String,
    pub b_part_number: String,
    pub distance_mm: f64,
    pub measure: GapMeasure,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElectricalCriterion {
    pub min_clearance_mm: f64,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElectricalClearanceReport {
    pub criterion: ElectricalCriterion,
    pub method: String,
    pub hv_instance_count: usize,
    pub non_hv_instance_count: usize,
    pub checked_pair_count: usize,
    pub min_clearance: Option<PairDistance>,
    pub violations: Vec<PairDistance>,
    pub intra_hv_min: Option<PairDistance>,
    pub intra_hv_close_pairs: Vec<PairDistance>,
    pub intra_hv_checked_pairs: usize,
    pub dielectric_interfaces_declared: Vec<String>,
    pub unknown_hv_instances: Vec<String>,
    pub unknown_pair_count: usize,
    /// Always `unknown (Euclidean only)` until a geodesic creepage solver exists (contract `not_covered`).
    pub creepage_status: String,
    pub notes: Vec<String>,
    pub passed: bool,
}

impl ElectricalClearanceReport {
    fn unavailable(reason: &str) -> Self {
        Self {
            criterion: ElectricalCriterion {
                min_clearance_mm: HV_MIN_CLEARANCE_MM,
                source: SOURCE_ELECTRICAL.to_string(),
            },
            method: "unavailable".to_string(),
            hv_instance_count: 0,
            non_hv_instance_count: 0,
            checked_pair_count: 0,
            min_clearance: None,
            violations: Vec::new(),
            intra_hv_min: None,
            intra_hv_close_pairs: Vec::new(),
            intra_hv_checked_pairs: 0,
            dielectric_interfaces_declared: Vec::new(),
            unknown_hv_instances: Vec::new(),
            unknown_pair_count: 0,
            creepage_status: "unknown (Euclidean only)".to_string(),
            notes: vec![reason.to_string()],
            passed: false,
        }
    }
}

pub fn electrical_clearance_report(instances: &[InstanceLite], input: &ElectricalInput) -> ElectricalClearanceReport {
    let criterion_mm = if input.min_clearance_mm > 0.0 {
        input.min_clearance_mm
    } else {
        HV_MIN_CLEARANCE_MM
    };
    let hv_selector_empty = input.hv_instance_names.is_empty() && input.hv_part_numbers.is_empty();
    if hv_selector_empty || instances.is_empty() {
        let mut report = ElectricalClearanceReport::unavailable(if instances.is_empty() {
            "no instances supplied"
        } else {
            "no HV selector supplied: HV clearance cannot be determined"
        });
        report.criterion.min_clearance_mm = criterion_mm;
        return report;
    }

    let cache = MeshCache::build(instances);
    let hv_indices: Vec<usize> = instances
        .iter()
        .enumerate()
        .filter(|(_, inst)| {
            input.hv_instance_names.contains(&inst.instance_name) || input.hv_part_numbers.contains(&inst.part_number)
        })
        .map(|(index, _)| index)
        .collect();
    let hv_set: Vec<bool> = {
        let mut flags = vec![false; instances.len()];
        for &index in &hv_indices {
            flags[index] = true;
        }
        flags
    };
    let dielectric_names = &input.dielectric_interface_instances;
    let non_hv_indices: Vec<usize> = instances
        .iter()
        .enumerate()
        .filter(|(index, inst)| !hv_set[*index] && !dielectric_names.contains(&inst.instance_name))
        .map(|(index, _)| index)
        .collect();

    let mut unknown_hv_instances: Vec<String> = Vec::new();
    let mut unknown_pair_count = 0usize;
    let mut violations: Vec<PairDistance> = Vec::new();
    let mut checked_pair_count = 0usize;
    let mut min_clearance: Option<PairDistance> = None;
    let mut best_distance = f64::INFINITY;

    for &hv_index in &hv_indices {
        let hv_inst = &instances[hv_index];
        let Some(hv_aabb) = cache.aabb(hv_index) else {
            unknown_hv_instances.push(hv_inst.instance_name.clone());
            continue;
        };
        if cache.bvh(hv_index).is_none() {
            unknown_hv_instances.push(hv_inst.instance_name.clone());
            continue;
        }
        // Nearest non-HV neighbours, AABB-sorted. A pair beyond
        // `max(best_found, criterion)` can neither beat the recorded minimum (its exact distance is
        // at least its AABB gap) nor violate the clearance band, so the scan can stop there.
        let mut order: Vec<(usize, f64)> = non_hv_indices
            .iter()
            .filter_map(|&other| {
                cache
                    .aabb(other)
                    .map(|other_aabb| (other, aabb_distance(&hv_aabb, &other_aabb)))
            })
            .collect();
        order.sort_by(|a, b| a.1.total_cmp(&b.1));
        for &(other_index, aabb_gap) in &order {
            if aabb_gap > best_distance.max(criterion_mm) + GAP_EPS_MM {
                break;
            }
            let Some(other_aabb) = cache.aabb(other_index) else {
                continue;
            };
            let pair = measured_pair_gap(&hv_aabb, &other_aabb, cache.bvh(hv_index), cache.bvh(other_index));
            checked_pair_count += 1;
            if pair.measure == GapMeasure::AabbLowerBound {
                unknown_pair_count += 1;
                continue;
            }
            let candidate = PairDistance {
                a_instance: hv_inst.instance_name.clone(),
                b_instance: instances[other_index].instance_name.clone(),
                a_part_number: hv_inst.part_number.clone(),
                b_part_number: instances[other_index].part_number.clone(),
                distance_mm: pair.gap_mm,
                measure: pair.measure,
            };
            if pair.gap_mm < best_distance {
                best_distance = pair.gap_mm;
                min_clearance = Some(candidate.clone());
            }
            if pair.gap_mm < criterion_mm - GAP_EPS_MM {
                violations.push(candidate);
            }
        }
    }

    // HV-to-HV distances are reported for review; the netlist (mated conductors) is not modelled,
    // so they never drive `passed` (see notes).
    let mut intra_hv_pairs: Vec<PairDistance> = Vec::new();
    let mut intra_hv_checked = 0usize;
    for (position, &a_index) in hv_indices.iter().enumerate() {
        let Some(aabb_a) = cache.aabb(a_index) else {
            continue;
        };
        for &b_index in hv_indices.iter().skip(position + 1) {
            let Some(aabb_b) = cache.aabb(b_index) else {
                continue;
            };
            let pair = measured_pair_gap(&aabb_a, &aabb_b, cache.bvh(a_index), cache.bvh(b_index));
            intra_hv_checked += 1;
            if pair.measure == GapMeasure::AabbLowerBound {
                unknown_pair_count += 1;
                continue;
            }
            intra_hv_pairs.push(PairDistance {
                a_instance: instances[a_index].instance_name.clone(),
                b_instance: instances[b_index].instance_name.clone(),
                a_part_number: instances[a_index].part_number.clone(),
                b_part_number: instances[b_index].part_number.clone(),
                distance_mm: pair.gap_mm,
                measure: pair.measure,
            });
        }
    }
    intra_hv_pairs.sort_by(|a, b| a.distance_mm.total_cmp(&b.distance_mm));
    let intra_hv_close_pairs: Vec<PairDistance> = intra_hv_pairs
        .iter()
        .filter(|pair| pair.distance_mm < criterion_mm - GAP_EPS_MM)
        .cloned()
        .collect();
    let intra_hv_min = intra_hv_pairs.first().cloned();
    violations.sort_by(|a, b| a.distance_mm.total_cmp(&b.distance_mm));

    let mut report = ElectricalClearanceReport {
        criterion: ElectricalCriterion {
            min_clearance_mm: criterion_mm,
            source: SOURCE_ELECTRICAL.to_string(),
        },
        method: "exact triangle-mesh surface distance (aether_assembly::interference::mesh_min_distance_bvh); \
                  AABB lower bound only when a mesh is unavailable (counted as unknown)"
            .to_string(),
        hv_instance_count: hv_indices.len(),
        non_hv_instance_count: non_hv_indices.len(),
        checked_pair_count,
        min_clearance,
        violations,
        intra_hv_min,
        intra_hv_close_pairs,
        intra_hv_checked_pairs: intra_hv_checked,
        dielectric_interfaces_declared: dielectric_names.clone(),
        unknown_hv_instances,
        unknown_pair_count,
        creepage_status: "unknown (Euclidean only)".to_string(),
        notes: vec![
            "creepage along insulating surfaces (>= 20 mm) is not computed; only 3D Euclidean \
             clearance is measured (contract not_covered)"
                .to_string(),
            "HV-to-HV distances are informational: mated busbars/terminals legitimately touch and no \
             electrical netlist is available to distinguish same-node from different-potential pairs"
                .to_string(),
            "instances named as dielectric interfaces are excluded from the HV clearance field; the \
             declaration is echoed in `dielectric_interfaces_declared`"
                .to_string(),
        ],
        passed: false,
    };
    report.passed = report.hv_instance_count > 0
        && report.violations.is_empty()
        && report.unknown_hv_instances.is_empty()
        && report.unknown_pair_count == 0;
    report
}

// ---------------------------------------------------------------------------
// 8. Aggregate entry point — what `fsec_battery.rs` calls once at the end of a build
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FiveDInput {
    pub instances: Vec<InstanceLite>,
    pub circuit: Option<CircuitInput>,
    pub flow_seal: Option<FlowSealInput>,
    pub electrical: Option<ElectricalInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FiveDReports {
    /// Top-level manifest key required by the audit (`UNVERIFIED_5D_PHYSICS`).
    pub anti_float_report: AntiFloatReport,
    /// Top-level manifest key required by the audit (`UNVERIFIED_5D_PHYSICS`).
    pub circuit_topology_report: CircuitTopologyReport,
    pub flow_seal_report: FlowSealReport,
    pub electrical_clearance_report: ElectricalClearanceReport,
}

impl FiveDReports {
    /// True only when all four dimensions are proven (no floating, no short/missing link, direct
    /// flow/sealed box, HV clearance).
    pub fn passed(&self) -> bool {
        self.anti_float_report.passed
            && self.circuit_topology_report.passed
            && self.flow_seal_report.passed
            && self.electrical_clearance_report.passed
    }

    /// One-line CLI summary, e.g.
    /// `5D: anti-float 0 floating / 0 marginal; circuit 0 short, 0 missing link; ...`.
    pub fn summary_line(&self) -> String {
        format!(
            "5D: anti-float {} floating / {} marginal / {} unknown; circuit {} short / {} missing link / {} degree error; \
             flow+seal intakes={} hole={} oring={} band={}; HV clearance violations={} unknown={}",
            self.anti_float_report.floating_count,
            self.anti_float_report.marginal_count,
            self.anti_float_report.unknown_count,
            self.circuit_topology_report.short_circuits.len(),
            self.circuit_topology_report.missing_connections.len(),
            self.circuit_topology_report.degree_errors.len(),
            self.flow_seal_report.intakes_passed,
            self.flow_seal_report.wall_openings_passed,
            self.flow_seal_report.oring_passed,
            self.flow_seal_report.seal_band_passed,
            self.electrical_clearance_report.violations.len(),
            self.electrical_clearance_report.unknown_pair_count
        )
    }
}

/// Build all four 5D reports.
///
/// This is the single call the battery builder needs: fill [`FiveDInput`] with the world-space
/// instance triangles and the circuit/flow/electrical seams, then move the four public report
/// fields into the manifest struct (they must stay *top-level* keys `anti_float_report` /
/// `circuit_topology_report` for the audit to see them).
pub fn emit_reports(input: &FiveDInput) -> FiveDReports {
    let anti_float_report = anti_float_report(&input.instances);
    let circuit_topology_report = match &input.circuit {
        Some(circuit) => circuit_topology_report(circuit),
        None => CircuitTopologyReport::unavailable("circuit topology input not supplied by the builder"),
    };
    let flow_seal_report = match &input.flow_seal {
        Some(flow_seal) => flow_seal_report(flow_seal, &input.instances),
        None => FlowSealReport::unavailable("flow/seal input not supplied by the builder"),
    };
    let electrical_clearance_report = match &input.electrical {
        Some(electrical) => electrical_clearance_report(&input.instances, electrical),
        None => ElectricalClearanceReport::unavailable("electrical clearance input not supplied by the builder"),
    };
    FiveDReports {
        anti_float_report,
        circuit_topology_report,
        flow_seal_report,
        electrical_clearance_report,
    }
}
