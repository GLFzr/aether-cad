use nalgebra::Point3;
use std::fmt::Write;

/// IGES 5.3 (80-Column Fixed-Width ASCII) Industrial Surface Exporter.
/// Supports Type 126 (NURBS Curve), Type 128 (NURBS Surface), and Type 144 (Trimmed Surface).
pub struct Iges53Exporter {
    s_lines: Vec<String>,
    g_lines: Vec<String>,
    d_lines: Vec<String>,
    p_lines: Vec<String>,
}

impl Iges53Exporter {
    pub fn new(model_name: &str) -> Self {
        let mut exp = Self {
            s_lines: Vec::new(),
            g_lines: Vec::new(),
            d_lines: Vec::new(),
            p_lines: Vec::new(),
        };
        exp.push_s_line("AETHER-CAD Industrial IGES 5.3 Surface & B-Rep Export");
        let file_tag = format!("{}.igs", model_name);
        let global = format!(
            "1H,,1H;,{},{},17HAETHER-KERNEL-1.0,32,38,6,308,15,{},1.0,2,2HMM,1,0.01,15H20261126.000000,1.0E-07,10000.0,6HAETHER,6HAETHER,11,0;",
            hollerith(&file_tag),
            hollerith("AETHER-CAD"),
            hollerith(&file_tag),
        );
        exp.push_g_line(&global);
        exp
    }

    fn push_s_line(&mut self, text: &str) {
        let idx = self.s_lines.len() + 1;
        self.s_lines.push(format!("{:<72}S{:07}", &text[..text.len().min(72)], idx));
    }

    fn push_g_line(&mut self, raw: &str) {
        for chunk in raw.as_bytes().chunks(72) {
            let s = std::str::from_utf8(chunk).unwrap();
            let idx = self.g_lines.len() + 1;
            self.g_lines.push(format!("{:<72}G{:07}", s, idx));
        }
    }

    /// Export a Rational B-Spline Curve as IGES Entity Type 126. Returns DE pointer (1-based).
    pub fn add_nurbs_curve_126(
        &mut self,
        degree: usize,
        ctrl_pts: &[Point3<f64>],
        flat_knots: &[f64],
        weights: Option<&[f64]>,
    ) -> usize {
        let k = ctrl_pts.len() - 1;
        let de_pointer = self.d_lines.len() + 1;
        let pd_start = self.p_lines.len() + 1;

        let mut params = format!("126,{},{},0,0,1,0", k, degree);
        for &knot in flat_knots {
            write!(params, ",{:.7}", knot).unwrap();
        }
        for i in 0..=k {
            let w = weights.map_or(1.0, |ws| ws[i]);
            write!(params, ",{:.7}", w).unwrap();
        }
        for pt in ctrl_pts {
            write!(params, ",{:.7},{:.7},{:.7}", pt.x, pt.y, pt.z).unwrap();
        }
        write!(
            params,
            ",{:.7},{:.7},0.0,0.0,1.0;",
            flat_knots[0],
            *flat_knots.last().unwrap()
        )
        .unwrap();

        let pd_line_count = self.push_p_lines(&params, de_pointer);
        self.push_de_pair(126, pd_start, pd_line_count, "NURBS_C");
        de_pointer
    }

    /// Export a Rational B-Spline Surface as IGES Entity Type 128. Returns DE pointer (1-based).
    pub fn add_nurbs_surface_128(
        &mut self,
        u_deg: usize,
        v_deg: usize,
        ctrl_pts: &[Vec<Point3<f64>>],
        flat_u_knots: &[f64],
        flat_v_knots: &[f64],
    ) -> usize {
        let k1 = ctrl_pts.len() - 1;
        let k2 = ctrl_pts[0].len() - 1;
        let de_pointer = self.d_lines.len() + 1;
        let pd_start = self.p_lines.len() + 1;

        let mut params = format!("128,{},{},{},{},0,0,1,0,0", k1, k2, u_deg, v_deg);
        for &uk in flat_u_knots {
            write!(params, ",{:.7}", uk).unwrap();
        }
        for &vk in flat_v_knots {
            write!(params, ",{:.7}", vk).unwrap();
        }
        for _j in 0..=k2 {
            for _i in 0..=k1 {
                write!(params, ",1.0").unwrap();
            }
        }
        for j in 0..=k2 {
            for col in ctrl_pts.iter().take(k1 + 1) {
                let pt = col[j];
                write!(params, ",{:.7},{:.7},{:.7}", pt.x, pt.y, pt.z).unwrap();
            }
        }
        write!(
            params,
            ",{:.7},{:.7},{:.7},{:.7};",
            flat_u_knots[0],
            *flat_u_knots.last().unwrap(),
            flat_v_knots[0],
            *flat_v_knots.last().unwrap()
        )
        .unwrap();

        let pd_line_count = self.push_p_lines(&params, de_pointer);
        self.push_de_pair(128, pd_start, pd_line_count, "NURBS_S");
        de_pointer
    }

    /// Export a Trimmed Parametric Surface as IGES Entity Type 144 referencing surface DE pointer and boundary DE pointer.
    pub fn add_trimmed_surface_144(
        &mut self,
        surface_de: usize,
        outer_boundary_de: usize,
        inner_boundary_des: &[usize],
    ) -> usize {
        let de_pointer = self.d_lines.len() + 1;
        let pd_start = self.p_lines.len() + 1;

        let mut params = format!(
            "144,{},1,{},{}",
            surface_de,
            inner_boundary_des.len(),
            outer_boundary_de
        );
        for &ib in inner_boundary_des {
            write!(params, ",{}", ib).unwrap();
        }
        params.push(';');

        let pd_line_count = self.push_p_lines(&params, de_pointer);
        self.push_de_pair(144, pd_start, pd_line_count, "TRIM_S");
        de_pointer
    }

    fn push_p_lines(&mut self, params: &str, de_pointer: usize) -> usize {
        let mut count = 0;
        for chunk in params.as_bytes().chunks(64) {
            let s = std::str::from_utf8(chunk).unwrap();
            let p_idx = self.p_lines.len() + 1;
            self.p_lines
                .push(format!("{:<64} {:7}P{:07}", s, de_pointer, p_idx));
            count += 1;
        }
        count
    }

    fn push_de_pair(&mut self, entity_type: usize, pd_start: usize, pd_count: usize, label: &str) {
        let d1_idx = self.d_lines.len() + 1;
        self.d_lines.push(format!(
            "{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}D{:07}",
            entity_type, pd_start, 0, 1, 0, 0, 0, 0, 0, d1_idx
        ));
        let d2_idx = self.d_lines.len() + 1;
        self.d_lines.push(format!(
            "{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}D{:07}",
            entity_type, 0, 2, pd_count, 0, "", "", label, 0, d2_idx
        ));
    }

    pub fn finish(self) -> String {
        let mut out = String::new();
        for l in &self.s_lines {
            writeln!(out, "{}", l).unwrap();
        }
        for l in &self.g_lines {
            writeln!(out, "{}", l).unwrap();
        }
        for l in &self.d_lines {
            writeln!(out, "{}", l).unwrap();
        }
        for l in &self.p_lines {
            writeln!(out, "{}", l).unwrap();
        }
        writeln!(
            out,
            "S{:07}G{:07}D{:07}P{:07}{:<40}T0000001",
            self.s_lines.len(),
            self.g_lines.len(),
            self.d_lines.len(),
            self.p_lines.len(),
            ""
        )
        .unwrap();
        out
    }
}

fn hollerith(s: &str) -> String {
    format!("{}H{}", s.len(), s)
}
