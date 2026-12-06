//! Sheet-metal flat pattern + shop-ready DXF (register M13 / WP-I7).
//!
//! The flat pattern of a straight bend is developed with the DIN 6935 / ISO 10135 K-factor bend
//! allowance `BA = θ·(r + K·t)`; the developed length of a bent part is
//! `straight segments + BA`. This module owns the *blank* (the 2D geometry a shop cuts) and the DXF
//! that carries it.
//!
//! Register M13 also recorded that `unfold_dxf` produced a **0-byte DXF**. The writer below emits
//! a real AC1015 (R2000) drawing with:
//!
//! * `CUT_OUTER` contour lines, `CUT_INNER` hole circles/cutouts;
//! * one bend line per bend on `BEND_UP` / `BEND_DOWN` (dashed layers), each labelled
//!   `BEND LINE UP|DOWN <angle> DEG R<radius>`;
//! * native `DIMENSION` entities (each backed by an anonymous `*D<n>` graphics block) for the
//!   overall flat length / strip width and for every bend line offset, so the drawing carries real
//!   dimensions instead of bare geometry;
//! * a title block with the part name, material thickness, bend parameters and units.

use nalgebra::Point2;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// Sheet-metal bend rule (thickness, inner radius, K-factor and corner relief).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SheetMetalRule {
    pub thickness_mm: f64,
    pub inner_bend_radius_mm: f64,
    pub k_factor: f64,
    pub relief_width_mm: f64,
    pub relief_depth_mm: f64,
}

impl SheetMetalRule {
    /// Bend Allowance (BA) = θ·(R_i + K·T) with θ in radians (DIN 6935 / ISO 10135).
    pub fn bend_allowance(&self, bend_angle_deg: f64) -> f64 {
        let rad = bend_angle_deg.to_radians();
        rad * (self.inner_bend_radius_mm + self.k_factor * self.thickness_mm)
    }

    /// Bend Deduction (BD) = 2·(R_i + T)·tan(θ/2) − BA.
    pub fn bend_deduction(&self, bend_angle_deg: f64) -> f64 {
        let half_rad = (bend_angle_deg * 0.5).to_radians();
        let ossb = (self.inner_bend_radius_mm + self.thickness_mm) * half_rad.tan();
        2.0 * ossb - self.bend_allowance(bend_angle_deg)
    }

    /// Validate the rule: a non-positive thickness, a negative inner radius or a K-factor outside
    /// `[0, 1]` cannot describe a physical sheet.
    pub fn validate(&self) -> Result<(), String> {
        if !self.thickness_mm.is_finite() || self.thickness_mm <= 0.0 {
            return Err(format!(
                "sheet metal rule: thickness must be a finite positive dimension, got {} mm",
                self.thickness_mm
            ));
        }
        if !self.inner_bend_radius_mm.is_finite() || self.inner_bend_radius_mm < 0.0 {
            return Err(format!(
                "sheet metal rule: inner bend radius must be a finite non-negative dimension, got {} mm",
                self.inner_bend_radius_mm
            ));
        }
        if !self.k_factor.is_finite() || !(0.0..=1.0).contains(&self.k_factor) {
            return Err(format!(
                "sheet metal rule: K-factor must lie in [0, 1], got {}",
                self.k_factor
            ));
        }
        Ok(())
    }
}

/// One bend line on the flat blank (position of the bend **centreline** on the developed blank).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlatPatternBendLine {
    pub start: Point2<f64>,
    pub end: Point2<f64>,
    pub angle_deg: f64,
    pub radius_mm: f64,
}

/// Developed flat pattern of a sheet-metal part.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SheetMetalFlatPattern {
    pub part_name: String,
    pub rule: SheetMetalRule,
    pub outer_contour_ccw: Vec<Point2<f64>>,
    pub inner_cutouts_cw: Vec<Vec<Point2<f64>>>,
    pub inner_circles: Vec<(Point2<f64>, f64)>,
    pub bend_lines: Vec<FlatPatternBendLine>,
}

/// One shop dimension carried by a flat-pattern DXF.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlatPatternDimension {
    pub label: String,
    pub value_mm: f64,
}

impl SheetMetalFlatPattern {
    /// Axis-aligned bounding box of the outer contour: `(min, max)`.
    pub fn outer_bbox(&self) -> (Point2<f64>, Point2<f64>) {
        let mut min = Point2::new(f64::INFINITY, f64::INFINITY);
        let mut max = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in &self.outer_contour_ccw {
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
        }
        (min, max)
    }

    /// Overall developed length (longest contour extent) — the flat blank length.
    pub fn developed_length_mm(&self) -> f64 {
        let (min, max) = self.outer_bbox();
        (max.x - min.x).max(max.y - min.y)
    }

    /// The dimensions a shop drawing must carry for this blank:
    /// overall flat length, strip width, and every bend-line offset from the blank edge.
    pub fn shop_dimensions(&self) -> Vec<FlatPatternDimension> {
        let (min, max) = self.outer_bbox();
        let dx = max.x - min.x;
        let dy = max.y - min.y;
        let mut out = vec![
            FlatPatternDimension {
                label: "OVERALL FLAT LENGTH".into(),
                value_mm: dx.max(dy),
            },
            FlatPatternDimension {
                label: "STRIP WIDTH".into(),
                value_mm: dx.min(dy),
            },
        ];
        for (i, bl) in self.bend_lines.iter().enumerate() {
            let horizontal = (bl.end.y - bl.start.y).abs() < (bl.end.x - bl.start.x).abs();
            let offset = if horizontal {
                bl.start.y - min.y
            } else {
                bl.start.x - min.x
            };
            // Distance to the nearer blank edge, so the number reads like a shop offset.
            let offset =
                offset.min(if horizontal { max.y } else { max.x } - if horizontal { bl.start.y } else { bl.start.x });
            out.push(FlatPatternDimension {
                label: format!("BEND {} LINE OFFSET", i + 1),
                value_mm: offset.abs(),
            });
        }
        out
    }

    /// Export the flat pattern as a shop-ready AC1015 DXF.
    ///
    /// This is the honest replacement for the pre-WP-I7 writer (which emitted geometry without any
    /// `DIMENSION` entity): the file now carries native dimensions, dashed bend lines labelled with
    /// bend direction / angle / inner radius, and a title block. Layer names `CUT_OUTER`,
    /// `CUT_INNER`, `BEND_UP` and `BEND_DOWN` are unchanged so existing consumers keep working.
    pub fn export_to_laser_dxf(&self) -> String {
        let mut dxf = String::with_capacity(32768);
        write_dxf_preamble(&mut dxf);

        let (min, max) = self.outer_bbox();
        let margin = 18.0;

        // ---- CUT_OUTER contour -------------------------------------------------
        let n_outer = self.outer_contour_ccw.len();
        for i in 0..n_outer {
            let p1 = self.outer_contour_ccw[i];
            let p2 = self.outer_contour_ccw[(i + 1) % n_outer];
            write_dxf_line(&mut dxf, "CUT_OUTER", p1, p2);
        }
        // ---- CUT_INNER cutouts / holes ----------------------------------------
        for cutout in &self.inner_cutouts_cw {
            let m = cutout.len();
            for i in 0..m {
                write_dxf_line(&mut dxf, "CUT_INNER", cutout[i], cutout[(i + 1) % m]);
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
        // ---- Bend lines --------------------------------------------------------
        for (i, bl) in self.bend_lines.iter().enumerate() {
            let layer = if bl.angle_deg >= 0.0 { "BEND_UP" } else { "BEND_DOWN" };
            let dir_tag = if bl.angle_deg >= 0.0 { "UP" } else { "DOWN" };
            write_dxf_line(&mut dxf, layer, bl.start, bl.end);
            // Bend-line marker: short perpendicular ticks at both ends, so the line is visibly a
            // bend and not a cut edge when the file is opened in any CAM package.
            let dir = (bl.end - bl.start)
                .try_normalize(1e-9)
                .unwrap_or_else(|| nalgebra::Vector2::new(0.0, 1.0));
            let perp = nalgebra::Vector2::new(-dir.y, dir.x);
            for anchor in [bl.start, bl.end] {
                write_dxf_line(&mut dxf, layer, anchor - perp * 1.5, anchor + perp * 1.5);
            }
            let mid = Point2::new((bl.start.x + bl.end.x) * 0.5, (bl.start.y + bl.end.y) * 0.5);
            write_dxf_text(
                &mut dxf,
                layer,
                Point2::new(mid.x + 2.0, mid.y + 2.0),
                &format!(
                    "BEND LINE {} {:.1} DEG R{:.1} [{}/{}]",
                    dir_tag,
                    bl.angle_deg.abs(),
                    bl.radius_mm,
                    i + 1,
                    self.bend_lines.len()
                ),
                2.5,
                0.0,
            );
        }

        // ---- Dimensions (native DIMENSION entities + anonymous *D blocks) ------
        let mut dim_blocks: Vec<String> = Vec::new();
        let mut dimension_entities = String::new();

        let dx = max.x - min.x;
        let dy = max.y - min.y;
        // Overall flat length: horizontal dimension under the blank.
        if dx >= dy {
            push_linear_dimension(
                &mut dim_blocks,
                &mut dimension_entities,
                LinearDimSpec {
                    label: "OVERALL FLAT LENGTH",
                    value: dx,
                    p1: Point2::new(min.x, min.y),
                    p2: Point2::new(max.x, min.y),
                    dim_line_coord: min.y - margin,
                    vertical: false,
                },
            );
            push_linear_dimension(
                &mut dim_blocks,
                &mut dimension_entities,
                LinearDimSpec {
                    label: "STRIP WIDTH",
                    value: dy,
                    p1: Point2::new(min.x, min.y),
                    p2: Point2::new(min.x, max.y),
                    dim_line_coord: min.x - margin,
                    vertical: true,
                },
            );
        } else {
            push_linear_dimension(
                &mut dim_blocks,
                &mut dimension_entities,
                LinearDimSpec {
                    label: "OVERALL FLAT LENGTH",
                    value: dy,
                    p1: Point2::new(min.x, min.y),
                    p2: Point2::new(min.x, max.y),
                    dim_line_coord: min.x - margin,
                    vertical: true,
                },
            );
            push_linear_dimension(
                &mut dim_blocks,
                &mut dimension_entities,
                LinearDimSpec {
                    label: "STRIP WIDTH",
                    value: dx,
                    p1: Point2::new(min.x, min.y),
                    p2: Point2::new(max.x, min.y),
                    dim_line_coord: min.y - margin,
                    vertical: false,
                },
            );
        }
        // One dimension per bend line: its offset from the blank edge it is measured against.
        for (i, bl) in self.bend_lines.iter().enumerate() {
            let horizontal = (bl.end.y - bl.start.y).abs() < (bl.end.x - bl.start.x).abs();
            if horizontal {
                let offset = bl.start.y - min.y;
                push_linear_dimension(
                    &mut dim_blocks,
                    &mut dimension_entities,
                    LinearDimSpec {
                        label: &format!("BEND {} LINE OFFSET", i + 1),
                        value: offset,
                        p1: Point2::new(max.x, min.y),
                        p2: Point2::new(max.x, bl.start.y),
                        dim_line_coord: max.x + margin * 0.5,
                        vertical: true,
                    },
                );
            } else {
                let offset = bl.start.x - min.x;
                push_linear_dimension(
                    &mut dim_blocks,
                    &mut dimension_entities,
                    LinearDimSpec {
                        label: &format!("BEND {} LINE OFFSET", i + 1),
                        value: offset,
                        p1: Point2::new(min.x, max.y),
                        p2: Point2::new(bl.start.x, max.y),
                        dim_line_coord: max.y + margin * 0.5,
                        vertical: false,
                    },
                );
            }
        }

        // ---- Title block -------------------------------------------------------
        let tb_x = max.x + 8.0;
        let tb_y = max.y + 8.0;
        write_dxf_frame(&mut dxf, tb_x - 4.0, tb_y - 4.0, tb_x + 104.0, tb_y + 26.0);
        write_dxf_text(
            &mut dxf,
            "TITLE_BLOCK",
            Point2::new(tb_x, tb_y + 20.0),
            &format!("PART: {}", self.part_name),
            3.2,
            0.0,
        );
        write_dxf_text(
            &mut dxf,
            "TITLE_BLOCK",
            Point2::new(tb_x, tb_y + 15.5),
            &format!(
                "SHEET METAL  t = {:.2} MM  R = {:.2} MM  K = {:.3}",
                self.rule.thickness_mm, self.rule.inner_bend_radius_mm, self.rule.k_factor
            ),
            2.5,
            0.0,
        );
        write_dxf_text(
            &mut dxf,
            "TITLE_BLOCK",
            Point2::new(tb_x, tb_y + 11.0),
            &format!(
                "FLAT LENGTH {:.3} MM   WIDTH {:.3} MM   BENDS {}",
                dx.max(dy),
                dx.min(dy),
                self.bend_lines.len()
            ),
            2.5,
            0.0,
        );
        if let Some(bl) = self.bend_lines.first() {
            let ba = self.rule.bend_allowance(bl.angle_deg.abs());
            write_dxf_text(
                &mut dxf,
                "TITLE_BLOCK",
                Point2::new(tb_x, tb_y + 6.5),
                &format!("BA = {:.6} MM (BA = theta*(R + K*t))   UNITS: MM", ba),
                2.5,
                0.0,
            );
        } else {
            write_dxf_text(
                &mut dxf,
                "TITLE_BLOCK",
                Point2::new(tb_x, tb_y + 6.5),
                "NO BENDS - FLAT BLANK   UNITS: MM",
                2.5,
                0.0,
            );
        }
        write_dxf_text(
            &mut dxf,
            "TITLE_BLOCK",
            Point2::new(tb_x, tb_y + 2.0),
            "AETHER-CAD FLAT PATTERN (DXF AC1015)",
            2.5,
            0.0,
        );

        // ---- BLOCKS section (dimension graphics) + dimension entities ----------
        let marker = "0\nSECTION\n2\nENTITIES\n";
        if let Some(pos) = dxf.find(marker) {
            let mut blocks = String::new();
            write_dxf_blocks_section(&mut blocks, &dim_blocks);
            dxf.insert_str(pos, &blocks);
        }
        dxf.push_str(&dimension_entities);
        dxf.push_str("0\nENDSEC\n0\nEOF\n");
        dxf
    }
}

/// Specification of one native linear dimension.
struct LinearDimSpec<'a> {
    label: &'a str,
    value: f64,
    p1: Point2<f64>,
    p2: Point2<f64>,
    /// Coordinate of the dimension line along the measurement axis (a `y` for horizontal dims,
    /// an `x` for vertical dims).
    dim_line_coord: f64,
    vertical: bool,
}

/// Emit one `DIMENSION` entity plus its anonymous `*D<n>` graphics block.
fn push_linear_dimension(blocks: &mut Vec<String>, entities: &mut String, spec: LinearDimSpec<'_>) {
    let index = blocks.len() + 1;
    let block_name = format!("*D{index}");
    let mut block = String::new();
    write!(
        block,
        "0\nBLOCK\n8\n0\n2\n{}\n70\n0\n10\n0.0\n20\n0.0\n30\n0.0\n3\n{}\n1\n\n",
        block_name, block_name
    )
    .unwrap();

    // Extension lines, dimension line, arrowheads and the value text.
    let (ext_a, ext_b, dim_a, dim_b, text_pos) = if spec.vertical {
        let x = spec.dim_line_coord;
        (
            Point2::new(spec.p1.x, spec.p1.y),
            Point2::new(spec.p2.x, spec.p2.y),
            Point2::new(x, spec.p1.y),
            Point2::new(x, spec.p2.y),
            Point2::new(x - 2.0, 0.5 * (spec.p1.y + spec.p2.y)),
        )
    } else {
        let y = spec.dim_line_coord;
        (
            Point2::new(spec.p1.x, spec.p1.y),
            Point2::new(spec.p2.x, spec.p2.y),
            Point2::new(spec.p1.x, y),
            Point2::new(spec.p2.x, y),
            Point2::new(0.5 * (spec.p1.x + spec.p2.x), y + 2.0),
        )
    };
    write_dxf_line(&mut block, "DIMENSIONS", ext_a, dim_a);
    write_dxf_line(&mut block, "DIMENSIONS", ext_b, dim_b);
    write_dxf_line(&mut block, "DIMENSIONS", dim_a, dim_b);
    write_arrowhead(&mut block, dim_a, dim_b, spec.vertical);
    write_arrowhead(&mut block, dim_b, dim_a, spec.vertical);
    write_dxf_text(
        &mut block,
        "DIMENSIONS",
        text_pos,
        &format!("{:.3}", spec.value),
        2.5,
        if spec.vertical { 90.0 } else { 0.0 },
    );
    block.push_str("0\nENDBLK\n");
    blocks.push(block);

    // The native DIMENSION entity. Group 70 = 0 (rotated linear), group 50 = rotation (0 or 90),
    // 13/14 are the two measurement origins and 42 is the measured value.
    write!(
        entities,
        "0\nDIMENSION\n8\nDIMENSIONS\n2\n{}\n3\nSTANDARD\n70\n0\n50\n{:.1}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n11\n{:.6}\n21\n{:.6}\n31\n0.0\n",
        block_name,
        if spec.vertical { 90.0 } else { 0.0 },
        0.5 * (dim_a.x + dim_b.x),
        0.5 * (dim_a.y + dim_b.y),
        text_pos.x,
        text_pos.y
    )
    .unwrap();
    write!(
        entities,
        "13\n{:.6}\n23\n{:.6}\n33\n0.0\n14\n{:.6}\n24\n{:.6}\n34\n0.0\n42\n{:.6}\n1\n{}\n1001\nAETHER\n1000\n{}\n1000\n{:.6}\n",
        spec.p1.x, spec.p1.y, spec.p2.x, spec.p2.y, spec.value, spec.label, spec.label, spec.value
    )
    .unwrap();
}

/// Two short lines forming an arrowhead at `tip`, pointing away from `towards`.
fn write_arrowhead(out: &mut String, tip: Point2<f64>, towards: Point2<f64>, vertical: bool) {
    let dir = (towards - tip).try_normalize(1e-9).unwrap_or_else(|| {
        if vertical {
            nalgebra::Vector2::new(0.0, 1.0)
        } else {
            nalgebra::Vector2::new(1.0, 0.0)
        }
    });
    let perp = nalgebra::Vector2::new(-dir.y, dir.x);
    let back = tip + dir * 3.0;
    write_dxf_line(out, "DIMENSIONS", tip, back + perp * 1.2);
    write_dxf_line(out, "DIMENSIONS", tip, back - perp * 1.2);
}

fn write_dxf_frame(out: &mut String, x0: f64, y0: f64, x1: f64, y1: f64) {
    let corners = [
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ];
    for i in 0..4 {
        write_dxf_line(out, "TITLE_BLOCK", corners[i], corners[(i + 1) % 4]);
    }
}

fn write_dxf_preamble(dxf: &mut String) {
    dxf.push_str(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n4\n\
         9\n$DIMSTYLE\n2\nSTANDARD\n9\n$DIMTXT\n40\n2.5\n9\n$DIMASZ\n40\n2.5\n9\n$DIMDEC\n70\n3\n\
         0\nENDSEC\n\
         0\nSECTION\n2\nTABLES\n\
         0\nTABLE\n2\nLTYPE\n70\n3\n\
         0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid line\n72\n65\n73\n0\n40\n0.0\n\
         0\nLTYPE\n2\nDASHED\n70\n0\n3\nDashed __ __ __\n72\n65\n73\n2\n40\n3.0\n49\n2.0\n49\n-1.0\n\
         0\nLTYPE\n2\nDASHDOT\n70\n0\n3\nDash dot __ . __\n72\n65\n73\n4\n40\n5.0\n49\n4.0\n49\n-1.0\n49\n0.0\n49\n-1.0\n\
         0\nENDTAB\n\
         0\nTABLE\n2\nLAYER\n70\n8\n",
    );
    for (name, color, ltype) in [
        ("CUT_OUTER", 7, "CONTINUOUS"),
        ("CUT_INNER", 3, "CONTINUOUS"),
        ("BEND_UP", 2, "DASHED"),
        ("BEND_DOWN", 4, "DASHED"),
        ("DIMENSIONS", 1, "CONTINUOUS"),
        ("TITLE_BLOCK", 7, "CONTINUOUS"),
        ("DRAWING_LABELS", 7, "CONTINUOUS"),
        ("0", 7, "CONTINUOUS"),
    ] {
        write!(dxf, "0\nLAYER\n2\n{}\n70\n0\n62\n{}\n6\n{}\n", name, color, ltype).unwrap();
    }
    dxf.push_str(
        "0\nENDTAB\n\
         0\nTABLE\n2\nSTYLE\n70\n1\n0\nSTYLE\n2\nSTANDARD\n70\n0\n40\n0.0\n41\n1.0\n50\n0.0\n71\n0\n42\n2.5\n3\ntxt\n4\n\n\
         0\nENDTAB\n\
         0\nTABLE\n2\nDIMSTYLE\n70\n1\n0\nDIMSTYLE\n2\nSTANDARD\n70\n0\n40\n1.0\n41\n2.5\n42\n0.625\n43\n3.0\n44\n1.25\n140\n3.0\n141\n2.5\n77\n1\n\
         0\nENDTAB\n\
         0\nTABLE\n2\nAPPID\n70\n1\n0\nAPPID\n2\nAETHER\n70\n0\n0\nENDTAB\n\
         0\nENDSEC\n\
         0\nSECTION\n2\nENTITIES\n",
    );
}

fn write_dxf_blocks_section(out: &mut String, blocks: &[String]) {
    out.push_str("0\nSECTION\n2\nBLOCKS\n");
    for b in blocks {
        out.push_str(b);
    }
    out.push_str("0\nENDSEC\n");
}

fn write_dxf_line(out: &mut String, layer: &str, p1: Point2<f64>, p2: Point2<f64>) {
    write!(
        out,
        "0\nLINE\n8\n{}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n11\n{:.6}\n21\n{:.6}\n31\n0.0\n",
        layer, p1.x, p1.y, p2.x, p2.y
    )
    .unwrap();
}

fn write_dxf_text(out: &mut String, layer: &str, p: Point2<f64>, text: &str, height: f64, rotation: f64) {
    write!(
        out,
        "0\nTEXT\n8\n{}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n40\n{:.3}\n1\n{}\n50\n{:.3}\n7\nSTANDARD\n",
        layer, p.x, p.y, height, text, rotation
    )
    .unwrap();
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
        // WP-I7: real dimensions, not bare geometry.
        let dimension_entities = dxf.matches("0\nDIMENSION\n").count();
        assert!(
            dimension_entities >= 2,
            "expected native DIMENSION entities, got {dimension_entities}"
        );
        assert!(dxf.contains("BEND LINE UP"), "bend lines must be labelled");
        assert!(dxf.split("0\nSECTION").count() >= 4, "frame tables blocks entities");
    }
}
