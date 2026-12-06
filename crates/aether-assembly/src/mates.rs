use aether_contracts::MaterialDensitySource;
use nalgebra::{Isometry3, Point3, Translation3, Unit, UnitQuaternion, Vector3};
use serde::{Deserialize, Serialize};

/// Characteristic lever arm used to convert angular mate errors (radians) into an
/// equivalent millimetre residual, so that a single `tol_mm` threshold drives both
/// linear and rotational convergence.
pub const ANGULAR_RESIDUAL_LENGTH_MM: f64 = 50.0;

/// Historical lever arm used to convert axis-alignment sine errors into an
/// equivalent millimetre residual (kept for backward-compatible convergence).
const AXIS_RESIDUAL_LEVER_MM: f64 = 10.0;

/// Tolerance used when deciding whether an axis-aligned box pair is *touching*
/// (coplanar face contact) rather than genuinely overlapping / separated.
const AABB_TOUCH_EPS_MM: f64 = 1e-4;

/// Deterministic non-axis ray direction used by the point-in-mesh parity test.
/// Its components are incommensurable with the axis-aligned geometry produced by
/// typical CAD primitives, which avoids grazing edge/vertex hits.
const PARITY_RAY: [f64; 3] = [0.312_529_1, 0.540_237_7, 0.781_831_4];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssemblyPartInstance {
    pub id: usize,
    pub name: String,
    pub part_number: String,
    pub is_grounded: bool,
    pub pose: Isometry3<f64>,
    pub local_bbox_min: [f64; 3],
    pub local_bbox_max: [f64; 3],
    #[serde(default)]
    pub local_triangles: Vec<[[f64; 3]; 3]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MateConstraint {
    CoincidentPoints {
        part_a: usize,
        local_pt_a: [f64; 3],
        part_b: usize,
        local_pt_b: [f64; 3],
    },
    ConcentricAxes {
        part_a: usize,
        local_origin_a: [f64; 3],
        local_axis_a: [f64; 3],
        part_b: usize,
        local_origin_b: [f64; 3],
        local_axis_b: [f64; 3],
    },
    PlaneMateDistance {
        part_a: usize,
        local_origin_a: [f64; 3],
        local_normal_a: [f64; 3],
        part_b: usize,
        local_origin_b: [f64; 3],
        local_normal_b: [f64; 3],
        distance_mm: f64,
    },
    ParallelAxes {
        part_a: usize,
        local_axis_a: [f64; 3],
        part_b: usize,
        local_axis_b: [f64; 3],
    },
    /// Two planar faces become coplanar with anti-parallel outward normals
    /// (a standard "mate" / "flush" assembly constraint).
    CoincidentPlanes {
        part_a: usize,
        local_origin_a: [f64; 3],
        local_normal_a: [f64; 3],
        part_b: usize,
        local_origin_b: [f64; 3],
        local_normal_b: [f64; 3],
    },
    /// Keeps two point features at an exact separation along their connecting line.
    DistancePoints {
        part_a: usize,
        local_pt_a: [f64; 3],
        part_b: usize,
        local_pt_b: [f64; 3],
        distance_mm: f64,
    },
    /// Drives the angle between two planar face normals to `angle_deg` (0..=180).
    AngleBetweenPlanes {
        part_a: usize,
        local_normal_a: [f64; 3],
        part_b: usize,
        local_normal_b: [f64; 3],
        angle_deg: f64,
    },
}

impl MateConstraint {
    /// The two part indices referenced by this mate.
    pub fn part_indices(&self) -> [usize; 2] {
        match self {
            Self::CoincidentPoints { part_a, part_b, .. }
            | Self::ConcentricAxes { part_a, part_b, .. }
            | Self::PlaneMateDistance { part_a, part_b, .. }
            | Self::ParallelAxes { part_a, part_b, .. }
            | Self::CoincidentPlanes { part_a, part_b, .. }
            | Self::DistancePoints { part_a, part_b, .. }
            | Self::AngleBetweenPlanes { part_a, part_b, .. } => [*part_a, *part_b],
        }
    }

    /// Number of rigid-body degrees of freedom removed by this mate in 3D.
    pub fn dof_removed(&self) -> isize {
        match self {
            Self::CoincidentPoints { .. } => 3,
            Self::ConcentricAxes { .. } => 4,
            Self::PlaneMateDistance { .. } => 3,
            Self::ParallelAxes { .. } => 2,
            Self::CoincidentPlanes { .. } => 3,
            Self::DistancePoints { .. } => 1,
            Self::AngleBetweenPlanes { .. } => 1,
        }
    }

    /// WP-D2 / M01: the human-readable constraint kind, used in mate satisfaction reports.
    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::CoincidentPoints { .. } => "coincident",
            Self::ConcentricAxes { .. } => "concentric",
            Self::PlaneMateDistance { .. } => "offset",
            Self::ParallelAxes { .. } => "parallel",
            Self::CoincidentPlanes { .. } => "coincident_planes",
            Self::DistancePoints { .. } => "distance",
            Self::AngleBetweenPlanes { .. } => "angle",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BomItem {
    pub part_number: String,
    pub name: String,
    pub quantity: usize,
    // ---- WP-D2 / M02: material + mass columns ---------------------------------------------
    /// Material name as declared by the model (`material = "steel"`), if any.
    #[serde(default)]
    pub material: Option<String>,
    /// Density the mass column was computed at, kg/m³.
    #[serde(default)]
    pub density_kg_m3: Option<f64>,
    /// Provenance of that density (D17: an assumption must be labelled).
    #[serde(default)]
    pub density_source: Option<MaterialDensitySource>,
    /// Human-readable note when the density is an assumption (no material assigned).
    #[serde(default)]
    pub density_note: Option<String>,
    /// Volume of **one** instance of this part, mm³.
    #[serde(default)]
    pub unit_volume_mm3: Option<f64>,
    /// Mass of **one** instance, kg: `unit_volume_mm3 × 1e-9 × density_kg_m3`.
    #[serde(default)]
    pub unit_mass_kg: Option<f64>,
    /// Mass of this line, kg: `unit_mass_kg × quantity`.
    #[serde(default)]
    pub total_mass_kg: Option<f64>,
}

/// WP-D2 / M01: the measured satisfaction of one mate (no solver — the residuals are *measured*
/// on the declared part poses, and an unsatisfied mate carries an explicit reason).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MateSatisfaction {
    /// Index of the mate in `AssemblyGraph::mates` (the declaration order).
    pub mate_index: usize,
    /// The constraint kind, as reported to the user: `coincident` | `offset` | `angle` | `parallel`
    /// (or the assembly model's other kinds when a caller builds those directly).
    pub mate_kind: String,
    pub part_a: String,
    pub part_b: String,
    /// Residual measured on the declared poses, in mm (angular residuals are converted to mm by
    /// the existing `ANGULAR_RESIDUAL_LENGTH_MM` lever, exactly as the solver path does).
    pub residual_mm: f64,
    /// The tolerance the residual was compared against, mm.
    pub tol_mm: f64,
    pub satisfied: bool,
    /// Explicit failure reason; `None` iff `satisfied`.
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MateSolveReport {
    /// True only when at least one solver iteration was evaluated *and* the last
    /// evaluated iteration finished with `max_residual_mm <= tol_mm`.
    pub converged: bool,
    /// Residual of the last evaluated iteration (mm). With `max_iters == 0` this is
    /// the residual of the initial (uncorrected) state, and it never counts as
    /// convergence because no iteration was performed.
    pub max_residual_mm: f64,
    /// Number of solver loop passes actually executed (0 when `max_iters == 0`).
    pub iterations: usize,
    pub clashes: Vec<(String, String, f64)>,
    pub bom: Vec<BomItem>,
    /// Remaining degrees of freedom = 6 * (number of ungrounded parts) - sum of
    /// the DOF removed by every mate acting on at least one ungrounded part.
    /// Negative values indicate a structurally over-constrained assembly.
    pub dof_remaining: isize,
    /// True when the mates remove more DOF than the ungrounded parts possess.
    pub over_constrained: bool,
    /// Residual of every mate, in the same order as `AssemblyGraph::mates`, from
    /// the last evaluated iteration.
    pub per_mate_residuals: Vec<f64>,
    /// Names of ungrounded parts that are either unconstrained or still violate
    /// at least one incident mate at `tol_mm` after solving.
    pub unsolved_parts: Vec<String>,
    /// Human readable explanation when `converged == false`.
    pub reason: Option<String>,
}

/// Multi-part 3D SE(3) Assembly Mate Solver + Clash & BOM Engine.
#[derive(Debug, Default, Clone)]
pub struct AssemblyGraph {
    pub parts: Vec<AssemblyPartInstance>,
    pub mates: Vec<MateConstraint>,
}

impl AssemblyGraph {
    pub fn add_part(&mut self, mut p: AssemblyPartInstance) -> usize {
        let id = self.parts.len();
        p.id = id;
        self.parts.push(p);
        id
    }

    pub fn add_mate(&mut self, mate: MateConstraint) {
        self.mates.push(mate);
    }

    /// Solve 3D assembly mates by alternating SE(3) rotational alignment with
    /// translational projection of every mate residual.
    ///
    /// Semantics guaranteed by this solver:
    /// * Convergence requires **at least one evaluated iteration**: with
    ///   `max_iters == 0` no correction is applied and the report is never
    ///   `converged`, even if the initial residual is already below `tol_mm`.
    /// * `max_residual_mm` and `per_mate_residuals` always come from the last
    ///   evaluated iteration.
    /// * `iterations` equals the number of loop passes actually executed.
    /// * Grounded parts never move; a single movable counterpart absorbs the
    ///   entire correction. When both parts are free the correction is shared
    ///   50/50.
    /// * Mates are processed in insertion order, so repeated solves of the same
    ///   graph are bit-for-bit deterministic.
    pub fn solve_mates(&mut self, max_iters: usize, tol_mm: f64) -> MateSolveReport {
        let tol = tol_mm.max(0.0);
        let mut iterations = 0usize;
        let mut per_mate_residuals = Vec::new();
        let mut max_res = 0.0_f64;

        if max_iters == 0 {
            // Evaluate (but never correct) the initial state, so the report carries
            // an honest residual instead of the old "0.0 residual => converged" lie.
            per_mate_residuals = self.mate_pass(false);
            max_res = per_mate_residuals.iter().copied().fold(0.0, f64::max);
        } else {
            for _ in 0..max_iters {
                iterations += 1;
                per_mate_residuals = self.mate_pass(true);
                max_res = per_mate_residuals.iter().copied().fold(0.0, f64::max);
                if max_res <= tol {
                    break;
                }
            }
        }

        let converged = iterations > 0 && max_res <= tol;

        let movable_parts = self.parts.iter().filter(|p| !p.is_grounded).count() as isize;
        let free_dof = 6 * movable_parts;
        let mut used_dof = 0isize;
        for mate in &self.mates {
            let [a, b] = mate.part_indices();
            // A mate between two grounded parts constrains nothing.
            if self.parts[a].is_grounded && self.parts[b].is_grounded {
                continue;
            }
            used_dof += mate.dof_removed();
        }
        let dof_remaining = free_dof - used_dof;
        let over_constrained = used_dof > free_dof;

        let unsolved_parts = self.unsolved_parts(&per_mate_residuals, tol);
        let clashes = self.detect_world_aabb_clashes();
        let bom = self.generate_bom();

        let reason = if converged {
            None
        } else if iterations == 0 {
            Some(format!(
                "max_iters == 0: no solver iteration was evaluated (initial residual {max_res:.6} mm, tol {tol:.6} mm)"
            ))
        } else if over_constrained {
            Some(format!(
                "over-constrained assembly ({used_dof} constrained DOF vs {free_dof} free DOF) failed to converge after {iterations} iteration(s): residual {max_res:.6} mm > tol {tol:.6} mm"
            ))
        } else {
            Some(format!(
                "not converged after {iterations} iteration(s): residual {max_res:.6} mm > tol {tol:.6} mm"
            ))
        };

        MateSolveReport {
            converged,
            max_residual_mm: max_res,
            iterations,
            clashes,
            bom,
            dof_remaining,
            over_constrained,
            per_mate_residuals,
            unsolved_parts,
            reason,
        }
    }

    /// WP-D2 / M01: measure every mate residual on the **declared** poses, without moving anything.
    ///
    /// This is deliberately *not* a solver: `mate_pass(false)` only measures, so the caller gets the
    /// honest residual of the assembly as modelled. WP-I3 owns DOF solving; until then a product
    /// assembly must report "mate X is unsatisfied by Y mm" instead of silently translating parts to
    /// fake convergence. Returns one residual per mate, in declaration order.
    pub fn measure_mate_residuals(&self) -> Vec<f64> {
        // `mate_pass` takes `&mut self` only because its correcting mode mutates; the measuring
        // mode mutates nothing, so a clone keeps the caller's graph untouched.
        let mut probe = self.clone();
        probe.mate_pass(false)
    }

    /// WP-D2 / M01: measure and judge every mate against `tol_mm`, with an explicit reason for
    /// every unsatisfied constraint (the `unsatisfied_mate_reports_reason` product behaviour).
    pub fn evaluate_mate_satisfaction(&self, tol_mm: f64) -> Vec<MateSatisfaction> {
        let residuals = self.measure_mate_residuals();
        residuals
            .iter()
            .enumerate()
            .map(|(index, &residual)| self.satisfaction_row(index, residual, tol_mm.max(0.0)))
            .collect()
    }

    /// WP-D2 / M01: like [`Self::evaluate_mate_satisfaction`] but each mate has its own tolerance
    /// (the DSL allows per-mate `tol = ...`). The tolerance list must have one entry per mate; a
    /// mismatch is an explicit error instead of a silently reused default.
    pub fn evaluate_mate_satisfaction_with_tolerances(
        &self,
        tolerances_mm: &[f64],
    ) -> Result<Vec<MateSatisfaction>, String> {
        if tolerances_mm.len() != self.mates.len() {
            return Err(format!(
                "mate tolerance list has {} entries but the assembly declares {} mate(s); \
                 every mate needs exactly one tolerance",
                tolerances_mm.len(),
                self.mates.len()
            ));
        }
        let residuals = self.measure_mate_residuals();
        Ok(residuals
            .iter()
            .enumerate()
            .map(|(index, &residual)| self.satisfaction_row(index, residual, tolerances_mm[index].max(0.0)))
            .collect())
    }

    fn satisfaction_row(&self, index: usize, residual: f64, tol: f64) -> MateSatisfaction {
        let mate = &self.mates[index];
        let [a, b] = mate.part_indices();
        let satisfied = residual <= tol;
        let reason = if satisfied {
            None
        } else {
            Some(format!(
                "mate #{} ({} between '{}' and '{}') is not satisfied: residual {:.6} mm > tol {:.6} mm; \
                 parts keep their declared poses because WP-D2 has no DOF solver (WP-I3 owns it)",
                index,
                mate.kind_name(),
                self.parts[a].name,
                self.parts[b].name,
                residual,
                tol
            ))
        };
        MateSatisfaction {
            mate_index: index,
            mate_kind: mate.kind_name().to_string(),
            part_a: self.parts[a].name.clone(),
            part_b: self.parts[b].name.clone(),
            residual_mm: residual,
            tol_mm: tol,
            satisfied,
            reason,
        }
    }

    /// Run one Gauss-Seidel style pass over every mate, in insertion order.
    ///
    /// Returns the residual measured for every mate (same order as `self.mates`)
    /// before that mate's own correction is applied. When `apply` is `false` the
    /// pass only measures the current state and mutates nothing.
    fn mate_pass(&mut self, apply: bool) -> Vec<f64> {
        let mates = self.mates.clone();
        let mut residuals = Vec::with_capacity(mates.len());
        for mate in mates {
            let residual = match mate {
                MateConstraint::CoincidentPoints {
                    part_a,
                    local_pt_a,
                    part_b,
                    local_pt_b,
                } => {
                    let wa = self.world_point(part_a, local_pt_a);
                    let wb = self.world_point(part_b, local_pt_b);
                    let err = wa - wb;
                    if apply {
                        self.shift_pair(part_a, part_b, err);
                    }
                    err.norm()
                }
                MateConstraint::ConcentricAxes {
                    part_a,
                    local_origin_a,
                    local_axis_a,
                    part_b,
                    local_origin_b,
                    local_axis_b,
                } => {
                    let aa = self.world_dir(part_a, local_axis_a);
                    let ab = self.world_dir(part_b, local_axis_b);
                    let ang_err = ab.cross(&aa).norm();
                    if apply && ang_err > 1e-12 {
                        if !self.parts[part_b].is_grounded {
                            let q = rotation_aligning(&ab, &aa);
                            self.apply_world_rotation(part_b, &q);
                        } else if !self.parts[part_a].is_grounded {
                            let q = rotation_aligning(&aa, &ab);
                            self.apply_world_rotation(part_a, &q);
                        }
                    }
                    // Re-read the common axis after any rotational correction.
                    let aa = self.world_dir(part_a, local_axis_a);
                    let oa = self.world_point(part_a, local_origin_a);
                    let ob = self.world_point(part_b, local_origin_b);
                    let diff = oa - ob;
                    let perp = diff - aa * diff.dot(&aa);
                    if apply {
                        self.shift_pair(part_a, part_b, perp);
                    }
                    (ang_err * AXIS_RESIDUAL_LEVER_MM).max(perp.norm())
                }
                MateConstraint::PlaneMateDistance {
                    part_a,
                    local_origin_a,
                    local_normal_a,
                    part_b,
                    local_origin_b,
                    local_normal_b,
                    distance_mm,
                } => {
                    let na = self.world_dir(part_a, local_normal_a);
                    let nb = self.world_dir(part_b, local_normal_b);
                    if apply && !self.parts[part_b].is_grounded {
                        let target_nb = -na;
                        if (nb - target_nb).norm() > 1e-8 {
                            let q = rotation_aligning(&nb, &target_nb);
                            self.apply_world_rotation(part_b, &q);
                        }
                    } else if apply && !self.parts[part_a].is_grounded {
                        let target_na = -nb;
                        if (na - target_na).norm() > 1e-8 {
                            let q = rotation_aligning(&na, &target_na);
                            self.apply_world_rotation(part_a, &q);
                        }
                    }
                    let na = self.world_dir(part_a, local_normal_a);
                    let oa = self.world_point(part_a, local_origin_a);
                    let ob = self.world_point(part_b, local_origin_b);
                    let cur_d = (ob - oa).dot(&na);
                    let delta = na * (distance_mm - cur_d);
                    if apply {
                        self.shift_pair(part_a, part_b, delta);
                    }
                    delta.norm()
                }
                MateConstraint::ParallelAxes {
                    part_a,
                    local_axis_a,
                    part_b,
                    local_axis_b,
                } => {
                    let aa = self.world_dir(part_a, local_axis_a);
                    let ab = self.world_dir(part_b, local_axis_b);
                    let err = aa.cross(&ab).norm();
                    if apply && err > 1e-12 {
                        if !self.parts[part_b].is_grounded {
                            let q = rotation_aligning(&ab, &aa);
                            self.apply_world_rotation(part_b, &q);
                        } else if !self.parts[part_a].is_grounded {
                            let q = rotation_aligning(&aa, &ab);
                            self.apply_world_rotation(part_a, &q);
                        }
                    }
                    err * AXIS_RESIDUAL_LEVER_MM
                }
                MateConstraint::CoincidentPlanes {
                    part_a,
                    local_origin_a,
                    local_normal_a,
                    part_b,
                    local_origin_b,
                    local_normal_b,
                } => {
                    if apply {
                        let na = self.world_dir(part_a, local_normal_a);
                        let nb = self.world_dir(part_b, local_normal_b);
                        if !self.parts[part_b].is_grounded {
                            let q = rotation_aligning(&nb, &(-na));
                            self.apply_world_rotation(part_b, &q);
                        } else if !self.parts[part_a].is_grounded {
                            let q = rotation_aligning(&na, &(-nb));
                            self.apply_world_rotation(part_a, &q);
                        }
                    }
                    let na = self.world_dir(part_a, local_normal_a);
                    let nb = self.world_dir(part_b, local_normal_b);
                    // |na + nb| == 0 exactly when the normals are anti-parallel.
                    let ang_err = (na + nb).norm();
                    let oa = self.world_point(part_a, local_origin_a);
                    let ob = self.world_point(part_b, local_origin_b);
                    let offset = (ob - oa).dot(&na);
                    let residual = (ang_err * ANGULAR_RESIDUAL_LENGTH_MM).max(offset.abs());
                    if apply {
                        self.shift_pair(part_a, part_b, na * (-offset));
                    }
                    residual
                }
                MateConstraint::DistancePoints {
                    part_a,
                    local_pt_a,
                    part_b,
                    local_pt_b,
                    distance_mm,
                } => {
                    let wa = self.world_point(part_a, local_pt_a);
                    let wb = self.world_point(part_b, local_pt_b);
                    let dir = wb - wa;
                    let dist = dir.norm();
                    let residual = (dist - distance_mm).abs();
                    if apply {
                        let unit = if dist > 1e-9 { dir / dist } else { Vector3::x() };
                        self.shift_pair(part_a, part_b, unit * (distance_mm - dist));
                    }
                    residual
                }
                MateConstraint::AngleBetweenPlanes {
                    part_a,
                    local_normal_a,
                    part_b,
                    local_normal_b,
                    angle_deg,
                } => {
                    let target = angle_deg.to_radians().clamp(0.0, std::f64::consts::PI);
                    let na = self.world_dir(part_a, local_normal_a);
                    let nb = self.world_dir(part_b, local_normal_b);
                    let angle = na.dot(&nb).clamp(-1.0, 1.0).acos();
                    if apply {
                        let diff = angle - target;
                        if diff.abs() > 1e-14 {
                            let cross = na.cross(&nb);
                            let axis = if cross.norm() > 1e-9 {
                                Unit::new_normalize(cross)
                            } else {
                                // Parallel / anti-parallel normals: pick a deterministic
                                // perpendicular rotation axis.
                                Unit::new_normalize(perpendicular_axis(&na))
                            };
                            let q = UnitQuaternion::from_axis_angle(&axis, diff);
                            if !self.parts[part_b].is_grounded {
                                self.apply_world_rotation(part_b, &q);
                            } else if !self.parts[part_a].is_grounded {
                                self.apply_world_rotation(part_a, &q.inverse());
                            }
                        }
                    }
                    let na = self.world_dir(part_a, local_normal_a);
                    let nb = self.world_dir(part_b, local_normal_b);
                    let angle_after = na.dot(&nb).clamp(-1.0, 1.0).acos();
                    (angle_after - target).abs() * ANGULAR_RESIDUAL_LENGTH_MM
                }
            };
            residuals.push(residual);
        }
        residuals
    }

    fn world_point(&self, part: usize, local: [f64; 3]) -> Vector3<f64> {
        self.parts[part].pose.transform_point(&Point3::from(local)).coords
    }

    fn world_dir(&self, part: usize, local: [f64; 3]) -> Vector3<f64> {
        unit_or(
            self.parts[part].pose.transform_vector(&Vector3::from(local)),
            Vector3::z(),
        )
    }

    /// Ungrounded parts that are either referenced by no mate at all, or still
    /// violate an incident mate at `tol` after solving.
    fn unsolved_parts(&self, residuals: &[f64], tol: f64) -> Vec<String> {
        let mut unsolved = Vec::new();
        for (idx, part) in self.parts.iter().enumerate() {
            if part.is_grounded {
                continue;
            }
            let mut referenced = false;
            let mut failing = false;
            for (mi, mate) in self.mates.iter().enumerate() {
                if !mate.part_indices().contains(&idx) {
                    continue;
                }
                referenced = true;
                let residual = residuals.get(mi).copied().unwrap_or(f64::INFINITY);
                let satisfied = residual.is_finite() && residual <= tol;
                if !satisfied {
                    failing = true;
                }
            }
            if !referenced || failing {
                unsolved.push(part.name.clone());
            }
        }
        unsolved
    }

    /// Apply `q` (a world-frame rotation) to `part`. Grounded parts never move.
    fn apply_world_rotation(&mut self, part: usize, q: &UnitQuaternion<f64>) {
        if !self.parts[part].is_grounded {
            self.parts[part].pose.rotation = q * self.parts[part].pose.rotation;
        }
    }

    /// Translate the pair to cancel the positional mate error `delta_b_to_a`
    /// (the vector `b` must move relative to `a`). Grounded parts are immovable
    /// and the free part takes the full correction; two free parts share it 50/50.
    fn shift_pair(&mut self, part_a: usize, part_b: usize, delta_b_to_a: Vector3<f64>) {
        let ga = self.parts[part_a].is_grounded;
        let gb = self.parts[part_b].is_grounded;
        match (ga, gb) {
            (true, true) => {}
            (true, false) => {
                let t = &mut self.parts[part_b].pose.translation;
                *t = Translation3::from(t.vector + delta_b_to_a);
            }
            (false, true) => {
                let t = &mut self.parts[part_a].pose.translation;
                *t = Translation3::from(t.vector - delta_b_to_a);
            }
            (false, false) => {
                let half = delta_b_to_a * 0.5;
                let ta = &mut self.parts[part_a].pose.translation;
                *ta = Translation3::from(ta.vector - half);
                let tb = &mut self.parts[part_b].pose.translation;
                *tb = Translation3::from(tb.vector + half);
            }
        }
    }

    fn world_aabb(&self, p: &AssemblyPartInstance) -> ([f64; 3], [f64; 3]) {
        let lo = p.local_bbox_min;
        let hi = p.local_bbox_max;
        let mut wmin = [f64::INFINITY; 3];
        let mut wmax = [f64::NEG_INFINITY; 3];
        for ix in [lo[0], hi[0]] {
            for iy in [lo[1], hi[1]] {
                for iz in [lo[2], hi[2]] {
                    let wp = p.pose.transform_point(&Point3::new(ix, iy, iz));
                    for k in 0..3 {
                        wmin[k] = wmin[k].min(wp[k]);
                        wmax[k] = wmax[k].max(wp[k]);
                    }
                }
            }
        }
        (wmin, wmax)
    }

    fn world_triangles(&self, p: &AssemblyPartInstance) -> Vec<[Vector3<f64>; 3]> {
        p.local_triangles
            .iter()
            .map(|tri| {
                [
                    p.pose.transform_point(&Point3::from(tri[0])).coords,
                    p.pose.transform_point(&Point3::from(tri[1])).coords,
                    p.pose.transform_point(&Point3::from(tri[2])).coords,
                ]
            })
            .collect()
    }

    /// Detect interferences between every part pair.
    ///
    /// Four distinct detections are combined and reported through the same
    /// `(part_a, part_b, penetration_depth_mm)` shape:
    /// 1. **AABB volume overlap** for parts without tessellation.
    /// 2. **Surface piercing** (`meshes_strictly_intersect`) for tessellated
    ///    parts, preserving the historical narrow phase.
    /// 3. **Containment**: a tessellated part swallowed by another part produces
    ///    no triangle piercing at all, so a deterministic ray-parity test detects
    ///    it (reported depth = enclosing AABB margin).
    /// 4. **Coplanar face overlap** between two exactly touching axis-aligned
    ///    boxes (reported depth = 0.0) instead of silently discarding them.
    fn detect_world_aabb_clashes(&self) -> Vec<(String, String, f64)> {
        let mut clashes = Vec::new();
        for i in 0..self.parts.len() {
            let (a0, a1) = self.world_aabb(&self.parts[i]);
            let mut tris_a_cache: Option<Vec<[Vector3<f64>; 3]>> = None;
            for j in (i + 1)..self.parts.len() {
                let (b0, b1) = self.world_aabb(&self.parts[j]);

                // Per-axis overlap: positive => volumetric overlap on that axis,
                // |value| <= eps => exact coplanar touch.
                let mut axis_overlap = [0.0f64; 3];
                let mut separated = false;
                for k in 0..3 {
                    let d = a1[k].min(b1[k]) - a0[k].max(b0[k]);
                    axis_overlap[k] = d;
                    if d < -AABB_TOUCH_EPS_MM {
                        separated = true;
                        break;
                    }
                }
                if separated {
                    continue;
                }
                let min_pen = axis_overlap.iter().copied().fold(f64::INFINITY, f64::min);
                let has_tris = !self.parts[i].local_triangles.is_empty() && !self.parts[j].local_triangles.is_empty();

                if min_pen > AABB_TOUCH_EPS_MM {
                    if has_tris {
                        let ta = tris_a_cache.get_or_insert_with(|| self.world_triangles(&self.parts[i]));
                        let tb = self.world_triangles(&self.parts[j]);
                        let depth = if meshes_strictly_intersect(ta, &tb) {
                            Some(min_pen)
                        } else {
                            containment_depth(ta, &tb, &a0, &a1, &b0, &b1)
                        };
                        if let Some(depth) = depth {
                            clashes.push((self.parts[i].name.clone(), self.parts[j].name.clone(), depth));
                        }
                    } else {
                        clashes.push((self.parts[i].name.clone(), self.parts[j].name.clone(), min_pen));
                    }
                    continue;
                }

                // Touching pair: only two true axis-aligned boxes can be reasoned
                // about as overlapping coplanar faces.
                if is_axis_aligned_box(&self.parts[i]) && is_axis_aligned_box(&self.parts[j]) {
                    let mut coplanar_axes = 0usize;
                    let mut face_area = 1.0f64;
                    for d in axis_overlap {
                        if d.abs() <= AABB_TOUCH_EPS_MM {
                            coplanar_axes += 1;
                        } else {
                            face_area *= d;
                        }
                    }
                    if coplanar_axes == 1 && face_area > AABB_TOUCH_EPS_MM {
                        clashes.push((self.parts[i].name.clone(), self.parts[j].name.clone(), 0.0));
                    }
                }
            }
        }
        clashes
    }

    pub fn generate_bom(&self) -> Vec<BomItem> {
        let mut map: std::collections::BTreeMap<String, BomItem> = std::collections::BTreeMap::new();
        for p in &self.parts {
            map.entry(p.part_number.clone())
                .and_modify(|e| e.quantity += 1)
                .or_insert(BomItem {
                    part_number: p.part_number.clone(),
                    name: p.name.clone(),
                    quantity: 1,
                    // This legacy graph-only collector has no geometry/density channel; the
                    // WP-D2 mass-aware BOM is built by `aether_assembly::assembly` (which owns the
                    // solids and the WP-D1 mass properties). Unset here, never a fabricated 0 kg.
                    material: None,
                    density_kg_m3: None,
                    density_source: None,
                    density_note: None,
                    unit_volume_mm3: None,
                    unit_mass_kg: None,
                    total_mass_kg: None,
                });
        }
        map.into_values().collect()
    }
}

fn aabb_contains(outer_min: &[f64; 3], outer_max: &[f64; 3], inner_min: &[f64; 3], inner_max: &[f64; 3]) -> bool {
    (0..3).all(|k| inner_min[k] >= outer_min[k] - AABB_TOUCH_EPS_MM && inner_max[k] <= outer_max[k] + AABB_TOUCH_EPS_MM)
}

/// True when the part is a pure-translation placement of exactly the 12
/// triangles of its local bounding box, i.e. an axis-aligned box in world space.
fn is_axis_aligned_box(p: &AssemblyPartInstance) -> bool {
    if p.local_triangles.len() != 12 {
        return false;
    }
    if (0..3).any(|k| p.local_bbox_max[k] - p.local_bbox_min[k] <= 0.0) {
        return false;
    }
    if p.pose.rotation.angle() > 1e-9 {
        return false;
    }
    let mut corners = Vec::with_capacity(8);
    for x in [p.local_bbox_min[0], p.local_bbox_max[0]] {
        for y in [p.local_bbox_min[1], p.local_bbox_max[1]] {
            for z in [p.local_bbox_min[2], p.local_bbox_max[2]] {
                corners.push([x, y, z]);
            }
        }
    }
    p.local_triangles.iter().all(|tri| {
        tri.iter()
            .all(|v| corners.iter().any(|c| (0..3).all(|k| (v[k] - c[k]).abs() <= 1e-9)))
    })
}

/// Depth by which the inner AABB is enclosed by the outer AABB (>= 0).
fn containment_margin(outer_min: &[f64; 3], outer_max: &[f64; 3], inner_min: &[f64; 3], inner_max: &[f64; 3]) -> f64 {
    (0..3)
        .map(|k| (inner_min[k] - outer_min[k]).min(outer_max[k] - inner_max[k]))
        .fold(f64::INFINITY, f64::min)
        .max(0.0)
}

/// True when every sampled point of `inner` lies strictly inside the closed mesh
/// `outer`. Samples the AABB centre, the eight AABB corners and up to sixteen
/// mesh vertices spread over the triangle list.
fn mesh_fully_inside(
    inner: &[[Vector3<f64>; 3]],
    outer: &[[Vector3<f64>; 3]],
    inner_min: &[f64; 3],
    inner_max: &[f64; 3],
) -> bool {
    if outer.is_empty() {
        return false;
    }
    let mut samples: Vec<Vector3<f64>> = Vec::with_capacity(25);
    samples.push(Vector3::new(
        (inner_min[0] + inner_max[0]) * 0.5,
        (inner_min[1] + inner_max[1]) * 0.5,
        (inner_min[2] + inner_max[2]) * 0.5,
    ));
    for x in [inner_min[0], inner_max[0]] {
        for y in [inner_min[1], inner_max[1]] {
            for z in [inner_min[2], inner_max[2]] {
                samples.push(Vector3::new(x, y, z));
            }
        }
    }
    let step = (inner.len() / 16).max(1);
    for tri in inner.iter().step_by(step).take(16) {
        samples.push(tri[0]);
    }
    samples.iter().all(|p| point_inside_mesh(p, outer))
}

/// Returns a positive depth when one tessellated part is completely swallowed by
/// the other: containment produces no surface piercing at all, so a ray-parity
/// test is the only way to see it.
fn containment_depth(
    ta: &[[Vector3<f64>; 3]],
    tb: &[[Vector3<f64>; 3]],
    a0: &[f64; 3],
    a1: &[f64; 3],
    b0: &[f64; 3],
    b1: &[f64; 3],
) -> Option<f64> {
    if aabb_contains(b0, b1, a0, a1) && mesh_fully_inside(ta, tb, a0, a1) {
        return Some(containment_margin(b0, b1, a0, a1));
    }
    if aabb_contains(a0, a1, b0, b1) && mesh_fully_inside(tb, ta, b0, b1) {
        return Some(containment_margin(a0, a1, b0, b1));
    }
    None
}

fn unit_or(v: Vector3<f64>, fallback: Vector3<f64>) -> Vector3<f64> {
    let n = v.norm();
    if n > 1e-12 {
        v / n
    } else {
        fallback
    }
}

/// Deterministic unit axis perpendicular to `v` (never zero for a unit `v`).
fn perpendicular_axis(v: &Vector3<f64>) -> Vector3<f64> {
    let mut best = Vector3::x();
    let mut best_dot = f64::INFINITY;
    for candidate in [Vector3::x(), Vector3::y(), Vector3::z()] {
        let d = v.dot(&candidate).abs();
        if d < best_dot {
            best_dot = d;
            best = candidate;
        }
    }
    unit_or(v.cross(&best), Vector3::y())
}

/// Shortest-arc rotation taking `from` onto `to`, handling the anti-parallel case
/// that `UnitQuaternion::rotation_between` reports as `None`.
fn rotation_aligning(from: &Vector3<f64>, to: &Vector3<f64>) -> UnitQuaternion<f64> {
    let (f, t) = (unit_or(*from, Vector3::z()), unit_or(*to, Vector3::z()));
    if let Some(q) = UnitQuaternion::rotation_between(&f, &t) {
        return q;
    }
    let axis = Unit::new_normalize(perpendicular_axis(&f));
    UnitQuaternion::from_axis_angle(&axis, std::f64::consts::PI)
}

/// Ray/triangle crossing test (Moeller-Trumbore, both face orientations count).
fn ray_crosses_triangle(origin: &Vector3<f64>, dir: &Vector3<f64>, tri: &[Vector3<f64>; 3]) -> bool {
    let e1 = tri[1] - tri[0];
    let e2 = tri[2] - tri[0];
    let h = dir.cross(&e2);
    let det = e1.dot(&h);
    if det.abs() < 1e-12 {
        return false;
    }
    let inv_det = 1.0 / det;
    let s = origin - tri[0];
    let u = inv_det * s.dot(&h);
    if !(-1e-12..=1.0 + 1e-12).contains(&u) {
        return false;
    }
    let q = s.cross(&e1);
    let v = inv_det * dir.dot(&q);
    if v < -1e-12 || u + v > 1.0 + 1e-12 {
        return false;
    }
    let t = inv_det * e2.dot(&q);
    t > 1e-9
}

/// Parity test: is `point` inside the closed triangle mesh `tris`?
fn point_inside_mesh(point: &Vector3<f64>, tris: &[[Vector3<f64>; 3]]) -> bool {
    let dir = Vector3::new(PARITY_RAY[0], PARITY_RAY[1], PARITY_RAY[2]);
    let mut crossings = 0usize;
    for tri in tris {
        if ray_crosses_triangle(point, &dir, tri) {
            crossings += 1;
        }
    }
    crossings % 2 == 1
}

fn tri_aabb(t: &[Vector3<f64>; 3]) -> ([f64; 3], [f64; 3]) {
    let mut mn = [f64::INFINITY; 3];
    let mut mx = [f64::NEG_INFINITY; 3];
    for p in t {
        for k in 0..3 {
            mn[k] = mn[k].min(p[k]);
            mx[k] = mx[k].max(p[k]);
        }
    }
    (mn, mx)
}

fn seg_strictly_pierces_tri(seg0: Vector3<f64>, seg1: Vector3<f64>, t: &[Vector3<f64>; 3]) -> bool {
    let e1 = t[1] - t[0];
    let e2 = t[2] - t[0];
    let dir = seg1 - seg0;
    let h = dir.cross(&e2);
    let a = e1.dot(&h);
    if a.abs() < 1e-10 {
        return false;
    }
    let f = 1.0 / a;
    let s = seg0 - t[0];
    let u = f * s.dot(&h);
    if u <= 1e-3 || u >= 1.0 - 1e-3 {
        return false;
    }
    let q = s.cross(&e1);
    let v = f * dir.dot(&q);
    if v <= 1e-3 || u + v >= 1.0 - 1e-3 {
        return false;
    }
    let param = f * e2.dot(&q);
    param > 1e-3 && param < 1.0 - 1e-3
}

fn tris_strictly_intersect(a: &[Vector3<f64>; 3], b: &[Vector3<f64>; 3]) -> bool {
    for i in 0..3 {
        if seg_strictly_pierces_tri(a[i], a[(i + 1) % 3], b) || seg_strictly_pierces_tri(b[i], b[(i + 1) % 3], a) {
            return true;
        }
    }
    false
}

fn meshes_strictly_intersect(ta: &[[Vector3<f64>; 3]], tb: &[[Vector3<f64>; 3]]) -> bool {
    let bounds_b: Vec<([f64; 3], [f64; 3])> = tb.iter().map(tri_aabb).collect();
    for a in ta {
        let (a0, a1) = tri_aabb(a);
        for (idx, b) in tb.iter().enumerate() {
            let (b0, b1) = bounds_b[idx];
            if a1[0] < b0[0] - 1e-3
                || a0[0] > b1[0] + 1e-3
                || a1[1] < b0[1] - 1e-3
                || a0[1] > b1[1] + 1e-3
                || a1[2] < b0[2] - 1e-3
                || a0[2] > b1[2] + 1e-3
            {
                continue;
            }
            if tris_strictly_intersect(a, b) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_assembly_mates_concentric_plane_clash_and_bom() {
        let mut asm = AssemblyGraph::default();
        let housing = asm.add_part(AssemblyPartInstance {
            id: 0,
            name: "ValveHousing".into(),
            part_number: "PN-VH-100".into(),
            is_grounded: true,
            pose: Isometry3::identity(),
            local_bbox_min: [0.0, 0.0, 0.0],
            local_bbox_max: [100.0, 80.0, 50.0],
            local_triangles: vec![],
        });
        let shaft = asm.add_part(AssemblyPartInstance {
            id: 1,
            name: "SpoolShaft".into(),
            part_number: "PN-SP-200".into(),
            is_grounded: false,
            pose: Isometry3::new(Vector3::new(10.0, -5.0, 120.0), Vector3::new(0.4, 0.2, 0.0)),
            local_bbox_min: [-10.0, -10.0, 0.0],
            local_bbox_max: [10.0, 10.0, 40.0],
            local_triangles: vec![],
        });
        asm.add_mate(MateConstraint::ConcentricAxes {
            part_a: housing,
            local_origin_a: [50.0, 40.0, 50.0],
            local_axis_a: [0.0, 0.0, 1.0],
            part_b: shaft,
            local_origin_b: [0.0, 0.0, 0.0],
            local_axis_b: [0.0, 0.0, 1.0],
        });
        asm.add_mate(MateConstraint::PlaneMateDistance {
            part_a: housing,
            local_origin_a: [50.0, 40.0, 50.0],
            local_normal_a: [0.0, 0.0, 1.0],
            part_b: shaft,
            local_origin_b: [0.0, 0.0, 0.0],
            local_normal_b: [0.0, 0.0, -1.0],
            distance_mm: 5.0,
        });

        let report = asm.solve_mates(24, 1e-4);
        assert!(report.converged, "residual={}", report.max_residual_mm);
        assert!(report.clashes.is_empty());
        assert_eq!(report.bom.len(), 2);
        let p_shaft = asm.parts[shaft].pose.transform_point(&Point3::origin());
        assert!((p_shaft.x - 50.0).abs() < 1e-3 && (p_shaft.y - 40.0).abs() < 1e-3 && (p_shaft.z - 55.0).abs() < 1e-3);
    }

    fn box_tris(min: [f64; 3], max: [f64; 3]) -> Vec<[[f64; 3]; 3]> {
        let [x0, y0, z0] = min;
        let [x1, y1, z1] = max;
        let v = [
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
            [v[0], v[2], v[1]],
            [v[0], v[3], v[2]],
            [v[4], v[5], v[6]],
            [v[4], v[6], v[7]],
            [v[0], v[1], v[5]],
            [v[0], v[5], v[4]],
            [v[1], v[2], v[6]],
            [v[1], v[6], v[5]],
            [v[2], v[3], v[7]],
            [v[2], v[7], v[6]],
            [v[3], v[0], v[4]],
            [v[3], v[4], v[7]],
        ]
    }

    fn hollow_ring_tris(r_in: f64, r_out: f64, y0: f64, y1: f64, segs: usize) -> Vec<[[f64; 3]; 3]> {
        let mut tris = Vec::new();
        for i in 0..segs {
            let a0 = (i as f64 / segs as f64) * std::f64::consts::TAU;
            let a1 = ((i + 1) as f64 / segs as f64) * std::f64::consts::TAU;
            let (c0, s0, c1, s1) = (a0.cos(), a0.sin(), a1.cos(), a1.sin());
            let o00 = [r_out * c0, y0, r_out * s0];
            let o10 = [r_out * c1, y0, r_out * s1];
            let o01 = [r_out * c0, y1, r_out * s0];
            let o11 = [r_out * c1, y1, r_out * s1];
            let i00 = [r_in * c0, y0, r_in * s0];
            let i10 = [r_in * c1, y0, r_in * s1];
            let i01 = [r_in * c0, y1, r_in * s0];
            let i11 = [r_in * c1, y1, r_in * s1];
            tris.extend_from_slice(&[
                [o00, o10, o11],
                [o00, o11, o01],
                [i10, i00, i01],
                [i10, i01, i11],
                [o00, i00, i10],
                [o00, i10, o10],
                [i01, o01, o11],
                [i01, o11, i11],
            ]);
        }
        tris
    }

    #[test]
    fn test_narrow_phase_mesh_clash_vs_nested_aabb() {
        let mut asm = AssemblyGraph::default();
        asm.add_part(AssemblyPartInstance {
            id: 0,
            name: "OuterTire".into(),
            part_number: "TIRE-01".into(),
            is_grounded: true,
            pose: Isometry3::identity(),
            local_bbox_min: [-340.0, 0.0, -340.0],
            local_bbox_max: [340.0, 240.0, 340.0],
            local_triangles: hollow_ring_tris(240.0, 340.0, 0.0, 240.0, 24),
        });
        asm.add_part(AssemblyPartInstance {
            id: 1,
            name: "InnerBrakeRotor".into(),
            part_number: "ROTOR-01".into(),
            is_grounded: true,
            pose: Isometry3::identity(),
            local_bbox_min: [-190.0, 80.0, -190.0],
            local_bbox_max: [190.0, 120.0, 190.0],
            local_triangles: hollow_ring_tris(60.0, 190.0, 80.0, 120.0, 24),
        });
        // AABBs overlap completely, yet actual rings have 50mm radial clearance -> 0 clashes!
        assert!(asm.detect_world_aabb_clashes().is_empty());

        // Add a truly penetrating caliper bracket overlapping the rotor disc
        asm.add_part(AssemblyPartInstance {
            id: 2,
            name: "InterferingCaliper".into(),
            part_number: "CAL-ERR".into(),
            is_grounded: true,
            pose: Isometry3::identity(),
            local_bbox_min: [140.0, 70.0, -40.0],
            local_bbox_max: [210.0, 130.0, 40.0],
            local_triangles: box_tris([140.0, 70.0, -40.0], [210.0, 130.0, 40.0]),
        });
        let clashes = asm.detect_world_aabb_clashes();
        assert_eq!(clashes.len(), 1);
        assert!(
            (clashes[0].0 == "InnerBrakeRotor" && clashes[0].1 == "InterferingCaliper")
                || (clashes[0].1 == "InnerBrakeRotor" && clashes[0].0 == "InterferingCaliper")
        );
    }
    fn simple_part(
        name: &str,
        grounded: bool,
        translation: [f64; 3],
        bbox_min: [f64; 3],
        bbox_max: [f64; 3],
    ) -> AssemblyPartInstance {
        AssemblyPartInstance {
            id: 0,
            name: name.into(),
            part_number: format!("PN-{name}"),
            is_grounded: grounded,
            pose: Isometry3::translation(translation[0], translation[1], translation[2]),
            local_bbox_min: bbox_min,
            local_bbox_max: bbox_max,
            local_triangles: vec![],
        }
    }

    fn box_part(name: &str, grounded: bool, min: [f64; 3], max: [f64; 3]) -> AssemblyPartInstance {
        AssemblyPartInstance {
            id: 0,
            name: name.into(),
            part_number: format!("PN-{name}"),
            is_grounded: grounded,
            pose: Isometry3::identity(),
            local_bbox_min: min,
            local_bbox_max: max,
            local_triangles: box_tris(min, max),
        }
    }

    #[test]
    fn test_zero_iterations_is_never_converged() {
        let mut asm = AssemblyGraph::default();
        let a = asm.add_part(simple_part("A", true, [0.0; 3], [-5.0; 3], [5.0; 3]));
        let b = asm.add_part(simple_part("B", false, [25.0, 0.0, 0.0], [-5.0; 3], [5.0; 3]));
        asm.add_mate(MateConstraint::CoincidentPoints {
            part_a: a,
            local_pt_a: [0.0; 3],
            part_b: b,
            local_pt_b: [0.0; 3],
        });
        let before = asm.parts[b].pose.translation.vector;
        let report = asm.solve_mates(0, 1e-3);
        assert!(!report.converged, "max_iters == 0 must never report convergence");
        assert_eq!(report.iterations, 0);
        assert!(report.reason.is_some(), "non-convergence needs an explanation");
        assert!(
            report.max_residual_mm > 1.0,
            "initial residual must be reported, got {}",
            report.max_residual_mm
        );
        assert_eq!(report.per_mate_residuals.len(), 1);
        assert!(
            (asm.parts[b].pose.translation.vector - before).norm() < 1e-12,
            "zero iterations must not move any part"
        );
        assert!(report.unsolved_parts.iter().any(|n| n == "B"));
    }

    #[test]
    fn test_coincident_planes_mate_flips_and_flushes() {
        let mut asm = AssemblyGraph::default();
        let base = asm.add_part(simple_part("Base", true, [0.0; 3], [0.0; 3], [40.0, 40.0, 20.0]));
        let mut tilted = Isometry3::translation(5.0, 7.0, 60.0);
        tilted.rotation = UnitQuaternion::from_axis_angle(&Vector3::x_axis(), 0.4);
        let plate = asm.add_part(AssemblyPartInstance {
            id: 0,
            name: "Plate".into(),
            part_number: "PN-PLATE".into(),
            is_grounded: false,
            pose: tilted,
            local_bbox_min: [-20.0, -20.0, -2.0],
            local_bbox_max: [20.0, 20.0, 2.0],
            local_triangles: vec![],
        });
        asm.add_mate(MateConstraint::CoincidentPlanes {
            part_a: base,
            local_origin_a: [20.0, 20.0, 20.0],
            local_normal_a: [0.0, 0.0, 1.0],
            part_b: plate,
            local_origin_b: [0.0; 3],
            local_normal_b: [0.0, 0.0, 1.0],
        });
        let report = asm.solve_mates(40, 1e-6);
        assert!(
            report.converged,
            "reason={:?} residual={}",
            report.reason, report.max_residual_mm
        );
        let na = asm.parts[base].pose.transform_vector(&Vector3::z());
        let nb = asm.parts[plate].pose.transform_vector(&Vector3::z());
        assert!(
            (na.dot(&nb) + 1.0).abs() < 1e-6,
            "normals must be anti-parallel after mating, dot={}",
            na.dot(&nb)
        );
        let ob = asm.parts[plate].pose.transform_point(&Point3::origin());
        assert!((ob.z - 20.0).abs() < 1e-6, "plate must sit on z=20, z={}", ob.z);
        assert_eq!(report.per_mate_residuals.len(), 1);
        assert!(report.per_mate_residuals[0] <= 1e-6);
        // 6 free DOF - 3 constrained DOF (1 translation + 2 rotations)
        assert_eq!(report.dof_remaining, 3);
        assert!(!report.over_constrained);
        assert!(report.unsolved_parts.is_empty());
    }

    #[test]
    fn test_distance_points_mate_hits_target_separation() {
        let mut asm = AssemblyGraph::default();
        let anchor = asm.add_part(simple_part("Anchor", true, [0.0; 3], [-2.0; 3], [2.0; 3]));
        let slider = asm.add_part(simple_part("Slider", false, [10.0, 0.0, 0.0], [-2.0; 3], [2.0; 3]));
        asm.add_mate(MateConstraint::DistancePoints {
            part_a: anchor,
            local_pt_a: [0.0; 3],
            part_b: slider,
            local_pt_b: [0.0; 3],
            distance_mm: 35.0,
        });
        let report = asm.solve_mates(20, 1e-6);
        assert!(report.converged, "residual={}", report.max_residual_mm);
        let d = (asm.parts[slider].pose.translation.vector - asm.parts[anchor].pose.translation.vector).norm();
        assert!((d - 35.0).abs() < 1e-6, "separation={d}");
        assert!(
            asm.parts[anchor].pose.translation.vector.norm() < 1e-12,
            "grounded anchor must not move"
        );
        // 6 free DOF - 1 constrained DOF
        assert_eq!(report.dof_remaining, 5);
    }

    #[test]
    fn test_angle_between_planes_mate_reaches_target() {
        let mut asm = AssemblyGraph::default();
        let base = asm.add_part(simple_part(
            "Base",
            true,
            [0.0; 3],
            [-20.0, -20.0, -2.0],
            [20.0, 20.0, 2.0],
        ));
        let arm = asm.add_part(simple_part(
            "Arm",
            false,
            [0.0; 3],
            [-20.0, -20.0, -2.0],
            [20.0, 20.0, 2.0],
        ));
        asm.add_mate(MateConstraint::AngleBetweenPlanes {
            part_a: base,
            local_normal_a: [0.0, 0.0, 1.0],
            part_b: arm,
            local_normal_b: [0.0, 0.0, 1.0],
            angle_deg: 30.0,
        });
        let report = asm.solve_mates(20, 1e-6);
        assert!(
            report.converged,
            "reason={:?} residual={}",
            report.reason, report.max_residual_mm
        );
        let na = asm.parts[base].pose.transform_vector(&Vector3::z());
        let nb = asm.parts[arm].pose.transform_vector(&Vector3::z());
        let angle_deg = na.dot(&nb).clamp(-1.0, 1.0).acos().to_degrees();
        assert!((angle_deg - 30.0).abs() < 1e-4, "angle={angle_deg}");
        assert!(
            asm.parts[arm].pose.translation.vector.norm() < 1e-9,
            "a pure angular mate must not translate the part"
        );
        assert_eq!(report.dof_remaining, 5);
    }

    #[test]
    fn test_grounded_part_never_moves_and_free_part_takes_full_correction() {
        let mut asm = AssemblyGraph::default();
        let fixed_pose = Isometry3::new(Vector3::new(7.0, -3.0, 2.0), Vector3::new(0.1, 0.2, 0.3));
        let mut grounded = simple_part("Grounded", true, [0.0; 3], [-5.0; 3], [5.0; 3]);
        grounded.pose = fixed_pose;
        let g = asm.add_part(grounded);
        let f = asm.add_part(simple_part("Free", false, [40.0, 10.0, -5.0], [-5.0; 3], [5.0; 3]));
        asm.add_mate(MateConstraint::CoincidentPoints {
            part_a: g,
            local_pt_a: [0.0; 3],
            part_b: f,
            local_pt_b: [0.0; 3],
        });
        let report = asm.solve_mates(30, 1e-9);
        assert!(report.converged, "residual={}", report.max_residual_mm);
        assert_eq!(
            asm.parts[g].pose.translation.vector, fixed_pose.translation.vector,
            "grounded part translation must be untouched"
        );
        assert_eq!(
            asm.parts[g].pose.rotation, fixed_pose.rotation,
            "grounded part rotation must be untouched"
        );
        let anchor = fixed_pose.transform_point(&Point3::origin());
        let free_anchor = asm.parts[f].pose.transform_point(&Point3::origin());
        // The single free part must absorb the entire correction in one pass.
        assert!(
            (free_anchor - anchor).norm() < 1e-12,
            "free part must take the full correction, left={:?}",
            free_anchor - anchor
        );
        // Pass 1 measures the 45 mm error and corrects it; pass 2 measures the
        // corrected state and confirms convergence.
        assert_eq!(report.iterations, 2, "actual loop passes must be reported");
    }

    #[test]
    fn test_two_free_parts_split_correction_and_solve_deterministically() {
        fn build() -> (AssemblyGraph, usize, usize) {
            let mut asm = AssemblyGraph::default();
            let a = asm.add_part(simple_part("A", false, [0.0; 3], [-5.0; 3], [5.0; 3]));
            let b = asm.add_part(simple_part("B", false, [20.0, 0.0, 0.0], [-5.0; 3], [5.0; 3]));
            asm.add_mate(MateConstraint::CoincidentPoints {
                part_a: a,
                local_pt_a: [0.0; 3],
                part_b: b,
                local_pt_b: [0.0; 3],
            });
            (asm, a, b)
        }
        let (mut asm1, a1, b1) = build();
        let (mut asm2, a2, b2) = build();
        let r1 = asm1.solve_mates(30, 1e-9);
        let r2 = asm2.solve_mates(30, 1e-9);
        assert!(r1.converged && r2.converged);
        assert_eq!(r1.iterations, r2.iterations, "iteration count must be reproducible");
        assert_eq!(
            asm1.parts[a1].pose.translation.vector, asm2.parts[a2].pose.translation.vector,
            "solver must be deterministic"
        );
        assert_eq!(
            asm1.parts[b1].pose.translation.vector, asm2.parts[b2].pose.translation.vector,
            "solver must be deterministic"
        );
        let pa = asm1.parts[a1].pose.translation.vector;
        let pb = asm1.parts[b1].pose.translation.vector;
        assert!((pa.x - 10.0).abs() < 1e-9, "50/50 midpoint expected, a={pa:?}");
        assert!((pb.x - 10.0).abs() < 1e-9, "50/50 midpoint expected, b={pb:?}");
        assert!((pa.x - pb.x).abs() < 1e-12);
    }

    #[test]
    fn test_over_constrained_assembly_is_flagged() {
        let mut asm = AssemblyGraph::default();
        let a = asm.add_part(simple_part("A", true, [0.0; 3], [-5.0; 3], [5.0; 3]));
        let b = asm.add_part(simple_part("B", false, [5.0, 0.0, 0.0], [-5.0; 3], [5.0; 3]));
        // 3 + 4 = 7 constrained DOF on a single free part (6 DOF) => over-constrained.
        asm.add_mate(MateConstraint::CoincidentPoints {
            part_a: a,
            local_pt_a: [0.0; 3],
            part_b: b,
            local_pt_b: [0.0; 3],
        });
        for target in [10.0, 40.0, 10.0, 40.0] {
            asm.add_mate(MateConstraint::DistancePoints {
                part_a: a,
                local_pt_a: [0.0; 3],
                part_b: b,
                local_pt_b: [0.0; 3],
                distance_mm: target,
            });
        }
        let report = asm.solve_mates(30, 1e-6);
        assert!(report.over_constrained, "over-constraint must be detected");
        assert!(report.dof_remaining < 0, "dof_remaining={}", report.dof_remaining);
        assert!(!report.converged, "conflicting mates cannot converge");
        let reason = report.reason.expect("reason required");
        assert!(reason.contains("over-constrained"), "reason={reason}");
        assert_eq!(report.per_mate_residuals.len(), 5);
        assert!(report.unsolved_parts.iter().any(|n| n == "B"));
    }

    #[test]
    fn test_containment_without_piercing_is_detected_as_clash() {
        let mut asm = AssemblyGraph::default();
        asm.add_part(box_part("OuterShell", true, [0.0; 3], [100.0; 3]));
        asm.add_part(box_part("InnerCore", true, [40.0; 3], [60.0; 3]));
        let clashes = asm.detect_world_aabb_clashes();
        assert_eq!(
            clashes.len(),
            1,
            "containment produces no triangle piercing and must still be a clash: {clashes:?}"
        );
        let names = [clashes[0].0.as_str(), clashes[0].1.as_str()];
        assert!(names.contains(&"OuterShell") && names.contains(&"InnerCore"));
        assert!(
            (clashes[0].2 - 40.0).abs() < 1e-9,
            "expected 40mm enclosure margin, got {}",
            clashes[0].2
        );
    }

    #[test]
    fn test_coplanar_face_overlap_of_touching_boxes_is_detected() {
        let mut asm = AssemblyGraph::default();
        asm.add_part(box_part("PlateA", true, [0.0; 3], [10.0; 3]));
        asm.add_part(box_part("PlateB", true, [10.0, 0.0, 0.0], [20.0, 10.0, 10.0]));
        let clashes = asm.detect_world_aabb_clashes();
        assert_eq!(
            clashes.len(),
            1,
            "coplanar face overlap on x=10 must be reported: {clashes:?}"
        );
        assert_eq!(clashes[0].2, 0.0, "a coplanar contact has zero penetration depth");
    }

    #[test]
    fn test_genuine_piercing_boxes_are_reported() {
        let mut asm = AssemblyGraph::default();
        asm.add_part(box_part("BoxA", true, [0.0; 3], [10.0; 3]));
        asm.add_part(box_part("BoxB", true, [3.0, 4.0, 5.0], [13.0, 14.0, 15.0]));
        let clashes = asm.detect_world_aabb_clashes();
        assert_eq!(clashes.len(), 1, "piercing boxes must clash: {clashes:?}");
        assert!(clashes[0].2 > 1.0, "piercing depth={}", clashes[0].2);
    }
}
