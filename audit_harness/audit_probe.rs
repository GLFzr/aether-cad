//! INDEPENDENT AUDIT PROBE (written by the auditor, not the project).
//!
//! This file is NOT part of the product test suite. It exercises the *public* kernel /
//! language / STEP APIs the way an outside integrator would, and prints one
//! `AUDIT_PROBE {...}` JSON line per probe so the numbers can be collected without
//! trusting the project's own reports.
//!
//! Run with:
//!   cargo test -p aether-app --test audit_probe -- --nocapture --test-threads=1

use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract,
    SemanticSelectorContract, TopologyDomain,
};
use aether_kernel::brep::{AnalyticalSurface, BRepSolid};
use aether_kernel::exact_brep::{ExactManifoldSolidBRep, ExactSurface3D};
use aether_kernel::exact_tessellator::tessellate_exact_brep_to_solid;
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;
use nalgebra::Vector3;
use serde_json::json;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Instant;

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

fn emit(id: &str, verdict: &str, metric: serde_json::Value, note: &str) {
    let payload = json!({
        "id": id,
        "verdict": verdict,
        "metric": metric,
        "note": note,
    });
    println!("AUDIT_PROBE {}", payload);
}

/// Run one probe body, catching panics so a single hard failure does not stop the matrix.
fn probe<F: FnOnce() -> (String, serde_json::Value, String)>(id: &str, f: F) {
    let t = Instant::now();
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok((verdict, metric, note)) => {
            emit(id, &verdict, json!({"ms": t.elapsed().as_secs_f64() * 1000.0, "data": metric}), &note)
        }
        Err(e) => {
            let msg = if let Some(s) = e.downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = e.downcast_ref::<String>() {
                s.clone()
            } else {
                "non-string panic".to_string()
            };
            emit(id, "PANIC", json!({"ms": t.elapsed().as_secs_f64() * 1000.0}), &msg);
        }
    }
}

/// B-Rep volume computed the naive way a downstream consumer would: signed tetrahedra
/// over the *triangles the kernel hands out*. This is what a mesh consumer sees.
fn mesh_volume(solid: &BRepSolid) -> f64 {
    let mut v = 0.0;
    for f in &solid.faces {
        for t in &f.triangles {
            let p0 = Vector3::from(solid.vertices[t[0]]);
            let p1 = Vector3::from(solid.vertices[t[1]]);
            let p2 = Vector3::from(solid.vertices[t[2]]);
            v += p0.dot(&p1.cross(&p2)) / 6.0;
        }
    }
    v
}

fn surface_census(solid: &BRepSolid) -> serde_json::Value {
    let mut plane = 0;
    let mut cylinder = 0;
    let mut cone = 0;
    let mut sphere = 0;
    let mut torus = 0;
    let mut nurbs = 0;
    for f in &solid.faces {
        match f.surface {
            AnalyticalSurface::Plane { .. } => plane += 1,
            AnalyticalSurface::Cylinder { .. } => cylinder += 1,
            AnalyticalSurface::Cone { .. } => cone += 1,
            AnalyticalSurface::Sphere { .. } => sphere += 1,
            AnalyticalSurface::Torus { .. } => torus += 1,
            AnalyticalSurface::NurbsPatch => nurbs += 1,
        }
    }
    json!({"plane": plane, "cylinder": cylinder, "cone": cone, "sphere": sphere,
           "torus": torus, "nurbs": nurbs, "total": solid.faces.len()})
}

fn exact_surface_census(exact: &ExactManifoldSolidBRep) -> serde_json::Value {
    let mut plane = 0;
    let mut cylinder = 0;
    let mut cone = 0;
    let mut sphere = 0;
    let mut torus = 0;
    let mut bspline = 0;
    for f in exact.faces.values() {
        match &f.surface {
            ExactSurface3D::Plane { .. } => plane += 1,
            ExactSurface3D::Cylindrical { .. } => cylinder += 1,
            ExactSurface3D::Conical { .. } => cone += 1,
            ExactSurface3D::Spherical { .. } => sphere += 1,
            ExactSurface3D::Toroidal { .. } => torus += 1,
            ExactSurface3D::BSplineSurfaceWithKnots { .. } => bspline += 1,
        }
    }
    json!({"plane": plane, "cylinder": cylinder, "cone": cone, "sphere": sphere,
           "torus": torus, "bspline": bspline, "total": exact.faces.len()})
}

fn count(hay: &str, needle: &str) -> usize {
    hay.matches(needle).count()
}

fn num(s: &str) -> f64 {
    s.parse::<f64>().unwrap_or(-1.0)
}

/// Export a solid to STEP text and re-import it. Returns (text, reimported exact, ok).
fn step_roundtrip(solid: &BRepSolid) -> (String, Option<ExactManifoldSolidBRep>, String) {
    let mut w = StepPart21Writer::new(false);
    let stp = w.compile_brep_solid_to_stp_string(solid);
    match StepPart21Parser::parse_stp_to_solid(&stp) {
        Ok(exact) => (stp, Some(exact), "ok".into()),
        Err(e) => (stp, None, e),
    }
}

fn sel_edges_edge_parallel(axis: [f64; 3], tol: f64) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
            SemanticPredicateContract::EdgeParallel { axis, angle_tol_deg: tol },
        ]),
    }
}

fn sel_edges_within(center: [f64; 3], radius: f64) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::WithinSphere { center, radius_mm: radius },
    }
}

fn sel_faces_axis_extreme(axis: [f64; 3], k: usize) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::AxisExtreme { axis, top_k: k },
    }
}

// ---------------------------------------------------------------------------
// PROBE GROUP A: primitives + tolerance / accuracy
// ---------------------------------------------------------------------------

#[test]
fn audit_probe_matrix() {
    println!("\n================ INDEPENDENT AUDIT PROBE MATRIX ================\n");

    // -------- A1: box volume honesty -------------------------------------
    probe("A1_box_volume", || {
        let k = HybridGeometryKernel::new();
        let h = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let s = k.get_solid(h).unwrap();
        let analytic = 100.0 * 80.0 * 50.0;
        let mesh = mesh_volume(&s.solid);
        let err = (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0;
        let mesherr = (mesh - analytic).abs() / analytic * 100.0;
        (
            if err < 1e-9 && mesherr < 1e-9 { "works" } else { "caveat" }.to_string(),
            json!({"reported_vol": s.solid.volume_mm3, "mesh_vol": mesh, "analytic": analytic,
                   "err_pct": err, "mesh_err_pct": mesherr,
                   "exact_brep": s.solid.exact_brep.is_some(), "faces": s.solid.faces.len()}),
            "create_box(100,80,50): reported vs analytic vs mesh-derived volume".into(),
        )
    });

    // -------- A2: analytic cylinder volume is exact, mesh is NOT ----------
    probe("A2_cylinder_volume", || {
        let k = HybridGeometryKernel::new();
        let r = 12.0;
        let hgt = 50.0;
        let h = k.create_cylinder(r, hgt, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "cyl").unwrap();
        let s = k.get_solid(h).unwrap();
        let analytic = std::f64::consts::PI * r * r * hgt;
        let mesh = mesh_volume(&s.solid);
        let err = (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0;
        let mesherr = (mesh - analytic).abs() / analytic * 100.0;
        (
            if err < 1e-6 && mesherr < 0.5 { "works-with-caveats" } else { "broken" }.to_string(),
            json!({"reported_vol": s.solid.volume_mm3, "mesh_vol": mesh, "analytic": analytic,
                   "reported_err_pct": err, "mesh_err_pct": mesherr,
                   "faces": s.solid.faces.len(), "census": surface_census(&s.solid)}),
            "cylinder r=12 h=50: the reported volume is analytic; the triangle mesh handed to \
             consumers is a 40-gon and is low by the chord error".into(),
        )
    });

    // -------- A3: vertical through-bore in a box (specialised exact path) --
    probe("A3_vertical_bore", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let c = k.create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore").unwrap();
        let h = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore").unwrap();
        let s = k.get_solid(h).unwrap();
        let analytic = 100.0 * 80.0 * 50.0 - std::f64::consts::PI * 144.0 * 50.0;
        let err = (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0;
        let mesh = mesh_volume(&s.solid);
        let mesherr = (mesh - analytic).abs() / analytic * 100.0;
        let mut cyl = 0;
        let mut exact_cyl = 0;
        for f in &s.solid.faces {
            if matches!(f.surface, AnalyticalSurface::Cylinder { .. }) { cyl += 1; }
        }
        if let Some(e) = &s.solid.exact_brep {
            for f in e.faces.values() {
                if matches!(f.surface, ExactSurface3D::Cylindrical { .. }) { exact_cyl += 1; }
            }
        }
        (
            if err < 0.01 { "works" } else { "broken" }.to_string(),
            json!({"reported_vol": s.solid.volume_mm3, "analytic": analytic, "err_pct": err,
                   "mesh_vol": mesh, "mesh_err_pct": mesherr,
                   "cyl_faces": cyl, "exact_cyl_faces": exact_cyl,
                   "watertight": s.solid.is_watertight, "faces": s.solid.faces.len(),
                   "census": surface_census(&s.solid)}),
            "Z-axis through-bore: the specialised cylinder-in-box exact SSI path".into(),
        )
    });

    // -------- A4: horizontal bore (X axis) — does the exact path generalise? --
    probe("A4_horizontal_bore", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let c = k.create_cylinder(12.0, 100.0, [0.0, 40.0, 25.0], [1.0, 0.0, 0.0], "xbore").unwrap();
        let h = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "xbore").unwrap();
        let s = k.get_solid(h).unwrap();
        let analytic = 100.0 * 80.0 * 50.0 - std::f64::consts::PI * 144.0 * 100.0;
        let err = (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0;
        let mesh = mesh_volume(&s.solid);
        let mesherr = (mesh - analytic).abs() / analytic * 100.0;
        let mut exact_cyl = 0;
        if let Some(e) = &s.solid.exact_brep {
            for f in e.faces.values() {
                if matches!(f.surface, ExactSurface3D::Cylindrical { .. }) { exact_cyl += 1; }
            }
        }
        (
            if err < 0.01 { "works" } else if s.solid.is_watertight { "works-with-caveats" } else { "broken" }.to_string(),
            json!({"reported_vol": s.solid.volume_mm3, "analytic": analytic, "err_pct": err,
                   "mesh_vol": mesh, "mesh_err_pct": mesherr, "exact_cyl_faces": exact_cyl,
                   "watertight": s.solid.is_watertight, "faces": s.solid.faces.len(),
                   "census": surface_census(&s.solid)}),
            "X-axis through-bore in the same box: does the analytic path generalise off Z?".into(),
        )
    });

    // -------- A5: tolerance scaling — same shape at 1x / 10x ---------------
    probe("A5_tolerance_scaling", || {
        let mut rows = Vec::new();
        for scale in [1.0f64, 10.0, 100.0] {
            let k = HybridGeometryKernel::new();
            let (lx, ly, lz) = (100.0 * scale, 80.0 * scale, 50.0 * scale);
            let r = 12.0 * scale;
            let b = k.create_box(lx, ly, lz, "box").unwrap();
            let c = k.create_cylinder(r, lz, [lx / 2.0, ly / 2.0, 0.0], [0.0, 0.0, 1.0], "bore").unwrap();
            let h = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore").unwrap();
            let s = k.get_solid(h).unwrap();
            let analytic = lx * ly * lz - std::f64::consts::PI * r * r * lz;
            let err = (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0;
            rows.push(json!({"scale": scale, "err_pct": err,
                             "reported": s.solid.volume_mm3, "analytic": analytic}));
        }
        ("measured".to_string(), json!({"rows": rows}),
         "volume error of the same vertical-bore feature at 1x/10x/100x size".into())
    });

    // -------- A6: two crossing cylinders (non-coaxial) ---------------------
    probe("A6_cross_cylinders", || {
        let k = HybridGeometryKernel::new();
        let a = k.create_cylinder(20.0, 100.0, [-50.0, 0.0, 0.0], [1.0, 0.0, 0.0], "a").unwrap();
        let b = k.create_cylinder(20.0, 100.0, [0.0, 0.0, -50.0], [0.0, 0.0, 1.0], "b").unwrap();
        let h = k.boolean_op(a, b, ConstructiveOpKind::BooleanUnion, "cross").unwrap();
        let s = k.get_solid(h).unwrap();
        // analytic: two cylinders of radius r, length L, axes crossing perpendicularly
        let (r, l) = (20.0f64, 100.0f64);
        let analytic = 2.0 * std::f64::consts::PI * r * r * l - 2.0 * (8.0 / 3.0) * r.powi(3);
        let err = (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0;
        let mesh = mesh_volume(&s.solid);
        (
            if s.solid.is_watertight { "works-with-caveats" } else { "broken" }.to_string(),
            json!({"reported_vol": s.solid.volume_mm3, "mesh_vol": mesh, "analytic": analytic,
                   "err_pct": err, "mesh_err_pct": (mesh - analytic).abs() / analytic * 100.0,
                   "watertight": s.solid.is_watertight, "faces": s.solid.faces.len(),
                   "census": surface_census(&s.solid),
                   "has_exact_brep": s.solid.exact_brep.is_some()}),
            "union of two perpendicular cylinders: the classic non-analytic SSI case".into(),
        )
    });

    // -------- A7: fillet — true arc or faceted? ---------------------------
    probe("A7_fillet_one_edge", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let sel = sel_edges_within([50.0, 0.0, 50.0], 5.0);
        let before = k.get_solid(b).unwrap().solid.volume_mm3;
        let (h, warn) = k.apply_fillet(b, &sel, 5.0, "fillet").unwrap();
        let s = k.get_solid(h).unwrap();
        let analytic_removed = 100.0 * 5.0 * 5.0 * (1.0 - std::f64::consts::PI / 4.0);
        let removed = before - s.solid.volume_mm3;
        let mut cyl_r = Vec::new();
        for f in &s.solid.faces {
            if let AnalyticalSurface::Cylinder { radius, .. } = f.surface {
                cyl_r.push(radius);
            }
        }
        (
            if !cyl_r.is_empty() { "works".to_string() } else { "broken".to_string() },
            json!({"vol_before": before, "vol_after": s.solid.volume_mm3,
                   "removed": removed, "analytic_removed": analytic_removed,
                   "removed_err_pct": (removed - analytic_removed).abs() / analytic_removed * 100.0,
                   "cylinder_face_radii": cyl_r, "warning": warn.is_some(),
                   "faces": s.solid.faces.len(), "census": surface_census(&s.solid),
                   "watertight": s.solid.is_watertight}),
            "fillet r=5 on one straight box edge: is the new surface a CYLINDER (true arc) or PLANE facets?".into(),
        )
    });

    // -------- A8: fillet radius larger than the face ----------------------
    probe("A8_fillet_oversize", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let sel = sel_edges_within([50.0, 0.0, 50.0], 5.0);
        let (h, warn) = k.apply_fillet(b, &sel, 40.0, "fillet").unwrap();
        let s = k.get_solid(h).unwrap();
        (
            if warn.is_some() { "works-with-caveats" } else { "broken" }.to_string(),
            json!({"warning": warn.as_ref().map(|w| json!({
                        "requested": w.requested_value_mm, "fallback": w.fallback_value_mm,
                        "reason": w.reason})),
                   "vol": s.solid.volume_mm3, "watertight": s.solid.is_watertight,
                   "faces": s.solid.faces.len()}),
            "fillet r=40 on a 50 mm tall box edge — must fail loudly, not silently".into(),
        )
    });

    // -------- A9: chamfer silently clamped? -------------------------------
    probe("A9_chamfer_oversize", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let sel = sel_edges_within([50.0, 0.0, 50.0], 5.0);
        let before = k.get_solid(b).unwrap().solid.volume_mm3;
        let h = k.apply_chamfer(b, &sel, 40.0, "chamfer").unwrap();
        let s = k.get_solid(h).unwrap();
        let removed = before - s.solid.volume_mm3;
        let analytic_40 = 100.0 * 40.0 * 40.0 / 2.0;
        (
            if removed < analytic_40 * 0.85 { "caveat" } else { "works" }.to_string(),
            json!({"requested": 40.0, "analytic_removed_if_honoured": analytic_40,
                   "actual_removed": removed, "ratio": removed / analytic_40,
                   "faces": s.solid.faces.len(), "watertight": s.solid.is_watertight}),
            "chamfer 40 mm on a 50 mm tall edge: is the silent clamp reported anywhere?".into(),
        )
    });

    // -------- A10: shell + STEP export — does the exported file match? -----
    probe("A10_shell_step_export", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let open = sel_faces_axis_extreme([0.0, 0.0, 1.0], 1);
        let h = k.apply_shell(b, &open, 2.0, "shell").unwrap();
        let s = k.get_solid(h).unwrap();
        let analytic = 100.0 * 80.0 * 50.0 - 96.0 * 76.0 * 50.0;
        let shelled_vol = s.solid.volume_mm3;
        let shell_err = (shelled_vol - analytic).abs() / analytic * 100.0;
        let exact_is_base = s
            .solid
            .exact_brep
            .as_ref()
            .map(|e| {
                let mut plane = 0;
                for f in e.faces.values() {
                    if matches!(f.surface, ExactSurface3D::Plane { .. }) { plane += 1; }
                }
                json!({"faces": e.faces.len(), "planes": plane})
            })
            .unwrap_or(serde_json::Value::Null);
        let (stp, parsed, perr) = step_roundtrip(&s.solid);
        let rtw = parsed.as_ref().map(|e| {
            let back = tessellate_exact_brep_to_solid(e);
            json!({"vol": back.volume_mm3, "faces": back.faces.len(),
                   "census": exact_surface_census(e)})
        });
        let roundtrip_vol = rtw.as_ref().and_then(|v| v["vol"].as_f64()).unwrap_or(f64::NAN);
        let rt_err = ((roundtrip_vol - analytic) / analytic * 100.0).abs();
        (
            if rt_err < 1.0 { "works".to_string() } else { "BROKEN".to_string() },
            json!({"shelled_reported_vol": shelled_vol, "analytic_shell_vol": analytic,
                   "shell_err_pct": shell_err,
                   "shell_result_carries_exact_brep": exact_is_base,
                   "step_parse_error": perr,
                   "step_has_manifold": count(&stp, "MANIFOLD_SOLID_BREP"),
                   "step_has_faceted": count(&stp, "FACETED_BREP"),
                   "roundtrip": rtw, "roundtrip_vol_err_pct": rt_err}),
            "shell(2 mm, top open) then export to STEP then re-import: does the exported file \
             describe the shell or the original box?".into(),
        )
    });

    // -------- A11: STEP roundtrip of box-with-vertical-bore ---------------
    probe("A11_step_roundtrip_bore", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let c = k.create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore").unwrap();
        let h = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore").unwrap();
        let s = k.get_solid(h).unwrap();
        let analytic = 100.0 * 80.0 * 50.0 - std::f64::consts::PI * 144.0 * 50.0;
        let (stp, parsed, perr) = step_roundtrip(&s.solid);
        let back = parsed.as_ref().map(tessellate_exact_brep_to_solid);
        let rtv = back.as_ref().map(|b| b.volume_mm3).unwrap_or(f64::NAN);
        (
            if parsed.is_some() { "works" } else { "broken" }.to_string(),
            json!({"in_process_vol": s.solid.volume_mm3, "analytic": analytic,
                   "in_process_err_pct": (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0,
                   "parse_error": perr,
                   "roundtrip_vol": rtv,
                   "roundtrip_err_pct": ((rtv - analytic) / analytic * 100.0).abs(),
                   "manifold": count(&stp, "MANIFOLD_SOLID_BREP"),
                   "faceted": count(&stp, "FACETED_BREP"),
                   "pcurve": count(&stp, "PCURVE"),
                   "cyl_surface": count(&stp, "CYLINDRICAL_SURFACE"),
                   "back_census": back.as_ref().map(|b| surface_census(b)),
                   "parsed_census": parsed.as_ref().map(exact_surface_census)}),
            "vertical bore -> STEP -> re-import: analytic volume preserved and surface types kept?".into(),
        )
    });

    // -------- A12: STEP roundtrip of a plain cylinder ---------------------
    probe("A12_step_roundtrip_cyl", || {
        let k = HybridGeometryKernel::new();
        let h = k.create_cylinder(25.0, 60.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "cyl").unwrap();
        let s = k.get_solid(h).unwrap();
        let analytic = std::f64::consts::PI * 625.0 * 60.0;
        let (stp, parsed, perr) = step_roundtrip(&s.solid);
        let back = parsed.as_ref().map(tessellate_exact_brep_to_solid);
        let rtv = back.as_ref().map(|b| b.volume_mm3).unwrap_or(f64::NAN);
        (
            if parsed.is_some() { "works" } else { "broken" }.to_string(),
            json!({"analytic": analytic, "in_process_vol": s.solid.volume_mm3,
                   "parse_error": perr, "roundtrip_vol": rtv,
                   "roundtrip_err_pct": ((rtv - analytic) / analytic * 100.0).abs(),
                   "manifold": count(&stp, "MANIFOLD_SOLID_BREP"),
                   "faceted": count(&stp, "FACETED_BREP"),
                   "cyl_surface": count(&stp, "CYLINDRICAL_SURFACE"),
                   "circle": count(&stp, "CIRCLE("),
                   "parsed_census": parsed.as_ref().map(exact_surface_census)}),
            "bare cylinder -> STEP -> re-import".into(),
        )
    });

    // -------- A13: determinism (same model twice, byte compare) -----------
    probe("A13_determinism", || {
        let build = || -> String {
            let k = HybridGeometryKernel::new();
            let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
            let c = k.create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore").unwrap();
            let h = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore").unwrap();
            let s = k.get_solid(h).unwrap();
            let mut w = StepPart21Writer::new(false);
            w.compile_brep_solid_to_stp_string(&s.solid)
        };
        let a = build();
        let b = build();
        (
            if a == b { "works" } else { "broken" }.to_string(),
            json!({"identical": a == b, "len_a": a.len(), "len_b": b.len()}),
            "two fresh kernel instances, identical feature sequence, STEP byte equality".into(),
        )
    });

    // -------- A14: tangent boolean (tool touches, does not overlap) -------
    probe("A14_tangent_boolean", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        // cylinder exactly tangent to the y=0 plane, outside the box
        let c = k.create_cylinder(10.0, 50.0, [50.0, -10.0, 0.0], [0.0, 0.0, 1.0], "tan").unwrap();
        let h = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "tan").unwrap();
        let s = k.get_solid(h).unwrap();
        let base = 100.0 * 80.0 * 50.0;
        let err = (s.solid.volume_mm3 - base).abs() / base * 100.0;
        (
            if s.solid.is_watertight && err < 1e-6 { "works-with-caveats" } else { "broken" }.to_string(),
            json!({"vol": s.solid.volume_mm3, "expected": base, "err_pct": err,
                   "watertight": s.solid.is_watertight, "faces": s.solid.faces.len()}),
            "tangent (non-overlapping) subtract: the no-op boolean must not corrupt the solid".into(),
        )
    });

    // -------- A15: zero-thickness wall / coincident-face subtract ---------
    probe("A15_zero_wall", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        // second box sharing the y=80 plane exactly and extending outward -> tangent, no overlap
        let t = k.create_box(100.0, 80.0, 50.0, "t").unwrap();
        let tm = k.translate_solid(t, [0.0, 80.0, 0.0], "move").unwrap();
        let h = k.boolean_op(b, tm, ConstructiveOpKind::BooleanSubtract, "zero").unwrap();
        let s = k.get_solid(h).unwrap();
        let base = 400_000.0;
        (
            if s.solid.is_watertight { "works-with-caveats" } else { "broken" }.to_string(),
            json!({"vol": s.solid.volume_mm3, "expected": base,
                   "err_pct": (s.solid.volume_mm3 - base).abs() / base * 100.0,
                   "watertight": s.solid.is_watertight, "faces": s.solid.faces.len()}),
            "subtract a box that touches the base on exactly one face (zero-thickness wall)".into(),
        )
    });

    // -------- A16: self-intersecting (bow-tie) profile --------------------
    probe("A16_bowtie_profile", || {
        let k = HybridGeometryKernel::new();
        let bow = [[0.0, 0.0], [40.0, 40.0], [40.0, 0.0], [0.0, 40.0]];
        let res = k.extrude_polygon(&bow, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 20.0, 0.0, "bowtie");
        match res {
            Ok(h) => {
                let s = k.get_solid(h).unwrap();
                (
                    if s.solid.is_watertight { "works-with-caveats" } else { "broken" }.to_string(),
                    json!({"accepted": true, "vol": s.solid.volume_mm3,
                           "watertight": s.solid.is_watertight, "faces": s.solid.faces.len()}),
                    "extrude a self-intersecting bow-tie profile: is it rejected or silently accepted?".into(),
                )
            }
            Err(e) => (
                "works".to_string(),
                json!({"accepted": false, "error": e}),
                "self-intersecting profile rejected with a diagnostic".into(),
            ),
        }
    });

    // -------- A17: revolve -> cone / sphere / torus surfaces? -------------
    probe("A17_revolve_surfaces", || {
        let k = HybridGeometryKernel::new();
        // profile in (r,z): a straight chamfer edge revolved 360 makes a CONE frustum
        let prof = vec![[10.0, 0.0], [30.0, 0.0], [20.0, 30.0], [10.0, 30.0]];
        let h = k.revolve_profile(&prof, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 360.0, "rev").unwrap();
        let s = k.get_solid(h).unwrap();
        // Pappus analytic volume: outer shell minus inner bore, frustum via integrals
        let analytic = std::f64::consts::PI * (30.0f64.powi(2) * 30.0 - 10.0f64.powi(2) * 30.0)
            - std::f64::consts::PI * 30.0 * 30.0 * (30.0 - 20.0) / 3.0;
        // frustum between z=0 (r=30) and z=30 (r=20) has volume pi*h/3*(R^2+Rr+r^2); above formula is
        // a rough reference only, so we also report the surface census which is the real question.
        (
            if s.solid.is_watertight { "works" } else { "broken" }.to_string(),
            json!({"vol": s.solid.volume_mm3, "rough_analytic": analytic,
                   "census": surface_census(&s.solid),
                   "has_exact_brep": s.solid.exact_brep.is_some(),
                   "exact_census": s.solid.exact_brep.as_ref().map(exact_surface_census),
                   "faces": s.solid.faces.len()}),
            "revolve a trapezoid profile 360 deg: do CONE/CYLINDER/PLANE surfaces come out analytic?".into(),
        )
    });

    // -------- A18: sweep + loft ------------------------------------------
    probe("A18_sweep_loft", || {
        let k = HybridGeometryKernel::new();
        let prof = [[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
        let path = [[0.0, 0.0, 0.0], [0.0, 0.0, 30.0], [20.0, 0.0, 30.0], [20.0, 0.0, 60.0]];
        let sw = k.sweep_profile(&prof, &path, "sweep");
        let lf = k.loft_sections(
            &[
                vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]],
                vec![[0.0, 0.0, 20.0], [20.0, 0.0, 20.0], [20.0, 20.0, 20.0], [0.0, 20.0, 20.0]],
            ],
            "loft",
        );
        let mut rows = json!({});
        match sw {
            Ok(h) => {
                let s = k.get_solid(h).unwrap();
                rows["sweep"] = json!({"ok": true, "vol": s.solid.volume_mm3,
                    "watertight": s.solid.is_watertight, "faces": s.solid.faces.len()});
            }
            Err(e) => rows["sweep"] = json!({"ok": false, "error": e}),
        }
        match lf {
            Ok(h) => {
                let s = k.get_solid(h).unwrap();
                rows["loft"] = json!({"ok": true, "vol": s.solid.volume_mm3,
                    "watertight": s.solid.is_watertight, "faces": s.solid.faces.len()});
            }
            Err(e) => rows["loft"] = json!({"ok": false, "error": e}),
        }
        ("measured".to_string(), rows, "sweep a square along an L path; loft a 10x10 to a 20x20 section".into())
    });

    // -------- A19: mirrored curved part -> does it keep its exact B-Rep? --
    probe("A19_mirror_exact_brep", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let c = k.create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore").unwrap();
        let h = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore").unwrap();
        let before = k.get_solid(h).unwrap();
        let before_exact = before.solid.exact_brep.is_some();
        let m = k.mirror_solid(h, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], false, "mirror").unwrap();
        let after = k.get_solid(m).unwrap();
        let (stp, parsed, perr) = step_roundtrip(&after.solid);
        (
            if after.solid.exact_brep.is_some() { "works" } else { "caveat" }.to_string(),
            json!({"before_has_exact_brep": before_exact, "after_has_exact_brep": after.solid.exact_brep.is_some(),
                   "before_faces": before.solid.faces.len(), "after_faces": after.solid.faces.len(),
                   "step_manifold": count(&stp, "MANIFOLD_SOLID_BREP"),
                   "step_faceted": count(&stp, "FACETED_BREP"),
                   "parse_error": perr,
                   "after_vol": after.solid.volume_mm3,
                   "roundtrip_vol": parsed.as_ref().map(|e| tessellate_exact_brep_to_solid(e).volume_mm3)}),
            "mirror a bored box: does the mirrored body keep an exact B-Rep, and how does it export?".into(),
        )
    });

    // -------- A20: scale / timing — 200 sequentially booleaned parts ------
    probe("A20_scale_200_booleans", || {
        let k = HybridGeometryKernel::new();
        let base = k.create_box(300.0, 300.0, 20.0, "plate").unwrap();
        let mut cur = base;
        let t = Instant::now();
        let mut fails = 0;
        for i in 0..200 {
            let x = 10.0 + ((i % 20) as f64) * 14.0;
            let y = 10.0 + ((i / 20) as f64) * 28.0;
            let tool = k.create_cylinder(4.0, 20.0, [x, y, 0.0], [0.0, 0.0, 1.0], "hole").unwrap();
            match k.boolean_op(cur, tool, ConstructiveOpKind::BooleanSubtract, "hole") {
                Ok(n) => cur = n,
                Err(_) => fails += 1,
            }
        }
        let dt = t.elapsed().as_secs_f64();
        let s = k.get_solid(cur).unwrap();
        let analytic = 300.0 * 300.0 * 20.0 - 200.0 * std::f64::consts::PI * 16.0 * 20.0;
        (
            if fails == 0 && s.solid.is_watertight { "works-with-caveats" } else { "broken" }.to_string(),
            json!({"elapsed_s": dt, "per_boolean_ms": dt * 1000.0 / 200.0, "failures": fails,
                   "final_faces": s.solid.faces.len(), "watertight": s.solid.is_watertight,
                   "vol": s.solid.volume_mm3, "analytic": analytic,
                   "err_pct": (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0}),
            "200 sequential through-hole booleans on one plate: elapsed and final accuracy".into(),
        )
    });

    // -------- A21: shell thicker than half the wall ---------------------
    probe("A21_shell_too_thick", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let open = sel_faces_axis_extreme([0.0, 0.0, 1.0], 1);
        match k.apply_shell(b, &open, 30.0, "shell30") {
            Ok(h) => {
                let s = k.get_solid(h).unwrap();
                (
                    "caveat".to_string(),
                    json!({"vol": s.solid.volume_mm3, "watertight": s.solid.is_watertight,
                           "faces": s.solid.faces.len()}),
                    "shell 30 mm on a 100x80x50 box (more than half the short wall): accepted?".into(),
                )
            }
            Err(e) => (
                "works".to_string(),
                json!({"error": e}),
                "over-thick shell rejected with a diagnostic".into(),
            ),
        }
    });

    // -------- A22: unit annotation in the exported STEP ------------------
    probe("A22_step_scale", || {
        let k = HybridGeometryKernel::new();
        let h = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let s = k.get_solid(h).unwrap();
        let (stp, _, _) = step_roundtrip(&s.solid);
        (
            "measured".to_string(),
            json!({"has_si_unit": count(&stp, "SI_UNIT"),
                   "has_mm": count(&stp, ".MILLI."),
                   "lines": stp.lines().count(),
                   "bytes": stp.len()}),
            "unit declaration in the exported STEP header/context".into(),
        )
    });

    println!("\n================ END PROBE MATRIX ================\n");
}
