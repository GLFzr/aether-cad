//! A small, explicitly-provenanced standard-parts table.
//!
//! This is deliberately *not* a fabricated "search engine": it is a hand-curated set of
//! ISO fastener / bearing rows whose dimensions come from the cited standards, plus a generated
//! `.aether` snippet built from those real dimensions. Queries that match nothing return an empty
//! list, which the MCP tool reports as an explicit unsupported result (never a canned row).

/// One catalogue row.
#[derive(Debug, Clone)]
pub struct StandardPart {
    /// e.g. `"ISO 4762 M6x20"`.
    pub designation: String,
    /// e.g. `"ISO 4762:2004"`.
    pub standard: String,
    /// e.g. `"socket_head_cap_screw"`.
    pub category: String,
    /// Lower-case tokens used by the matcher (thread size, length, series, ...).
    pub keywords: Vec<String>,
    /// Nominal dimensions in mm, in catalogue order.
    pub dimensions_mm: Vec<(&'static str, f64)>,
    /// Where the numbers come from.
    pub provenance: &'static str,
    /// Generated `.aether` snippet (validated by the crate test-suite).
    pub aether_code: String,
}

fn screw(
    size: &str,
    length_mm: f64,
    dk: f64,
    k: f64,
    socket: f64,
) -> StandardPart {
    let nominal = size.trim_start_matches('M').parse::<f64>().unwrap_or(0.0);
    let code = format!(
        "// ISO 4762 {size}x{length} socket head cap screw (head dk={dk:.1}mm x k={k:.1}mm; shank d={nominal:.1}mm x L={length:.1}mm)\n\
         // The .aether DSL has no compound-fastener primitive, so the head and the shank are emitted as two bodies.\n\
         let iso4762_{lbl}_head = cylinder(radius = {hr:.3}mm, height = {k:.1}mm);\n\
         let iso4762_{lbl}_shank = cylinder(radius = {sr:.3}mm, height = {length:.1}mm);",
        size = size,
        length = length_mm,
        dk = dk,
        k = k,
        nominal = nominal,
        lbl = format!("{}_{}", size.to_lowercase(), length_mm as i64),
        hr = dk * 0.5,
        sr = nominal * 0.5,
    );
    StandardPart {
        designation: format!("ISO 4762 {size}x{}", length_mm as i64),
        standard: "ISO 4762:2004".to_string(),
        category: "socket_head_cap_screw".to_string(),
        keywords: vec![
            size.to_lowercase(),
            format!("{size}x{}", length_mm as i64).to_lowercase(),
            "socket".into(),
            "cap".into(),
            "screw".into(),
            "iso4762".into(),
            format!("dk{dk}"),
            format!("s{socket}"),
        ],
        dimensions_mm: vec![
            ("thread_d_mm", nominal),
            ("length_mm", length_mm),
            ("head_diameter_dk_mm", dk),
            ("head_height_k_mm", k),
            ("hex_socket_s_mm", socket),
        ],
        provenance: "ISO 4762:2004 hexagon socket head cap screws, Table 1 (dk/k/s are maximum values); representative length per size",
        aether_code: code,
    }
}

fn nut(size: &str, s: f64, m: f64, e: f64) -> StandardPart {
    let nominal = size.trim_start_matches('M').parse::<f64>().unwrap_or(0.0);
    let code = format!(
        "// ISO 4032 {size} hex nut, style 1 (s={s:.2}mm across flats, m={m:.2}mm; hexagon idealized as its circumscribed cylinder e={e:.2}mm)\n\
         let iso4032_{lbl} = cylinder(radius = {er:.4}mm, height = {m:.2}mm)\n\
         \x20   |> drill_hole(diameter = {nominal:.2}mm, depth = {depth:.2}mm, center = [0.0mm, 0.0mm, -1.0mm]);",
        size = size,
        s = s,
        m = m,
        e = e,
        lbl = size.to_lowercase(),
        er = e * 0.5,
        nominal = nominal,
        depth = m + 2.0,
    );
    StandardPart {
        designation: format!("ISO 4032 {size}"),
        standard: "ISO 4032:2023".to_string(),
        category: "hex_nut".to_string(),
        keywords: vec![
            size.to_lowercase(),
            "nut".into(),
            "hex".into(),
            "iso4032".into(),
        ],
        dimensions_mm: vec![
            ("thread_d_mm", nominal),
            ("width_across_flats_s_mm", s),
            ("nut_height_m_mm", m),
            ("width_across_corners_e_mm", e),
        ],
        provenance: "ISO 4032:2023 hexagon nuts, style 1 (s = width across flats, m = nut height, e = width across corners)",
        aether_code: code,
    }
}

fn washer(size: &str, d1: f64, d2: f64, h: f64) -> StandardPart {
    let code = format!(
        "// ISO 7089 {size} plain washer, normal series (d1={d1:.2}mm, d2={d2:.2}mm, h={h:.2}mm)\n\
         let iso7089_{lbl} = cylinder(radius = {r:.3}mm, height = {h:.2}mm)\n\
         \x20   |> drill_hole(diameter = {d1:.2}mm, depth = {depth:.2}mm, center = [0.0mm, 0.0mm, -1.0mm]);",
        size = size,
        d1 = d1,
        d2 = d2,
        h = h,
        lbl = size.to_lowercase(),
        r = d2 * 0.5,
        depth = h + 2.0,
    );
    StandardPart {
        designation: format!("ISO 7089 {size}"),
        standard: "ISO 7089:2000".to_string(),
        category: "plain_washer".to_string(),
        keywords: vec![
            size.to_lowercase(),
            "washer".into(),
            "plain".into(),
            "iso7089".into(),
        ],
        dimensions_mm: vec![
            ("inner_diameter_d1_mm", d1),
            ("outer_diameter_d2_mm", d2),
            ("thickness_h_mm", h),
        ],
        provenance: "ISO 7089:2000 plain washers, normal series (inner diameter d1, outer diameter d2, thickness h)",
        aether_code: code,
    }
}

fn bearing(designation: &str, d: f64, big_d: f64, width: f64) -> StandardPart {
    let code = format!(
        "// ISO 15 {designation} deep groove ball bearing boundary dimensions: d={d:.2}mm, D={big_d:.2}mm, B={width:.2}mm\n\
         // Boundary envelope only: races and rolling elements are not modelled by this catalogue.\n\
         let iso15_{lbl}_ring = cylinder(radius = {r:.3}mm, height = {width:.2}mm)\n\
         \x20   |> drill_hole(diameter = {d:.2}mm, depth = {depth:.2}mm, center = [0.0mm, 0.0mm, -1.0mm]);",
        designation = designation,
        d = d,
        big_d = big_d,
        width = width,
        lbl = designation.to_lowercase().replace(' ', "_"),
        r = big_d * 0.5,
        depth = width + 2.0,
    );
    StandardPart {
        designation: format!("ISO 15 {designation}"),
        standard: "ISO 15:2017".to_string(),
        category: "deep_groove_ball_bearing".to_string(),
        keywords: vec![
            designation.to_lowercase(),
            "bearing".into(),
            "ball".into(),
            "iso15".into(),
        ],
        dimensions_mm: vec![
            ("bore_d_mm", d),
            ("outer_diameter_D_mm", big_d),
            ("width_B_mm", width),
        ],
        provenance: "ISO 15:2017 rolling bearings — boundary dimensions (d x D x B); internal geometry not represented",
        aether_code: code,
    }
}

/// The full catalogue (built on demand; it is intentionally small and auditable).
#[allow(clippy::vec_init_then_push)]
pub fn catalog() -> Vec<StandardPart> {
    let mut parts = Vec::with_capacity(28);

    // ISO 4762 hexagon socket head cap screws (M3..M12).
    parts.push(screw("M3", 10.0, 5.5, 3.0, 2.5));
    parts.push(screw("M4", 12.0, 7.0, 4.0, 3.0));
    parts.push(screw("M5", 16.0, 8.5, 5.0, 4.0));
    parts.push(screw("M6", 20.0, 10.0, 6.0, 5.0));
    parts.push(screw("M8", 25.0, 13.0, 8.0, 6.0));
    parts.push(screw("M10", 30.0, 16.0, 10.0, 8.0));
    parts.push(screw("M12", 35.0, 18.0, 12.0, 10.0));

    // ISO 4032 hexagon nuts, style 1.
    parts.push(nut("M3", 5.5, 2.4, 6.01));
    parts.push(nut("M4", 7.0, 3.2, 7.66));
    parts.push(nut("M5", 8.0, 4.0, 8.79));
    parts.push(nut("M6", 10.0, 5.2, 11.05));
    parts.push(nut("M8", 13.0, 6.5, 14.38));
    parts.push(nut("M10", 16.0, 8.4, 17.77));
    parts.push(nut("M12", 18.0, 10.8, 20.03));

    // ISO 7089 plain washers, normal series.
    parts.push(washer("M3", 3.2, 7.0, 0.5));
    parts.push(washer("M4", 4.3, 9.0, 0.8));
    parts.push(washer("M5", 5.3, 10.0, 1.0));
    parts.push(washer("M6", 6.4, 12.0, 1.6));
    parts.push(washer("M8", 8.4, 16.0, 1.6));
    parts.push(washer("M10", 10.5, 20.0, 2.0));
    parts.push(washer("M12", 13.0, 24.0, 2.5));

    // ISO 15 deep groove ball bearings (6000 / 6200 / 6300 series).
    parts.push(bearing("6000", 10.0, 26.0, 8.0));
    parts.push(bearing("6001", 12.0, 28.0, 8.0));
    parts.push(bearing("6002", 15.0, 32.0, 9.0));
    parts.push(bearing("6200", 10.0, 30.0, 9.0));
    parts.push(bearing("6201", 12.0, 32.0, 10.0));
    parts.push(bearing("6202", 15.0, 35.0, 11.0));
    parts.push(bearing("6204", 20.0, 47.0, 14.0));
    parts.push(bearing("6302", 15.0, 42.0, 13.0));

    parts
}

/// Search the catalogue.
///
/// The query is split on whitespace; every token must appear (case-insensitively) in the row's
/// designation, standard, category or keyword list. No token → no match (callers must report the
/// missing query as unsupported rather than defaulting to a canned part).
pub fn search(query: &str, limit: usize) -> Vec<StandardPart> {
    let tokens: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    catalog()
        .into_iter()
        .filter(|part| {
            let haystack = format!(
                "{} {} {} {}",
                part.designation.to_lowercase(),
                part.standard.to_lowercase(),
                part.category.to_lowercase(),
                part.keywords.join(" ")
            )
            .replace(' ', "");
            tokens
                .iter()
                .all(|token| haystack.contains(&token.replace(' ', "")))
        })
        .take(limit.max(1))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_lang::parser::parse_aether_module;

    #[test]
    fn catalog_rows_are_unique_and_populated() {
        let parts = catalog();
        assert!(parts.len() >= 20, "catalogue unexpectedly small");
        let mut seen = std::collections::HashSet::new();
        for part in &parts {
            assert!(!part.designation.is_empty());
            assert!(!part.provenance.is_empty());
            assert!(!part.dimensions_mm.is_empty());
            assert!(
                part.dimensions_mm.iter().all(|(_, v)| v.is_finite() && *v > 0.0),
                "{} has a non-physical dimension",
                part.designation
            );
            assert!(seen.insert(part.designation.clone()), "duplicate row {}", part.designation);
        }
    }

    #[test]
    fn generated_snippets_are_valid_aether_source() {
        for part in catalog() {
            parse_aether_module(&part.aether_code).unwrap_or_else(|diag| {
                panic!(
                    "catalogue snippet for {} does not parse: {:?}\n{}",
                    part.designation, diag, part.aether_code
                )
            });
        }
    }

    #[test]
    fn search_matches_real_rows_and_rejects_unknown_queries() {
        assert!(search("M6", 10).iter().any(|p| p.designation.contains("M6")));
        assert!(search("6202", 10)
            .iter()
            .any(|p| p.designation.contains("6202")));
        assert!(search("iso 4762", 10)
            .iter()
            .all(|p| p.standard.contains("4762")));
        assert!(search("not-a-real-part-xyz", 10).is_empty());
        assert!(search("   ", 10).is_empty());
    }
}
