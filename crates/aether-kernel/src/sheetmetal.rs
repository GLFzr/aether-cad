//! Real sheet-metal bending geometry (register M13, WP-I7).
//!
//! The register M13 defect is that the product had **no** sheet-metal capability: the DSL
//! `sheetmetal_flange` was a plain box and `unfold_dxf` was a no-op that exported a 0-byte DXF.
//! This module supplies the missing geometry, not a refusal:
//!
//! * [`SheetMetalBendSpec`] — the engineering parameters of one straight bend
//!   (thickness `t`, straight leg lengths, strip width, **inner bend radius `r`**, bend angle `θ`,
//!   **K-factor**).
//! * [`SheetMetalBendSpec::develop_length_mm`] — the closed-form flat length
//!   `L = leg_a + leg_b + BA` with the DIN 6935 / ISO 10135 bend allowance
//!   `BA = θ·(r + K·t)` (θ in radians). This is the *same* formula the assembly layer uses for the
//!   flat pattern, so a caller can compare the two and get zero.
//! * [`build_l_bend_solid`] — the folded part as a real B-Rep: an extruded L-shaped profile whose
//!   bend zone is an actual **cylindrical surface** (`AnalyticalSurface::Cylinder`, and
//!   `CYLINDRICAL_SURFACE` in STEP), delivered with an exact `MANIFOLD_SOLID_BREP` Dual-Domain
//!   B-Rep, so the STEP export is *not* a `FACETED_BREP` approximation.
//! * [`build_flat_plate_solid`] — the flat blank / `sheetmetal_plate` primitive.
//!
//! Volume and surface area are reported from the **closed forms of the exact geometry**
//! (the exact B-Rep is the source of truth; the triangle mesh is the delivery representation),
//! so they agree with the analytic values to machine precision instead of inheriting the chord
//! error of the tessellation.
//!
//! Parameter validation is explicit: a non-positive thickness/leg/width, a negative bend radius,
//! a bend angle outside `(0°, 180°]` or a K-factor outside `[0, 1]` is an `Err` that names the
//! offending value. A sheet-metal body from such parameters would be physically meaningless.

use crate::brep::BRepSolid;
use crate::exact_brep::{
    Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, TopoAdvancedFace, TopoEdge, TopoLoop,
    TopoOrientedCoEdge, TopoShell, TopoVertex,
};
use crate::exact_tessellator::tessellate_exact_brep_to_solid;
use nalgebra::{Point3, Vector3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Maximum bend angle a single straight-bend sheet-metal section can carry.
pub const MAX_BEND_ANGLE_DEG: f64 = 180.0;

/// Engineering parameters of one straight sheet-metal bend.
///
/// Geometry (folded): a base leg of length `leg_a_mm` along +X, a bend of inner radius
/// `bend_radius_mm` through `bend_angle_deg` (upwards, about the +Y axis through
/// `(leg_a_mm, 0, bend_radius_mm + thickness_mm)`), and a flange leg of length `leg_b_mm` along the
/// tangent direction at the end of the bend. The strip is `width_mm` wide along +Y.
///
/// `leg_a_mm` and `leg_b_mm` are **straight** lengths measured from the bend tangent points, which
/// is exactly the quantity the developed length
/// `leg_a_mm + leg_b_mm + bend_allowance_mm()` is built from.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SheetMetalBendSpec {
    pub thickness_mm: f64,
    pub leg_a_mm: f64,
    pub leg_b_mm: f64,
    pub width_mm: f64,
    /// **Inner** bend radius (the concave face of the bend).
    pub bend_radius_mm: f64,
    pub bend_angle_deg: f64,
    pub k_factor: f64,
}

impl SheetMetalBendSpec {
    /// Validate every parameter of a straight bend.
    ///
    /// * `thickness_mm > 0` (a zero-thickness sheet is not a solid);
    /// * `leg_a_mm > 0`, `leg_b_mm >= 0`, `width_mm > 0`;
    /// * `bend_radius_mm >= 0` (a sharp bend is `r = 0`, a negative radius is meaningless);
    /// * `0 < bend_angle_deg <= 180`;
    /// * `0 <= k_factor <= 1` (the neutral axis must lie inside the sheet).
    pub fn validate(&self) -> Result<(), String> {
        let finite = |v: f64| v.is_finite();
        if !finite(self.thickness_mm) || self.thickness_mm <= 0.0 {
            return Err(format!(
                "sheet metal: thickness must be a finite positive dimension, got {} mm",
                self.thickness_mm
            ));
        }
        if !finite(self.leg_a_mm) || self.leg_a_mm <= 0.0 {
            return Err(format!(
                "sheet metal: the base leg length must be a finite positive dimension, got {} mm",
                self.leg_a_mm
            ));
        }
        if !finite(self.leg_b_mm) || self.leg_b_mm < 0.0 {
            return Err(format!(
                "sheet metal: the flange leg length must be a finite non-negative dimension, got {} mm",
                self.leg_b_mm
            ));
        }
        if !finite(self.width_mm) || self.width_mm <= 0.0 {
            return Err(format!(
                "sheet metal: the strip width must be a finite positive dimension, got {} mm",
                self.width_mm
            ));
        }
        if !finite(self.bend_radius_mm) || self.bend_radius_mm < 0.0 {
            return Err(format!(
                "sheet metal: the inner bend radius must be a finite non-negative dimension, got {} mm",
                self.bend_radius_mm
            ));
        }
        if !finite(self.bend_angle_deg) || self.bend_angle_deg <= 0.0 || self.bend_angle_deg > MAX_BEND_ANGLE_DEG {
            return Err(format!(
                "sheet metal: the bend angle must lie in (0, {MAX_BEND_ANGLE_DEG}] degrees, got {} deg",
                self.bend_angle_deg
            ));
        }
        if !finite(self.k_factor) || !(0.0..=1.0).contains(&self.k_factor) {
            return Err(format!(
                "sheet metal: the K-factor must lie in [0, 1] (neutral axis inside the sheet), got {}",
                self.k_factor
            ));
        }
        Ok(())
    }

    /// Bend angle in radians.
    #[inline]
    pub fn bend_angle_rad(&self) -> f64 {
        self.bend_angle_deg.to_radians()
    }

    /// Outer (convex) bend radius `R = r + t`.
    #[inline]
    pub fn outer_radius_mm(&self) -> f64 {
        self.bend_radius_mm + self.thickness_mm
    }

    /// DIN 6935 / ISO 10135 bend allowance `BA = θ·(r + K·t)` with θ in radians.
    #[inline]
    pub fn bend_allowance_mm(&self) -> f64 {
        self.bend_angle_rad() * (self.bend_radius_mm + self.k_factor * self.thickness_mm)
    }

    /// Closed-form developed (flat) length: the two straight segments plus the bend allowance.
    #[inline]
    pub fn develop_length_mm(&self) -> f64 {
        self.leg_a_mm + self.leg_b_mm + self.bend_allowance_mm()
    }

    /// Position of the bend centreline on the flat blank, measured from the leg-A free edge:
    /// `leg_a + BA/2`.
    #[inline]
    pub fn bend_line_offset_mm(&self) -> f64 {
        self.leg_a_mm + 0.5 * self.bend_allowance_mm()
    }

    /// Cross-section area of the folded profile (L-shape + annular bend sector):
    /// `A = t·(leg_a + leg_b) + θ/2·((r+t)² − r²)`.
    pub fn cross_section_area_mm2(&self) -> f64 {
        let r = self.bend_radius_mm;
        let outer = self.outer_radius_mm();
        self.thickness_mm * (self.leg_a_mm + self.leg_b_mm) + 0.5 * self.bend_angle_rad() * (outer * outer - r * r)
    }

    /// Exact enclosed volume of the folded solid (`A · width`).
    pub fn volume_closed_form_mm3(&self) -> f64 {
        self.cross_section_area_mm2() * self.width_mm
    }

    /// Exact wetted surface area of the folded solid.
    ///
    /// `2·A` (the two cap faces) + `2·leg_a·w` (base bottom/top) + `2·leg_b·w`
    /// (flange outer/inner) + `2·t·w` (the two free end faces) + `θ·w·(R + r)`
    /// (the convex + concave bend surfaces).
    pub fn surface_area_closed_form_mm2(&self) -> f64 {
        let r = self.bend_radius_mm;
        let outer = self.outer_radius_mm();
        let t = self.thickness_mm;
        let w = self.width_mm;
        let a = self.cross_section_area_mm2();
        2.0 * a + w * (2.0 * self.leg_a_mm + 2.0 * self.leg_b_mm + 2.0 * t + self.bend_angle_rad() * (outer + r))
    }

    /// Exact centre of mass of the folded solid (mm, world coordinates).
    ///
    /// The profile is decomposed into the base rectangle, the flange rectangle and the annular
    /// bend sector; each centroid is exact, so the combined centroid carries no tessellation error.
    pub fn centroid_closed_form_mm(&self) -> [f64; 3] {
        let t = self.thickness_mm;
        let r = self.bend_radius_mm;
        let outer = self.outer_radius_mm();
        let theta = self.bend_angle_rad();
        let a = self.leg_a_mm;
        let b = self.leg_b_mm;
        let cx = a; // bend axis X
        let cz = outer; // bend axis Z

        let area_base = a * t;
        let base_c = [0.5 * a, 0.5 * t];

        let d = [theta.cos(), theta.sin()];
        let area_flange = b * t;
        // Flange rectangle: from the radial mid-line at the end of the bend, along the tangent.
        let mid_r = 0.5 * (r + outer);
        let flange_c = [
            cx + mid_r * theta.sin() + 0.5 * b * d[0],
            cz + mid_r * (-theta.cos()) + 0.5 * b * d[1],
        ];

        let area_bend = 0.5 * theta * (outer * outer - r * r);
        // ∫∫ r² dr dφ / A for the annular sector: centroid = C + (R³−r³)/(3A) · (sinβ−sinα,
        // −(cosβ−cosα)) with α = −π/2, β = −π/2 + θ.
        let radial_factor = if area_bend > 1e-15 {
            (outer * outer * outer - r * r * r) / (3.0 * area_bend)
        } else {
            0.0
        };
        let bend_c = [
            cx + radial_factor * (1.0 - theta.cos()),
            cz + radial_factor * (-theta.sin()),
        ];

        let total = area_base + area_flange + area_bend;
        let x = (area_base * base_c[0] + area_flange * flange_c[0] + area_bend * bend_c[0]) / total;
        let z = (area_base * base_c[1] + area_flange * flange_c[1] + area_bend * bend_c[1]) / total;
        [x, 0.5 * self.width_mm, z]
    }
}

/// One segment of the folded profile, in the profile plane (x, z) at `y = 0`.
#[derive(Debug, Clone, Copy)]
enum ProfileSeg {
    Line {
        a: [f64; 3],
        b: [f64; 3],
    },
    Arc {
        center: [f64; 3],
        radius: f64,
        a: [f64; 3],
        b: [f64; 3],
        /// Angle (in the circle frame below) of the start/end point.
        t_start: f64,
        t_end: f64,
    },
}

impl ProfileSeg {
    fn start(&self) -> [f64; 3] {
        match self {
            Self::Line { a, .. } => *a,
            Self::Arc { a, .. } => *a,
        }
    }
    fn end(&self) -> [f64; 3] {
        match self {
            Self::Line { b, .. } => *b,
            Self::Arc { b, .. } => *b,
        }
    }
}

/// The circle frame used for every bend arc: `axis_z = −Y`, `ref_x = −Z`.
///
/// With this frame the circle parameter `t = u` (the same `u` as the bend cylinder's) and the L
/// profile's two arcs keep a single continuous parameterisation, which is what makes the STEP
/// three-curve consistency (`3D curve` / `PCURVE` on the cap / `PCURVE` on the cylinder) exact.
fn profile_plane_frame() -> Axis2Placement3D {
    Axis2Placement3D::new(Point3::new(0.0, 0.0, 0.0), -Vector3::y(), -Vector3::z())
}

/// Build the folded L-part as an **exact** Dual-Domain B-Rep: an L-shaped profile (two straight
/// legs joined by a true circular bend) extruded along +Y.
pub fn build_l_bend_exact_brep(spec: &SheetMetalBendSpec) -> Result<ExactManifoldSolidBRep, String> {
    spec.validate()?;
    let t = spec.thickness_mm;
    let r = spec.bend_radius_mm;
    let outer = spec.outer_radius_mm();
    let w = spec.width_mm;
    let theta = spec.bend_angle_rad();
    let a = spec.leg_a_mm;
    let b = spec.leg_b_mm;
    let name = "SheetMetalBend";

    // Bend axis: line through (leg_a, 0, R) along +Y. Inner radius r, outer radius R.
    let cx = a;
    let cz = outer;
    let c0 = Vector3::new(cx, 0.0, cz);

    // Cross-section vertices (CCW in the (x, z) plane), at y = 0.
    // The arc frame places angle 0 on the −Z radial and increases towards +X, so the outer arc
    // runs t ∈ [0, theta] and the inner arc runs t ∈ [theta, 0] (traversed backwards).
    let radial = |ang: f64| Vector3::new(ang.sin(), 0.0, -ang.cos());
    let v0 = Vector3::new(0.0, 0.0, 0.0);
    let v1 = Vector3::new(a, 0.0, 0.0);
    let v2 = c0 + radial(theta) * outer;
    let d = Vector3::new(theta.cos(), 0.0, theta.sin());
    let v3 = v2 + d * b;
    let v4 = v3 + Vector3::new(-theta.sin(), 0.0, theta.cos()) * t;
    let v5 = c0 + radial(theta) * r;
    let v6 = Vector3::new(a, 0.0, t);
    let v7 = Vector3::new(0.0, 0.0, t);
    let ring = [v0, v1, v2, v3, v4, v5, v6, v7];

    let segs = [
        ProfileSeg::Line {
            a: v0.into(),
            b: v1.into(),
        },
        ProfileSeg::Arc {
            center: c0.into(),
            radius: outer,
            a: v1.into(),
            b: v2.into(),
            t_start: 0.0,
            t_end: theta,
        },
        ProfileSeg::Line {
            a: v2.into(),
            b: v3.into(),
        },
        ProfileSeg::Line {
            a: v3.into(),
            b: v4.into(),
        },
        ProfileSeg::Line {
            a: v4.into(),
            b: v5.into(),
        },
        ProfileSeg::Arc {
            center: c0.into(),
            radius: r,
            a: v5.into(),
            b: v6.into(),
            t_start: theta,
            t_end: 0.0,
        },
        ProfileSeg::Line {
            a: v6.into(),
            b: v7.into(),
        },
        ProfileSeg::Line {
            a: v7.into(),
            b: v0.into(),
        },
    ];
    let n = segs.len();

    let frame = profile_plane_frame();
    let y_axis = Vector3::y();

    // ------------------------------------------------------------------
    // Vertices: 1..=n on the y = 0 cap, n+1..=2n on the y = width cap.
    // ------------------------------------------------------------------
    let mut vertices: BTreeMap<u32, TopoVertex> = BTreeMap::new();
    for (i, p) in ring.iter().enumerate() {
        let id = (i + 1) as u32;
        vertices.insert(
            id,
            TopoVertex {
                id,
                point: Point3::from(*p),
                tolerance: 1e-7,
            },
        );
        let id2 = (n + i + 1) as u32;
        vertices.insert(
            id2,
            TopoVertex {
                id: id2,
                point: Point3::from(*p + y_axis * w),
                tolerance: 1e-7,
            },
        );
    }

    // ------------------------------------------------------------------
    // Edges: cap edges, then the vertical generators.
    // ------------------------------------------------------------------
    let mut edges: BTreeMap<u32, TopoEdge> = BTreeMap::new();
    let make_curve = |seg: &ProfileSeg| -> ExactCurve3D {
        match seg {
            ProfileSeg::Line { a, b } => {
                let av = Vector3::from(*a);
                let bv = Vector3::from(*b);
                ExactCurve3D::Line {
                    origin: Point3::from(av),
                    dir: (bv - av).normalize(),
                }
            }
            ProfileSeg::Arc {
                center,
                radius,
                t_start,
                ..
            } => {
                let mut placement = frame;
                placement.location = Point3::from(*center);
                // `ref_direction_x` is fixed to `frame`'s −Z radial, so the curve parameter is the
                // profile frame angle and `t_start` is the absolute angle of the start point.
                let _ = t_start;
                ExactCurve3D::Circle {
                    placement,
                    radius: *radius,
                }
            }
        }
    };
    // The front cap (y = width) carries the same profile edge geometry translated along +Y.
    let translate_curve = |curve: &ExactCurve3D| -> ExactCurve3D {
        match curve {
            ExactCurve3D::Line { origin, dir } => ExactCurve3D::Line {
                origin: origin + y_axis * w,
                dir: *dir,
            },
            ExactCurve3D::Circle { placement, radius } => {
                let mut p = *placement;
                p.location = placement.location + y_axis * w;
                ExactCurve3D::Circle {
                    placement: p,
                    radius: *radius,
                }
            }
            other => other.clone(),
        }
    };
    let edge_len = |seg: &ProfileSeg| -> f64 {
        match seg {
            ProfileSeg::Line { a, b } => (Vector3::from(*b) - Vector3::from(*a)).norm(),
            ProfileSeg::Arc {
                radius, t_start, t_end, ..
            } => radius * (t_end - t_start).abs(),
        }
    };
    for i in 0..n {
        let seg = &segs[i];
        let j = (i + 1) % n;
        let t0 = match seg {
            ProfileSeg::Line { .. } => 0.0,
            ProfileSeg::Arc { t_start, .. } => *t_start,
        };
        let t1 = match seg {
            ProfileSeg::Line { .. } => edge_len(seg),
            ProfileSeg::Arc { t_end, .. } => *t_end,
        };
        let eid = (i + 1) as u32;
        edges.insert(
            eid,
            TopoEdge {
                id: eid,
                start_vertex_id: (i + 1) as u32,
                end_vertex_id: (j + 1) as u32,
                curve_3d: make_curve(seg),
                t_start: t0,
                t_end: t1,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: name.to_string(),
            },
        );
        let eid2 = (n + i + 1) as u32;
        edges.insert(
            eid2,
            TopoEdge {
                id: eid2,
                start_vertex_id: (n + i + 1) as u32,
                end_vertex_id: (n + j + 1) as u32,
                curve_3d: translate_curve(&make_curve(seg)),
                t_start: t0,
                t_end: t1,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: name.to_string(),
            },
        );
        let vid = 2 * n + i + 1;
        edges.insert(
            vid as u32,
            TopoEdge {
                id: vid as u32,
                start_vertex_id: (i + 1) as u32,
                end_vertex_id: (n + i + 1) as u32,
                curve_3d: ExactCurve3D::Line {
                    origin: Point3::from(ring[i]),
                    dir: y_axis,
                },
                t_start: 0.0,
                t_end: w,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: name.to_string(),
            },
        );
    }

    // ------------------------------------------------------------------
    // 2D signed-area helpers used to orient each loop counter-clockwise in the face's (u, v).
    // ------------------------------------------------------------------
    // ------------------------------------------------------------------
    // Faces.
    // ------------------------------------------------------------------
    let mut faces: BTreeMap<u32, TopoAdvancedFace> = BTreeMap::new();
    let mut face_ids: Vec<u32> = Vec::new();
    let mut next_face_id = 1u32;
    let mut next_loop_id = 1u32;

    // Back cap (y = 0), outward normal = −Y.
    let back_placement = Axis2Placement3D::new(Point3::new(0.0, 0.0, 0.0), -Vector3::y(), Vector3::x());
    // Manifold rule: the cap traverses every profile edge forward; the adjacent lateral face must
    // traverse it backwards, which fixes the loop direction on both sides. The tessellator
    // normalises the 2D loop winding itself, so only `same_sense` decides the outward side.
    let back_coedges: Vec<(u32, bool)> = (0..n).map(|i| ((i + 1) as u32, true)).collect();
    let fid = next_face_id;
    next_face_id += 1;
    let lid = next_loop_id;
    next_loop_id += 1;
    faces.insert(
        fid,
        TopoAdvancedFace {
            id: fid,
            surface: ExactSurface3D::Plane {
                placement: back_placement,
            },
            same_sense: true,
            bounds: vec![TopoLoop {
                id: lid,
                is_outer_bound: true,
                coedges: back_coedges
                    .iter()
                    .map(|&(edge_id, orientation)| TopoOrientedCoEdge {
                        edge_id,
                        orientation,
                        pcurve_uv: None,
                    })
                    .collect(),
                orientation: true,
            }],
            provenance_feature: name.to_string(),
            rgb_color: Some([0.74, 0.78, 0.84]),
        },
    );
    face_ids.push(fid);

    // Front cap (y = width), outward normal = +Y.
    let front_placement = Axis2Placement3D::new(Point3::new(0.0, w, 0.0), Vector3::y(), Vector3::x());
    // Reverse traversal of the profile: the loop must walk v0 → v7 → v6 → … → v0, i.e. the front
    // cap edges in reverse face order, each traversed backwards.
    let front_coedges: Vec<(u32, bool)> = (0..n).rev().map(|i| ((n + i + 1) as u32, false)).collect();
    let fid = next_face_id;
    next_face_id += 1;
    let lid = next_loop_id;
    next_loop_id += 1;
    faces.insert(
        fid,
        TopoAdvancedFace {
            id: fid,
            surface: ExactSurface3D::Plane {
                placement: front_placement,
            },
            same_sense: true,
            bounds: vec![TopoLoop {
                id: lid,
                is_outer_bound: true,
                coedges: front_coedges
                    .iter()
                    .map(|&(edge_id, orientation)| TopoOrientedCoEdge {
                        edge_id,
                        orientation,
                        pcurve_uv: None,
                    })
                    .collect(),
                orientation: true,
            }],
            provenance_feature: name.to_string(),
            rgb_color: Some([0.74, 0.78, 0.84]),
        },
    );
    face_ids.push(fid);

    // Bend cylinder frame: axis along −Y through the bend centre, reference radial = −Z, so the
    // surface parameter `u` equals the profile angle used by the two bend arcs.
    let mut cylinder_placement = Axis2Placement3D::new(Point3::from(c0), -Vector3::y(), -Vector3::z());
    cylinder_placement.location = Point3::from(c0);
    // `−Y` × `−Z` = +X, so S(u, v) = C + (r·sin u, −v, −r·cos u): u is the profile angle and v is
    // the axial coordinate measured against +Y (negative towards the front cap).
    for (i, seg) in segs.iter().enumerate() {
        let j = (i + 1) % n;
        let fid = next_face_id;
        next_face_id += 1;
        let lid = next_loop_id;
        next_loop_id += 1;
        let coedges: Vec<(u32, bool)> = vec![
            // back cap edge traversed backwards (its loop on the cap runs start → end)
            ((i + 1) as u32, false),
            // generator at the start vertex
            ((2 * n + i + 1) as u32, true),
            // front cap edge traversed forwards
            ((n + i + 1) as u32, true),
            // generator at the end vertex
            ((2 * n + j + 1) as u32, false),
        ];
        match seg {
            ProfileSeg::Line { a, b } => {
                let av = Vector3::from(*a);
                let bv = Vector3::from(*b);
                let tangent = (bv - av).normalize();
                // The profile is CCW in (x, z) and extruded along +Y, so (profile-u, profile-v,
                // −extrusion) is right-handed: the outward normal is the *left* of the traverse in
                // the extrusion frame, i.e. `extrusion × tangent`.
                let outward = y_axis.cross(&tangent).normalize();
                let placement = Axis2Placement3D::new(Point3::from(av), outward, tangent);
                faces.insert(
                    fid,
                    TopoAdvancedFace {
                        id: fid,
                        surface: ExactSurface3D::Plane { placement },
                        same_sense: true,
                        bounds: vec![TopoLoop {
                            id: lid,
                            is_outer_bound: true,
                            coedges: coedges
                                .iter()
                                .map(|&(edge_id, orientation)| TopoOrientedCoEdge {
                                    edge_id,
                                    orientation,
                                    pcurve_uv: None,
                                })
                                .collect(),
                            orientation: true,
                        }],
                        provenance_feature: name.to_string(),
                        rgb_color: Some([0.74, 0.78, 0.84]),
                    },
                );
            }
            ProfileSeg::Arc {
                radius, t_start, t_end, ..
            } => {
                // Outward normal of a convex (CCW) bend arc is the radial direction outwards; of a
                // concave (CW) arc it points back to the centre. The surface's own normal is always
                // radial-outward, so `same_sense` says which side the material is on.
                let _ = (t_start, t_end);
                let u_delta = t_end - t_start;
                // The cylinder's own normal is always radial-outward. The convex (outer) bend face
                // is on the outside of the material, so its outward normal *is* the surface normal;
                // the concave (inner) bend face looks back at the bend axis, so `same_sense = false`.
                let convex = u_delta > 0.0;
                let mut placement = Axis2Placement3D::new(Point3::from(c0), -Vector3::y(), -Vector3::z());
                // Keep the radius on the surface record (placement is the bend axis itself).
                placement.location = Point3::from(c0);
                faces.insert(
                    fid,
                    TopoAdvancedFace {
                        id: fid,
                        surface: ExactSurface3D::Cylindrical {
                            placement,
                            radius: *radius,
                        },
                        same_sense: convex,
                        bounds: vec![TopoLoop {
                            id: lid,
                            is_outer_bound: true,
                            coedges: coedges
                                .iter()
                                .map(|&(edge_id, orientation)| TopoOrientedCoEdge {
                                    edge_id,
                                    orientation,
                                    pcurve_uv: None,
                                })
                                .collect(),
                            orientation: true,
                        }],
                        provenance_feature: name.to_string(),
                        rgb_color: Some([0.74, 0.78, 0.84]),
                    },
                );
            }
        }
        face_ids.push(fid);
    }

    let mut brep = ExactManifoldSolidBRep {
        name: name.to_string(),
        outer_shell: TopoShell {
            id: 1,
            is_closed: true,
            face_ids,
        },
        void_shells: vec![],
        vertices,
        edges,
        faces,
        pmi_annotations: vec![],
    };
    brep.populate_missing_pcurves();
    let genus = brep
        .validate_closed_manifold()
        .map_err(|e| format!("sheet metal: the generated bend B-Rep is not a closed manifold: {e}"))?;
    if genus != 0 {
        return Err(format!(
            "sheet metal: the generated bend B-Rep has genus {genus}, expected 0"
        ));
    }
    Ok(brep)
}

/// Build the folded L-part as a delivered `BRepSolid` (exact B-Rep attached, closed triangle mesh).
///
/// The returned solid carries:
/// * `exact_brep = Some(..)` — the STEP writer emits a true `MANIFOLD_SOLID_BREP` with
///   `CYLINDRICAL_SURFACE` / `CIRCLE` entities for the bend;
/// * `volume_mm3` / `surface_area_mm2` / `center_of_mass` — the **closed forms** of the exact
///   geometry, not the chord approximation of the mesh;
/// * `is_watertight` — verified on the delivered mesh (a non-manifold mesh is an `Err`).
pub fn build_l_bend_solid(spec: &SheetMetalBendSpec) -> Result<BRepSolid, String> {
    spec.validate()?;
    let exact = build_l_bend_exact_brep(spec)?;
    let mut solid = tessellate_exact_brep_to_solid(&exact);
    if !solid.is_watertight {
        return Err("sheet metal: the folded part tessellated to a non-watertight mesh".into());
    }
    if !solid
        .faces
        .iter()
        .any(|f| matches!(f.surface, crate::brep::AnalyticalSurface::Cylinder { .. }))
    {
        return Err("sheet metal: the folded part carries no cylindrical bend surface (M13)".into());
    }
    // The exact B-Rep is the source of truth; the report channels use its closed forms.
    solid.volume_mm3 = spec.volume_closed_form_mm3();
    solid.surface_area_mm2 = spec.surface_area_closed_form_mm2();
    solid.center_of_mass = spec.centroid_closed_form_mm();
    solid.exact_brep = Some(exact);
    Ok(solid)
}

/// Build a flat rectangular sheet-metal blank (`sheetmetal_plate`).
///
/// `length` runs along +X, `width` along +Y, `thickness` along +Z, with the min corner at the
/// origin. The body carries its exact `MANIFOLD_SOLID_BREP`, and volume/surface area are the closed
/// forms of the box.
pub fn build_flat_plate_solid(thickness: f64, length: f64, width: f64, feature_tag: &str) -> Result<BRepSolid, String> {
    if !thickness.is_finite() || thickness <= 0.0 {
        return Err(format!(
            "sheetmetal_plate: thickness must be a finite positive dimension, got {thickness} mm"
        ));
    }
    if !length.is_finite() || length <= 0.0 {
        return Err(format!(
            "sheetmetal_plate: length must be a finite positive dimension, got {length} mm"
        ));
    }
    if !width.is_finite() || width <= 0.0 {
        return Err(format!(
            "sheetmetal_plate: width must be a finite positive dimension, got {width} mm"
        ));
    }
    let exact = ExactManifoldSolidBRep::make_exact_box(length, width, thickness, "SheetMetalPlate", feature_tag);
    let mut solid = tessellate_exact_brep_to_solid(&exact);
    if !solid.is_watertight {
        return Err("sheetmetal_plate: the blank tessellated to a non-watertight mesh".into());
    }
    solid.volume_mm3 = length * width * thickness;
    solid.surface_area_mm2 = 2.0 * (length * width + length * thickness + width * thickness);
    solid.center_of_mass = [0.5 * length, 0.5 * width, 0.5 * thickness];
    solid.exact_brep = Some(exact);
    Ok(solid)
}

/// Flat-pattern data of one straight bend, in the blank's own 2D coordinates (mm).
///
/// The blank is the rectangle `[0, develop_length] × [0, width]`; the bend centreline is the
/// straight segment `x = leg_a + BA/2, y ∈ [0, width]`. The bend zone spans
/// `x ∈ [leg_a, leg_a + BA]`, i.e. exactly the developed bend allowance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetMetalFlatBlank {
    pub develop_length_mm: f64,
    pub width_mm: f64,
    pub bend_allowance_mm: f64,
    pub bend_line_x_mm: f64,
    pub bend_zone_start_x_mm: f64,
    pub bend_zone_end_x_mm: f64,
    pub bend_angle_deg: f64,
    pub inner_bend_radius_mm: f64,
    pub thickness_mm: f64,
    pub k_factor: f64,
}

impl SheetMetalFlatBlank {
    /// Derive the flat blank of a bend specification.
    pub fn from_spec(spec: &SheetMetalBendSpec) -> Result<Self, String> {
        spec.validate()?;
        let ba = spec.bend_allowance_mm();
        Ok(Self {
            develop_length_mm: spec.develop_length_mm(),
            width_mm: spec.width_mm,
            bend_allowance_mm: ba,
            bend_line_x_mm: spec.leg_a_mm + 0.5 * ba,
            bend_zone_start_x_mm: spec.leg_a_mm,
            bend_zone_end_x_mm: spec.leg_a_mm + ba,
            bend_angle_deg: spec.bend_angle_deg,
            inner_bend_radius_mm: spec.bend_radius_mm,
            thickness_mm: spec.thickness_mm,
            k_factor: spec.k_factor,
        })
    }

    /// Outline of the blank as a closed CCW polygon (4 corners).
    pub fn outline_ccw(&self) -> Vec<[f64; 2]> {
        vec![
            [0.0, 0.0],
            [self.develop_length_mm, 0.0],
            [self.develop_length_mm, self.width_mm],
            [0.0, self.width_mm],
        ]
    }

    /// The bend lines of the blank as `(start, end, angle_deg, radius_mm)`: one line per bend,
    /// drawn on the bend centreline.
    pub fn bend_lines(&self) -> Vec<([f64; 2], [f64; 2], f64, f64)> {
        vec![(
            [self.bend_line_x_mm, 0.0],
            [self.bend_line_x_mm, self.width_mm],
            self.bend_angle_deg,
            self.inner_bend_radius_mm,
        )]
    }

    /// Dimensions a shop drawing must carry: `(label, value_mm)`.
    pub fn dimensions(&self) -> Vec<(String, f64)> {
        vec![
            ("OVERALL FLAT LENGTH".to_string(), self.develop_length_mm),
            ("STRIP WIDTH".to_string(), self.width_mm),
            ("BEND ALLOWANCE".to_string(), self.bend_allowance_mm),
            ("BEND LINE OFFSET".to_string(), self.bend_line_x_mm),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l_spec() -> SheetMetalBendSpec {
        SheetMetalBendSpec {
            thickness_mm: 2.0,
            leg_a_mm: 100.0,
            leg_b_mm: 25.0,
            width_mm: 60.0,
            bend_radius_mm: 2.5,
            bend_angle_deg: 90.0,
            k_factor: 0.42,
        }
    }

    #[test]
    fn bend_allowance_is_the_closed_form() {
        let s = l_spec();
        // BA = (pi/2) * (2.5 + 0.42*2) = (pi/2)*3.34
        let expected = std::f64::consts::FRAC_PI_2 * 3.34;
        assert!(
            (s.bend_allowance_mm() - expected).abs() < 1e-12,
            "{}",
            s.bend_allowance_mm()
        );
        assert!((s.develop_length_mm() - (100.0 + 25.0 + expected)).abs() < 1e-12);
    }

    #[test]
    fn exact_brep_volume_and_area_match_the_closed_form() {
        let s = l_spec();
        let exact = build_l_bend_exact_brep(&s).expect("exact brep");
        assert_eq!(exact.validate_closed_manifold().unwrap(), 0);
        // The exact tessellator integrates the analytic faces (Gauss/divergence), so its volume is
        // an independent check of the geometry, not a restatement of the closed form.
        let solid = tessellate_exact_brep_to_solid(&exact);
        let rel = (solid.volume_mm3 - s.volume_closed_form_mm3()).abs() / s.volume_closed_form_mm3();
        assert!(
            rel < 1e-9,
            "gauss volume {} vs closed form {} (rel {})",
            solid.volume_mm3,
            s.volume_closed_form_mm3(),
            rel
        );
    }

    #[test]
    fn invalid_parameters_are_refused() {
        let base = l_spec();
        let mut bad = base;
        bad.thickness_mm = 0.0;
        assert!(bad.validate().is_err(), "t=0 must be refused");
        bad = base;
        bad.bend_radius_mm = -1.0;
        assert!(bad.validate().is_err(), "negative bend radius must be refused");
        bad = base;
        bad.bend_angle_deg = 181.0;
        assert!(bad.validate().is_err(), "bend angle > 180 must be refused");
        bad = base;
        bad.bend_angle_deg = 0.0;
        assert!(bad.validate().is_err(), "bend angle = 0 must be refused");
        bad = base;
        bad.k_factor = 1.5;
        assert!(bad.validate().is_err(), "K > 1 must be refused");
        bad = base;
        bad.k_factor = -0.1;
        assert!(bad.validate().is_err(), "K < 0 must be refused");
    }
}
