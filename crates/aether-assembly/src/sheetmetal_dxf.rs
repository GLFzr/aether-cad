use nalgebra::Point2;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SheetMetalRule {
    pub thickness_mm: f64,
    pub inner_bend_radius_mm: f64,
    pub k_factor: f64,
    pub relief_width_mm: f64,
    pub relief_depth_mm: f64,
}

impl SheetMetalRule {
    /// Bend Allowance (BA) = (pi * angle / 180) * (R_i + K * T)
    pub fn bend_allowance(&self, bend_angle_deg: f64) -> f64 {
        let rad = bend_angle_deg.to_radians();
        rad * (self.inner_bend_radius_mm + self.k_factor * self.thickness_mm)
    }

    /// Bend Deduction (BD) = 2 * (R_i + T) * tan(angle / 2) - BA
    pub fn bend_deduction(&self, bend_angle_deg: f64) -> f64 {
        let half_rad = (bend_angle_deg * 0.5).to_radians();
        let ossb = (self.inner_bend_radius_mm + self.thickness_mm) * half_rad.tan();
        2.0 * ossb - self.bend_allowance(bend_angle_deg)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlatPatternBendLine {
    pub start: Point2<f64>,
    pub end: Point2<f64>,
    pub angle_deg: f64,
    pub radius_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SheetMetalFlatPattern {
    pub part_name: String,
    pub rule: SheetMetalRule,
    pub outer_contour_ccw: Vec<Point2<f64>>,
    pub inner_cutouts_cw: Vec<Vec<Point2<f64>>>,
    pub inner_circles: Vec<(Point2<f64>, f64)>,
    pub bend_lines: Vec<FlatPatternBendLine>,
}

impl SheetMetalFlatPattern {
    /// Export flat pattern to industrial laser-cutter AutoCAD DXF R2018 (AC1027).
    pub fn export_to_laser_dxf(&self) -> String {
        let mut dxf = String::with_capacity(16384);
        write!(
            dxf,
            "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1027\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n"
        )
        .unwrap();

        write!(
            dxf,
            "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n4\n\
             0\nLAYER\n2\nCUT_OUTER\n70\n0\n62\n7\n6\nCONTINUOUS\n\
             0\nLAYER\n2\nCUT_INNER\n70\n0\n62\n3\n6\nCONTINUOUS\n\
             0\nLAYER\n2\nBEND_UP\n70\n0\n62\n2\n6\nDASHED\n\
             0\nLAYER\n2\nBEND_DOWN\n70\n0\n62\n4\n6\nDASHED\n\
             0\nENDTAB\n0\nENDSEC\n"
        )
        .unwrap();

        write!(dxf, "0\nSECTION\n2\nENTITIES\n").unwrap();

        let n_outer = self.outer_contour_ccw.len();
        for i in 0..n_outer {
            let p1 = self.outer_contour_ccw[i];
            let p2 = self.outer_contour_ccw[(i + 1) % n_outer];
            Self::write_dxf_line(&mut dxf, "CUT_OUTER", p1, p2);
        }

        for cutout in &self.inner_cutouts_cw {
            let m = cutout.len();
            for i in 0..m {
                Self::write_dxf_line(&mut dxf, "CUT_INNER", cutout[i], cutout[(i + 1) % m]);
            }
        }

        for &(center, radius) in &self.inner_circles {
            write!(
                dxf,
                "0\nCIRCLE\n8\nCUT_INNER\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n40\n{:.6}\n",
                center.x, center.y, radius
            )
            .unwrap();
        }

        for bl in &self.bend_lines {
            let layer = if bl.angle_deg >= 0.0 {
                "BEND_UP"
            } else {
                "BEND_DOWN"
            };
            Self::write_dxf_line(&mut dxf, layer, bl.start, bl.end);
            let mid = Point2::new((bl.start.x + bl.end.x) * 0.5, (bl.start.y + bl.end.y) * 0.5);
            let dir_tag = if bl.angle_deg >= 0.0 { "UP" } else { "DOWN" };
            write!(
                dxf,
                "0\nTEXT\n8\n{}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n40\n2.5\n1\nBEND {} {:.1} DEG R{:.1}\n",
                layer,
                mid.x,
                mid.y + 1.5,
                dir_tag,
                bl.angle_deg.abs(),
                bl.radius_mm
            )
            .unwrap();
        }

        write!(dxf, "0\nENDSEC\n0\nEOF\n").unwrap();
        dxf
    }

    fn write_dxf_line(out: &mut String, layer: &str, p1: Point2<f64>, p2: Point2<f64>) {
        write!(
            out,
            "0\nLINE\n8\n{}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n11\n{:.6}\n21\n{:.6}\n31\n0.0\n",
            layer, p1.x, p1.y, p2.x, p2.y
        )
        .unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sheetmetal_unfold_and_dxf() {
        let rule = SheetMetalRule {
            thickness_mm: 2.0,
            inner_bend_radius_mm: 2.0,
            k_factor: 0.44,
            relief_width_mm: 2.0,
            relief_depth_mm: 4.0,
        };
        let ba = rule.bend_allowance(90.0);
        let bd = rule.bend_deduction(90.0);
        assert!((ba - 4.5238934).abs() < 1e-6, "ba={}", ba);
        assert!((bd - 3.4761066).abs() < 1e-6, "bd={}", bd);

        let flat = SheetMetalFlatPattern {
            part_name: "Bracket_2mm".into(),
            rule,
            outer_contour_ccw: vec![
                Point2::new(0.0, 0.0),
                Point2::new(150.0, 0.0),
                Point2::new(150.0, 80.0),
                Point2::new(0.0, 80.0),
            ],
            inner_cutouts_cw: vec![],
            inner_circles: vec![(Point2::new(30.0, 40.0), 3.25)],
            bend_lines: vec![
                FlatPatternBendLine {
                    start: Point2::new(45.0, 0.0),
                    end: Point2::new(45.0, 80.0),
                    angle_deg: 90.0,
                    radius_mm: 2.0,
                },
                FlatPatternBendLine {
                    start: Point2::new(105.0, 0.0),
                    end: Point2::new(105.0, 80.0),
                    angle_deg: -90.0,
                    radius_mm: 2.0,
                },
            ],
        };

        let dxf = flat.export_to_laser_dxf();
        assert!(dxf.contains("CUT_OUTER"));
        assert!(dxf.contains("CUT_INNER"));
        assert!(dxf.contains("BEND_UP"));
        assert!(dxf.contains("BEND_DOWN"));
        assert!(dxf.contains("0\nCIRCLE\n8\nCUT_INNER"));
    }
}
