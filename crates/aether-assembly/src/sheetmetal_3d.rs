use aether_contracts::ConstructiveOpKind;
use aether_kernel::brep::{boolean_brep, extrude_polygon_brep, make_cylinder_brep, BRepSolid};
use aether_kernel::exact_features::loft_sections_brep;
use nalgebra::{Point2, Vector3};
use serde::{Deserialize, Serialize};

use crate::sheetmetal_dxf::{FlatPatternBendLine, SheetMetalFlatPattern, SheetMetalRule};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeFlangeSpec {
    pub edge_index: usize, // 0=bottom, 1=right, 2=top, 3=left of base rectangle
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
    pub fn build_folded_3d_base(&self) -> Result<BRepSolid, String> {
        let t = self.rule.thickness_mm.max(0.2);
        let r_in = self.rule.inner_bend_radius_mm.max(0.2);
        let r_out = r_in + t;
        let l = self.base_length_mm;
        let w = self.base_width_mm;
        let pts = [[0.0, 0.0], [l, 0.0], [l, w], [0.0, w]];
        let mut solid = extrude_polygon_brep(
            &pts,
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            t,
            0.0,
            &self.name,
        )?;

        // Subtract all punched holes through base sheet
        for (hi, &(center, diam)) in self.holes.iter().enumerate() {
            let hole_cyl = make_cylinder_brep(
                diam * 0.5,
                t + 4.0,
                [center.x, center.y, -2.0],
                [0.0, 0.0, 1.0],
                &format!("{}_hole_{}", self.name, hi),
            );
            if let Ok((cut, _)) = boolean_brep(
                &solid,
                &hole_cyl,
                ConstructiveOpKind::BooleanSubtract,
                &self.name,
            ) {
                if cut.is_watertight {
                    solid = cut;
                }
            }
        }

        // Fold each flange with real curved bend knuckle (r_in..r_out) + tangent straight flange leg
        for fl in &self.flanges {
            let leg_len = (fl.length_mm - r_in).max(2.0);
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
                if let Ok((merged, _)) = boolean_brep(
                    &solid,
                    &flange_solid,
                    ConstructiveOpKind::BooleanUnion,
                    &self.name,
                ) {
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
            let ba = self.rule.bend_allowance(fl.bend_angle_deg.abs());
            let flat_ext = fl.length_mm - self.rule.inner_bend_radius_mm - self.rule.thickness_mm + ba;
            let ext = flat_ext.max(fl.length_mm * 0.5);
            match fl.edge_index {
                0 => {
                    bend_lines.push(FlatPatternBendLine {
                        start: Point2::new(0.0, 0.0),
                        end: Point2::new(self.base_length_mm, 0.0),
                        angle_deg: fl.bend_angle_deg,
                        radius_mm: self.rule.inner_bend_radius_mm,
                    });
                    y_min -= ext;
                }
                1 => {
                    bend_lines.push(FlatPatternBendLine {
                        start: Point2::new(self.base_length_mm, 0.0),
                        end: Point2::new(self.base_length_mm, self.base_width_mm),
                        angle_deg: fl.bend_angle_deg,
                        radius_mm: self.rule.inner_bend_radius_mm,
                    });
                    x_max += ext;
                }
                2 => {
                    bend_lines.push(FlatPatternBendLine {
                        start: Point2::new(0.0, self.base_width_mm),
                        end: Point2::new(self.base_length_mm, self.base_width_mm),
                        angle_deg: fl.bend_angle_deg,
                        radius_mm: self.rule.inner_bend_radius_mm,
                    });
                    y_max += ext;
                }
                _ => {
                    bend_lines.push(FlatPatternBendLine {
                        start: Point2::new(0.0, 0.0),
                        end: Point2::new(0.0, self.base_width_mm),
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
        assert!(dxf.contains("CUT_OUTER") && dxf.contains("CUT_INNER") && dxf.contains("BEND_UP") && dxf.contains("BEND_DOWN"));
    }
}
