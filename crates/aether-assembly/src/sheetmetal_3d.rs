use aether_contracts::ConstructiveOpKind;
use aether_kernel::brep::{boolean_brep, extrude_polygon_brep, make_cylinder_brep, BRepSolid};
use aether_kernel::exact_features::{loft_sections_brep, transform_brep_solid};
use aether_kernel::sheetmetal::{build_l_bend_solid, SheetMetalBendSpec};
use nalgebra::{Isometry3, Matrix3, Point2, Point3, Rotation3, Translation3, UnitQuaternion, Vector3};
use serde::{Deserialize, Serialize};

use crate::sheetmetal_dxf::{FlatPatternBendLine, SheetMetalFlatPattern, SheetMetalRule};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeFlangeSpec {
    pub edge_index: usize, // 0=bottom, 1=right, 2=top, 3=left of base rectangle
    /// **Straight** flange leg length, measured from the bend tangent point to the flange tip.
    ///
    /// This is the quantity the flat pattern develops: the blank extension beyond the base edge is
    /// `length_mm + BA`. (Before WP-I7 this field was read as a length that *included* the bend,
    /// which made the developed length short by `r + t`.)
    pub length_mm: f64,
    pub bend_angle_deg: f64, // +90 up, -90 down, or arbitrary acute/obtuse bend angle
}

/// 3D Folded Sheet Metal Part (`BaseFlange` + cylindrical bend knuckles + angled `EdgeFlange`s + laser holes)
/// capable of both watertight 3D B-Rep generation AND automatic DIN 6935 K-factor 2D unfolding to DXF!
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SheetMetal3DPart {
    pub name: String,
    pub base_length_mm: f64,
    pub base_width_mm: f64,
    pub rule: SheetMetalRule,
    pub flanges: Vec<EdgeFlangeSpec>,
    pub holes: Vec<(Point2<f64>, f64)>,
}

impl SheetMetal3DPart {
    /// Build the folded part as a real exact B-Rep when it is a **single straight bend** (one edge
    /// flange, no holes).
    ///
    /// Returns `Ok(None)` for compound parts (multiple flanges and/or holes), which keep the
    /// historical lofted construction; those are not silently upgraded to a wrong exact body.
    ///
    /// The single-bend path produces the true sheet-metal geometry: a straight base leg, a bent
    /// flange leg, and a **cylindrical** bend zone with inner radius `r` and thickness `t`, exported
    /// as a true STEP `MANIFOLD_SOLID_BREP`. Volume / surface area / centroid come from the closed
    /// forms of the exact geometry (WP-I7).
    pub fn build_exact_single_bend(&self) -> Result<Option<BRepSolid>, String> {
        if self.flanges.len() != 1 || !self.holes.is_empty() {
            return Ok(None);
        }
        self.rule.validate()?;
        let fl = &self.flanges[0];
        let angle_abs = fl.bend_angle_deg.abs();
        if !fl.bend_angle_deg.is_finite() || angle_abs <= 0.0 || angle_abs > 180.0 {
            return Ok(None);
        }
        if !fl.length_mm.is_finite() || fl.length_mm <= 1e-9 {
            return Ok(None);
        }
        if !(0..=3).contains(&fl.edge_index) {
            return Ok(None);
        }
        let (leg_a, strip_width) = match fl.edge_index {
            0 | 2 => (self.base_width_mm, self.base_length_mm),
            _ => (self.base_length_mm, self.base_width_mm),
        };
        if !(leg_a > 0.0) || !(strip_width > 0.0) {
            return Ok(None);
        }
        let spec = SheetMetalBendSpec {
            thickness_mm: self.rule.thickness_mm,
            leg_a_mm: leg_a,
            leg_b_mm: fl.length_mm,
            width_mm: strip_width,
            bend_radius_mm: self.rule.inner_bend_radius_mm,
            bend_angle_deg: angle_abs,
            k_factor: self.rule.k_factor,
        };
        spec.validate()?;
        let kernel_solid = build_l_bend_solid(&spec)?;

        // Kernel frame: base leg along +X (free edge at X = 0), strip width along +Y, bend up +Z.
        // Map that frame into the base rectangle: `x_img` points from the base's free edge towards
        // the flange, `y_img` runs along the flange edge, `z_img` is up.
        let (x_img, y_img, origin) = match fl.edge_index {
            0 | 2 => (
                Vector3::y(),
                -Vector3::x(),
                Vector3::new(self.base_length_mm, 0.0, 0.0),
            ),
            1 => (Vector3::x(), Vector3::y(), Vector3::zeros()),
            _ => (
                -Vector3::x(),
                -Vector3::y(),
                Vector3::new(self.base_length_mm, self.base_width_mm, 0.0),
            ),
        };
        let z_img = Vector3::z();
        let rot = Rotation3::from_matrix_unchecked(Matrix3::from_columns(&[x_img, y_img, z_img]));
        let place = Isometry3::from_parts(Translation3::from(origin), UnitQuaternion::from_rotation_matrix(&rot));

        // A negative bend angle folds the flange downwards: rotate 180° about the kernel X axis
        // first (a proper rotation, so the exact surface/pcurve frames stay right-handed) and shift
        // the strip back onto +Y.
        let flip = Isometry3::from_parts(
            Translation3::new(0.0, strip_width, 0.0),
            UnitQuaternion::from_rotation_matrix(&Rotation3::from_axis_angle(
                &Vector3::x_axis(),
                std::f64::consts::PI,
            )),
        );
        let iso = if fl.bend_angle_deg >= 0.0 { place } else { place * flip };

        let mut solid = transform_brep_solid(&kernel_solid, &iso, &self.name);
        // Rigid transforms preserve the exact closed forms; re-state them so no mesh-derived number
        // survives into the delivery channels.
        solid.volume_mm3 = spec.volume_closed_form_mm3();
        solid.surface_area_mm2 = spec.surface_area_closed_form_mm2();
        let centroid = Point3::from(spec.centroid_closed_form_mm());
        let c = iso.transform_point(&centroid);
        solid.center_of_mass = [c.x, c.y, c.z];
        Ok(Some(solid))
    }

    pub fn build_folded_3d_base(&self) -> Result<BRepSolid, String> {
        if let Some(exact) = self.build_exact_single_bend()? {
            return Ok(exact);
        }
        let t = self.rule.thickness_mm.max(0.2);
        let r_in = self.rule.inner_bend_radius_mm.max(0.2);
        let r_out = r_in + t;
        let l = self.base_length_mm;
        let w = self.base_width_mm;
        let pts = [[0.0, 0.0], [l, 0.0], [l, w], [0.0, w]];
        let mut solid = extrude_polygon_brep(&pts, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], t, 0.0, &self.name)?;

        // Subtract all punched holes through base sheet
        for (hi, &(center, diam)) in self.holes.iter().enumerate() {
            let hole_cyl = make_cylinder_brep(
                diam * 0.5,
                t + 4.0,
                [center.x, center.y, -2.0],
                [0.0, 0.0, 1.0],
                &format!("{}_hole_{}", self.name, hi),
            );
            if let Ok((cut, _)) = boolean_brep(&solid, &hole_cyl, ConstructiveOpKind::BooleanSubtract, &self.name) {
                if cut.is_watertight {
                    solid = cut;
                }
            }
        }

        // Fold each flange with real curved bend knuckle (r_in..r_out) + tangent straight flange leg
        for fl in &self.flanges {
            // WP-I7: `length_mm` is the straight leg measured from the bend tangent point.
            let leg_len = fl.length_mm.max(0.1);
            let ang_abs = fl.bend_angle_deg.abs().clamp(5.0, 165.0);
            let up = fl.bend_angle_deg >= 0.0;
            let rad_max = ang_abs.to_radians();

            // Define edge coordinate frame: p0 on edge start, e_dir along edge, out_dir outward in XY, up_z
            let (p0, e_dir, e_len, out_dir) = match fl.edge_index {
                0 => (Vector3::new(0.0, 0.0, 0.0), Vector3::x(), l, -Vector3::y()),
                1 => (Vector3::new(l, 0.0, 0.0), Vector3::y(), w, Vector3::x()),
                2 => (Vector3::new(l, w, 0.0), -Vector3::x(), l, Vector3::y()),
                _ => (Vector3::new(0.0, w, 0.0), -Vector3::y(), w, -Vector3::x()),
            };
            let up_dir = if up { Vector3::z() } else { -Vector3::z() };
            // Bend center lies above (or below) base edge at p0 + up_dir * (if up { t + r_in } else { -r_in })
            let z_center = if up { t + r_in } else { -r_in };
            let bend_origin = Vector3::new(p0.x, p0.y, z_center);

            // Build 4-corner bend knuckle cross-section swept across [0..rad_max] plus straight leg extension!
            let n_arc = 7usize;
            let mut sweep_sections: Vec<Vec<[f64; 3]>> = Vec::with_capacity(n_arc + 2);
            // Slightly overlap -0.1mm back into base edge for watertight BooleanUnion
            for k in 0..=n_arc {
                let th = if k == 0 {
                    -0.02
                } else {
                    rad_max * ((k as f64) / (n_arc as f64))
                };
                // Cross-section radial vectors at bend angle `th` (th=0 points -up_dir -> Z=0..t!)
                let r_hat = -up_dir * th.cos() + out_dir * th.sin();
                let q0 = bend_origin + r_hat * r_in;
                let q1 = bend_origin + r_hat * r_out;
                let q2 = q1 + e_dir * e_len;
                let q3 = q0 + e_dir * e_len;
                sweep_sections.push(vec![
                    [q0.x, q0.y, q0.z],
                    [q1.x, q1.y, q1.z],
                    [q2.x, q2.y, q2.z],
                    [q3.x, q3.y, q3.z],
                ]);
            }
            // Straight leg tip at th = rad_max along tangent t_hat = d(r_hat)/dth
            let r_end = -up_dir * rad_max.cos() + out_dir * rad_max.sin();
            let t_end = up_dir * rad_max.sin() + out_dir * rad_max.cos();
            let tip0 = bend_origin + r_end * r_in + t_end * leg_len;
            let tip1 = bend_origin + r_end * r_out + t_end * leg_len;
            let tip2 = tip1 + e_dir * e_len;
            let tip3 = tip0 + e_dir * e_len;
            sweep_sections.push(vec![
                [tip0.x, tip0.y, tip0.z],
                [tip1.x, tip1.y, tip1.z],
                [tip2.x, tip2.y, tip2.z],
                [tip3.x, tip3.y, tip3.z],
            ]);

            if let Ok(flange_solid) =
                loft_sections_brep(&sweep_sections, &format!("{}_flange_{}", self.name, fl.edge_index))
            {
                if let Ok((merged, _)) =
                    boolean_brep(&solid, &flange_solid, ConstructiveOpKind::BooleanUnion, &self.name)
                {
                    if merged.is_watertight {
                        solid = merged;
                    }
                }
            }
        }
        Ok(solid)
    }

    /// Automatically unfold all bends using DIN 6935 / ISO Bend Allowance (`BA`)
    /// into a ready-to-cut `SheetMetalFlatPattern`.
    pub fn unfold_to_flat_pattern(&self) -> SheetMetalFlatPattern {
        let mut x_min = 0.0;
        let mut x_max = self.base_length_mm;
        let mut y_min = 0.0;
        let mut y_max = self.base_width_mm;
        let mut bend_lines = Vec::new();

        for fl in &self.flanges {
            // WP-I7 developed length: the blank extension beyond the base edge is the straight
            // flange leg plus the bend allowance, `ext = leg + BA`. (The old formula subtracted
            // `r + t` from the leg and then added BA, which shortens the blank by exactly the
            // material that the bend consumes - the register M13 "unfold is wrong" defect.)
            let ba = self.rule.bend_allowance(fl.bend_angle_deg.abs());
            let ext = fl.length_mm + ba;
            // The bend zone spans `BA` from the base edge; its centreline (the shop bend line) is
            // at half the allowance.
            let half = 0.5 * ba;
            match fl.edge_index {
                0 => {
                    bend_lines.push(FlatPatternBendLine {
                        start: Point2::new(0.0, -half),
                        end: Point2::new(self.base_length_mm, -half),
                        angle_deg: fl.bend_angle_deg,
                        radius_mm: self.rule.inner_bend_radius_mm,
                    });
                    y_min -= ext;
                }
                1 => {
                    bend_lines.push(FlatPatternBendLine {
                        start: Point2::new(self.base_length_mm + half, 0.0),
                        end: Point2::new(self.base_length_mm + half, self.base_width_mm),
                        angle_deg: fl.bend_angle_deg,
                        radius_mm: self.rule.inner_bend_radius_mm,
                    });
                    x_max += ext;
                }
                2 => {
                    bend_lines.push(FlatPatternBendLine {
                        start: Point2::new(0.0, self.base_width_mm + half),
                        end: Point2::new(self.base_length_mm, self.base_width_mm + half),
                        angle_deg: fl.bend_angle_deg,
                        radius_mm: self.rule.inner_bend_radius_mm,
                    });
                    y_max += ext;
                }
                _ => {
                    bend_lines.push(FlatPatternBendLine {
                        start: Point2::new(-half, 0.0),
                        end: Point2::new(-half, self.base_width_mm),
                        angle_deg: fl.bend_angle_deg,
                        radius_mm: self.rule.inner_bend_radius_mm,
                    });
                    x_min -= ext;
                }
            }
        }

        SheetMetalFlatPattern {
            part_name: self.name.clone(),
            rule: self.rule,
            outer_contour_ccw: vec![
                Point2::new(x_min, y_min),
                Point2::new(x_max, y_min),
                Point2::new(x_max, y_max),
                Point2::new(x_min, y_max),
            ],
            inner_cutouts_cw: vec![],
            inner_circles: self.holes.clone(),
            bend_lines,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sheetmetal_3d_bend_unfold_and_dxf() {
        let part = SheetMetal3DPart {
            name: "AvionicsBracket".into(),
            base_length_mm: 100.0,
            base_width_mm: 60.0,
            rule: SheetMetalRule {
                thickness_mm: 2.0,
                inner_bend_radius_mm: 2.5,
                k_factor: 0.42,
                relief_width_mm: 2.0,
                relief_depth_mm: 3.0,
            },
            flanges: vec![
                EdgeFlangeSpec {
                    edge_index: 0,
                    length_mm: 25.0,
                    bend_angle_deg: 90.0,
                },
                EdgeFlangeSpec {
                    edge_index: 1,
                    length_mm: 20.0,
                    bend_angle_deg: -90.0,
                },
            ],
            holes: vec![(Point2::new(50.0, 30.0), 6.0)],
        };
        let solid = part.build_folded_3d_base().unwrap();
        assert!(solid.is_watertight);
        let flat = part.unfold_to_flat_pattern();
        assert_eq!(flat.bend_lines.len(), 2);
        let dxf = flat.export_to_laser_dxf();
        assert!(
            dxf.contains("CUT_OUTER")
                && dxf.contains("CUT_INNER")
                && dxf.contains("BEND_UP")
                && dxf.contains("BEND_DOWN")
        );
    }
}
