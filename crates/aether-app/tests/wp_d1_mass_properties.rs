//! WP-D1 (M07) — mass / density / world-origin inertia on the **product** surfaces.
//!
//! The audited defect (register M07 / CAPABILITY_AUDIT E32): the product had no mass-property
//! exit at all — no `mass_kg` / `density_kg_m3` / inertia on `ConstructiveStepSnapshot`, no MCP
//! tool, and therefore nothing the workbench could show or a script could check. The backend was
//! not the problem: the OCCT kernel already integrates second moments (`solid_metrics`,
//! `inertia_world_origin_unit_density`), it was simply never reachable through the product.
//!
//! These tests go through the real entry points only (MCP JSON-RPC over `POST /api/mcp` and the
//! workbench's `POST /api/evaluate`), so no private helper can be fixed in isolation:
//!
//! * `box_100x80x50_density7850_mass_3p14kg` — the acceptance case: 100 x 80 x 50 mm box at
//!   density 7850 kg/m³ has mass 3.14 kg within 1e-9 relative, and `/api/evaluate` snapshots carry
//!   the same mass/density/inertia fields (the server response is the product surface).
//! * `analytic_backend_inertia_is_none_with_reason` — the honesty path: the pure-Rust analytic
//!   backend has no second-moment integrator, so inertia must be `null` **with an explicit
//!   reason**, never an all-zero matrix (contract D5/D17).
//! * `default_material_density_is_disclosed_as_an_assumption` — with no material assigned the
//!   product uses the documented default (structural steel) but labels it `assumed_default`, so an
//!   assumption is never presented as a measurement (D17).
//! * `inertia_world_origin_consistent` (OCCT build) — an OCCT-owned body (forced through a true
//!   fillet, contract D16 #11) reports the world-origin inertia tensor in kg·m²; the closed-form
//!   tensor of the 100 x 80 x 50 box is checked both directly and through the parallel-axis
//!   theorem (`I_world = I_cm + m(|c|²·δ - c·cᵀ)`).
//!
//! Units are fixed by the engine contract: length mm, mass kg, density kg/m³, inertia kg·m²
//! (world origin, row-major symmetric 3x3).

use aether_app::server::LiveAppBackend;
use serde_json::{json, Value};

/// `100 x 80 x 50` mm box: `100*80*50 = 400_000` mm³.
const BOX_VOLUME_MM3: f64 = 400_000.0;
/// Steel-like density used by the acceptance case.
const DENSITY_KG_M3: f64 = 7_850.0;
/// Closed-form mass: `400_000 mm³ × 1e-9 m³/mm³ × 7850 kg/m³` (= 3.14 kg, the register's value;
/// written as the product so it is visibly derived, not a magic literal).
const BOX_MASS_KG: f64 = BOX_VOLUME_MM3 * 1e-9 * 7_850.0;
/// Plain analytic box — the box primitive is analytic-first in both builds.
const BOX_SOURCE: &str = "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);";

/// `POST /api/mcp` with one JSON-RPC request; returns the parsed response envelope.
fn rpc(backend: &LiveAppBackend, name: &str, args: Value) -> Value {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "tools/call",
        "params": { "name": name, "arguments": args }
    });
    let (status, content_type, body) =
        backend.dispatch_http("POST", "/api/mcp", serde_json::to_vec(&request).unwrap().as_slice());
    assert_eq!(status, 200, "{name}: POST /api/mcp answered HTTP {status}");
    assert_eq!(content_type, "application/json", "{name}: /api/mcp content type");
    serde_json::from_slice::<Value>(&body)
        .unwrap_or_else(|error| panic!("{name}: /api/mcp answered a non-JSON body: {error}"))
}

/// Calls one MCP tool through the real JSON-RPC channel and returns its `result` object.
fn call_tool(backend: &LiveAppBackend, name: &str, args: Value) -> Value {
    let response = rpc(backend, name, args);
    assert!(
        response.get("error").is_none(),
        "{name} answered a JSON-RPC error instead of a tool result: {response}"
    );
    response["result"].clone()
}

fn number(value: &Value, what: &str) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("{what} must be a number, got {value}"))
}

fn assert_rel_eq(actual: f64, expected: f64, rel_tol: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs();
    assert!(
        relative < rel_tol,
        "{what}: actual {actual:.15e}, expected {expected:.15e}, relative error {relative:.3e} \
         >= {rel_tol:.1e}"
    );
}

#[cfg(feature = "occt")]
fn matrix3(value: &Value, what: &str) -> [[f64; 3]; 3] {
    let rows = value
        .as_array()
        .unwrap_or_else(|| panic!("{what} must be a 3x3 array, got {value}"));
    assert_eq!(rows.len(), 3, "{what} must have 3 rows, got {rows:?}");
    let mut out = [[0.0_f64; 3]; 3];
    for (row, values) in rows.iter().enumerate() {
        let cols = values
            .as_array()
            .unwrap_or_else(|| panic!("{what}[{row}] must be an array, got {values}"));
        assert_eq!(cols.len(), 3, "{what}[{row}] must have 3 columns, got {cols:?}");
        for (col, value) in cols.iter().enumerate() {
            out[row][col] = number(value, &format!("{what}[{row}][{col}]"));
        }
    }
    out
}

#[test]
fn box_100x80x50_density7850_mass_3p14kg() {
    let backend = LiveAppBackend::new();

    // 1) Evaluate the acceptance box with the material density assigned to the workspace. The
    //    assignment travels through the same tool the workbench calls.
    let applied = call_tool(
        &backend,
        "aether_apply_code_patch",
        json!({ "source_code": BOX_SOURCE, "density_kg_m3": DENSITY_KG_M3 }),
    );
    assert_eq!(
        applied["supported"], true,
        "evaluating the acceptance box failed: {applied}"
    );

    // 2) The mass-property exit reads the active solid back from the owning backend.
    let props = call_tool(&backend, "aether_mass_properties", json!({}));
    assert_eq!(props["supported"], true, "aether_mass_properties failed: {props}");
    assert_eq!(props["status"], "ok");
    assert_eq!(props["source"], "kernel");
    assert_eq!(props["units"]["mass"], "kg");
    assert_eq!(props["units"]["density"], "kg/m^3");
    assert_eq!(props["units"]["length"], "mm");
    assert_eq!(props["units"]["inertia"], "kg*m^2");

    assert_rel_eq(
        number(&props["volume_mm3"], "volume_mm3"),
        BOX_VOLUME_MM3,
        1e-9,
        "box volume_mm3",
    );
    assert_rel_eq(
        number(&props["density_kg_m3"], "density_kg_m3"),
        DENSITY_KG_M3,
        1e-15,
        "assigned density_kg_m3",
    );
    assert_eq!(
        props["density_source"], "workspace_assignment",
        "an explicitly assigned density must be labelled as such: {props}"
    );
    assert_rel_eq(
        number(&props["mass_kg"], "mass_kg"),
        BOX_MASS_KG,
        1e-9,
        "box mass_kg at 7850 kg/m^3",
    );
    let centroid = props["centroid_mm"]
        .as_array()
        .unwrap_or_else(|| panic!("centroid_mm must be an array, got {}", props["centroid_mm"]));
    assert_eq!(centroid.len(), 3, "centroid_mm must have 3 components");
    for (axis, expected) in [50.0_f64, 40.0, 25.0].into_iter().enumerate() {
        let actual = number(&centroid[axis], &format!("centroid_mm[{axis}]"));
        assert!(
            (actual - expected).abs() <= 1e-9,
            "centroid_mm[{axis}]: actual {actual:.12}, expected {expected:.1}"
        );
    }
    println!(
        "T-WP-D1-A1 aether_mass_properties: volume={} mm3 density={} kg/m3 mass={} kg centroid={:?}",
        number(&props["volume_mm3"], "volume"),
        number(&props["density_kg_m3"], "density"),
        number(&props["mass_kg"], "mass"),
        centroid
    );

    // 3) The workbench response must carry the same fields: `/api/evaluate` snapshots are the
    //    product surface the GUI reads, and they are serialized straight from the snapshot struct.
    let (status, content_type, body) = backend.dispatch_http(
        "POST",
        "/api/evaluate",
        serde_json::to_vec(&json!({ "source_code": BOX_SOURCE }))
            .unwrap()
            .as_slice(),
    );
    assert_eq!(
        status,
        200,
        "POST /api/evaluate -> {status}: {}",
        String::from_utf8_lossy(&body)
    );
    assert_eq!(content_type, "application/json");
    let evaluation: Value =
        serde_json::from_slice(&body).unwrap_or_else(|error| panic!("/api/evaluate must be JSON: {error}"));
    let snapshot = &evaluation["snapshots"][0];
    assert!(
        snapshot.get("mass_kg").is_some(),
        "the server response snapshot must carry mass_kg: {snapshot}"
    );
    assert!(
        snapshot.get("density_kg_m3").is_some(),
        "the server response snapshot must carry density_kg_m3: {snapshot}"
    );
    assert!(
        snapshot.get("inertia_world_origin_kg_m2").is_some(),
        "the server response snapshot must carry inertia_world_origin_kg_m2: {snapshot}"
    );
    assert_rel_eq(
        number(&snapshot["mass_kg"], "snapshot mass_kg"),
        BOX_MASS_KG,
        1e-9,
        "snapshot mass_kg at 7850 kg/m^3",
    );
    assert_rel_eq(
        number(&snapshot["density_kg_m3"], "snapshot density_kg_m3"),
        DENSITY_KG_M3,
        1e-15,
        "snapshot density_kg_m3",
    );
    // The analytic backend cannot integrate second moments; the snapshot must say so instead of
    // presenting an all-zero tensor as if it were a measurement (contract D5/D17).
    assert!(
        snapshot["inertia_world_origin_kg_m2"].is_null(),
        "the analytic backend must report snapshot inertia as null, got {}",
        snapshot["inertia_world_origin_kg_m2"]
    );
    assert!(
        snapshot["inertia_components_kg_m2"].is_null(),
        "the analytic snapshot must not fabricate a flat inertia vector: {snapshot}"
    );
    assert_eq!(
        snapshot["mass_property_accuracy"], "AnalyticVolumeOnly",
        "snapshot accuracy tag: {snapshot}"
    );
    assert_eq!(
        snapshot["density_source"], "Assigned",
        "an explicitly assigned density must be labelled Assigned: {snapshot}"
    );
    assert!(
        snapshot["mass_property_note"].as_str().map(str::is_empty) == Some(false),
        "the analytic snapshot must explain why inertia is unavailable: {snapshot}"
    );
    println!(
        "T-WP-D1-A2 /api/evaluate snapshot: mass={} kg density={} kg/m3 inertia=null accuracy={}",
        number(&snapshot["mass_kg"], "snapshot mass"),
        number(&snapshot["density_kg_m3"], "snapshot density"),
        snapshot["mass_property_accuracy"]
    );
}

#[test]
fn analytic_backend_inertia_is_none_with_reason() {
    let backend = LiveAppBackend::new();
    let applied = call_tool(
        &backend,
        "aether_apply_code_patch",
        json!({ "source_code": BOX_SOURCE, "density_kg_m3": DENSITY_KG_M3 }),
    );
    assert_eq!(applied["supported"], true, "evaluating the box failed: {applied}");

    let props = call_tool(&backend, "aether_mass_properties", json!({}));
    assert_eq!(props["supported"], true, "aether_mass_properties failed: {props}");
    // Mass needs only volume × density, so the analytic backend *can* answer it exactly.
    assert_rel_eq(
        number(&props["mass_kg"], "mass_kg"),
        BOX_MASS_KG,
        1e-9,
        "analytic mass_kg",
    );
    // Inertia needs second moments, which the analytic kernel does not integrate: `null` + reason,
    // never a zero matrix that downstream code would read as a legal answer (contract D5).
    assert!(
        props["inertia_world_origin_kg_m2"].is_null(),
        "the analytic backend must not fabricate an inertia tensor, got {}",
        props["inertia_world_origin_kg_m2"]
    );
    assert!(
        props["inertia_components_kg_m2"].is_null(),
        "the flat six-component form must be null whenever the tensor is: {props}"
    );
    let reason = props["inertia_unavailable_reason"]
        .as_str()
        .unwrap_or_else(|| panic!("inertia must carry an explicit reason: {props}"));
    assert!(
        reason.to_ascii_lowercase().contains("inertia"),
        "the reason must name inertia: {reason}"
    );
    assert_eq!(
        props["accuracy"]["source"], "AnalyticVolumeOnly",
        "accuracy source: {props}"
    );
    println!("T-WP-D1-A3 analytic inertia honesty: {reason}");
}

#[test]
fn default_material_density_is_disclosed_as_an_assumption() {
    let backend = LiveAppBackend::new();
    let applied = call_tool(
        &backend,
        "aether_apply_code_patch",
        json!({ "source_code": BOX_SOURCE }),
    );
    assert_eq!(applied["supported"], true, "evaluating the box failed: {applied}");

    // No material is assigned. The product still answers (the documented default material is
    // structural steel) but it MUST label the number as an assumption, never as a measurement
    // (contract D17): density_source=assumed_default plus a non-empty density_note.
    let assumed = call_tool(&backend, "aether_mass_properties", json!({}));
    assert_eq!(assumed["supported"], true, "aether_mass_properties failed: {assumed}");
    assert_eq!(
        assumed["density_source"], "assumed_default",
        "an unassigned material must be reported as an assumption: {assumed}"
    );
    let note = assumed["density_note"].as_str().unwrap_or("");
    assert!(
        note.to_ascii_lowercase().contains("assum"),
        "the assumed default must be disclosed in words: {note}"
    );
    assert_eq!(
        assumed["accuracy"]["density"],
        "documented default material assumed (structural steel, 7850 kg/m^3) — an assumption, not a measurement",
        "the accuracy block must carry the density provenance: {assumed}"
    );
    assert_rel_eq(
        number(&assumed["density_kg_m3"], "assumed density_kg_m3"),
        7_850.0,
        1e-15,
        "documented default density",
    );
    assert_rel_eq(
        number(&assumed["mass_kg"], "assumed mass_kg"),
        BOX_MASS_KG,
        1e-9,
        "mass at the documented default density",
    );
    assert!(
        assumed["inertia_world_origin_kg_m2"].is_null(),
        "the analytic backend still cannot answer inertia: {assumed}"
    );
    println!(
        "T-WP-D1-A4 default material disclosure: source={} note={}",
        assumed["density_source"], note
    );

    // An explicit assignment replaces the assumption everywhere: in the tool payload and in the
    // `/api/evaluate` snapshot payload (`density_source: "Assigned"`).
    const ALUMINIUM: f64 = 2_700.0;
    let applied = call_tool(
        &backend,
        "aether_apply_code_patch",
        json!({ "source_code": BOX_SOURCE, "density_kg_m3": ALUMINIUM }),
    );
    assert_eq!(
        applied["supported"], true,
        "re-evaluating with a density failed: {applied}"
    );
    let assigned = call_tool(&backend, "aether_mass_properties", json!({}));
    assert_eq!(assigned["density_source"], "workspace_assignment", "{}", assigned);
    assert_rel_eq(
        number(&assigned["density_kg_m3"], "assigned density_kg_m3"),
        ALUMINIUM,
        1e-15,
        "assigned density",
    );
    assert_rel_eq(
        number(&assigned["mass_kg"], "assigned mass_kg"),
        BOX_VOLUME_MM3 * 1e-9 * ALUMINIUM,
        1e-9,
        "mass at the assigned density",
    );

    let (status, _, body) = backend.dispatch_http(
        "POST",
        "/api/evaluate",
        serde_json::to_vec(&json!({ "source_code": BOX_SOURCE }))
            .unwrap()
            .as_slice(),
    );
    assert_eq!(status, 200, "POST /api/evaluate -> {status}");
    let evaluation: Value = serde_json::from_slice(&body).expect("/api/evaluate must be JSON");
    let snapshot = &evaluation["snapshots"][0];
    assert_eq!(
        snapshot["density_source"], "Assigned",
        "an explicitly assigned density must be labelled Assigned in the snapshot: {snapshot}"
    );
    assert_rel_eq(
        number(&snapshot["mass_kg"], "snapshot mass_kg"),
        BOX_VOLUME_MM3 * 1e-9 * ALUMINIUM,
        1e-9,
        "snapshot mass at the assigned density",
    );
    println!(
        "T-WP-D1-A5 assigned density override: {} kg/m^3 -> {} kg (snapshot source={})",
        ALUMINIUM,
        number(&snapshot["mass_kg"], "snapshot mass"),
        snapshot["density_source"]
    );
}

#[test]
fn density_argument_and_null_reset_are_honoured() {
    let backend = LiveAppBackend::new();
    let applied = call_tool(
        &backend,
        "aether_apply_code_patch",
        json!({ "source_code": BOX_SOURCE }),
    );
    assert_eq!(applied["supported"], true, "evaluating the box failed: {applied}");

    // 1) A per-call `density_kg_m3` argument is honoured and labelled `argument`.
    let by_argument = call_tool(&backend, "aether_mass_properties", json!({ "density_kg_m3": 2_700.0 }));
    assert_eq!(by_argument["supported"], true, "{}", by_argument);
    assert_eq!(by_argument["density_source"], "argument", "{}", by_argument);
    assert_rel_eq(
        number(&by_argument["density_kg_m3"], "argument density"),
        2_700.0,
        1e-15,
        "per-call density argument",
    );
    assert_rel_eq(
        number(&by_argument["mass_kg"], "argument mass"),
        BOX_VOLUME_MM3 * 1e-9 * 2_700.0,
        1e-9,
        "mass at the per-call density argument",
    );

    // 2) A non-physical argument is refused without producing a number.
    let invalid = call_tool(&backend, "aether_mass_properties", json!({ "density_kg_m3": -5.0 }));
    assert_eq!(invalid["supported"], false, "{}", invalid);
    assert!(
        invalid.get("mass_kg").is_none(),
        "a refused density must not leave a mass behind: {invalid}"
    );

    // 3) `density_kg_m3: null` on the evaluation resets the explicit assignment back to the
    //    documented default material — and the snapshot says so (the DAG cache is invalidated).
    let applied = call_tool(
        &backend,
        "aether_apply_code_patch",
        json!({ "source_code": BOX_SOURCE, "density_kg_m3": 2_700.0 }),
    );
    assert_eq!(applied["supported"], true, "assigning a density failed: {applied}");
    let assigned = call_tool(&backend, "aether_mass_properties", json!({}));
    assert_eq!(assigned["density_source"], "workspace_assignment", "{}", assigned);

    let applied = call_tool(
        &backend,
        "aether_apply_code_patch",
        json!({ "source_code": BOX_SOURCE, "density_kg_m3": Value::Null }),
    );
    assert_eq!(applied["supported"], true, "null density reset failed: {applied}");
    let reset = call_tool(&backend, "aether_mass_properties", json!({}));
    assert_eq!(reset["density_source"], "assumed_default", "{}", reset);
    assert_rel_eq(
        number(&reset["density_kg_m3"], "reset density"),
        7_850.0,
        1e-15,
        "null reset restores the documented default density",
    );
    assert_rel_eq(
        number(&reset["mass_kg"], "reset mass"),
        BOX_MASS_KG,
        1e-9,
        "null reset restores the default-material mass",
    );

    let (status, _, body) = backend.dispatch_http(
        "POST",
        "/api/evaluate",
        serde_json::to_vec(&json!({ "source_code": BOX_SOURCE }))
            .unwrap()
            .as_slice(),
    );
    assert_eq!(status, 200, "POST /api/evaluate -> {status}");
    let evaluation: Value = serde_json::from_slice(&body).expect("/api/evaluate must be JSON");
    let snapshot = &evaluation["snapshots"][0];
    assert_eq!(
        snapshot["density_source"], "AssumedDefault",
        "after a null reset the snapshot must fall back to the labelled default: {snapshot}"
    );
    println!(
        "T-WP-D1-A6 density argument/null reset: argument={} null->{} kg/m^3 ({} kg)",
        number(&by_argument["density_kg_m3"], "argument density"),
        number(&reset["density_kg_m3"], "reset density"),
        number(&reset["mass_kg"], "reset mass")
    );
}

// ============================================================================
// OCCT build: the real B-Rep mass properties (contract D16 #16, D5)
// ============================================================================
#[cfg(feature = "occt")]
mod occt {
    use super::*;
    use aether_kernel::auto_kernel::BackendKind;
    use std::sync::{Mutex, MutexGuard};

    /// Serialises the OCCT calls of this test binary.
    ///
    /// OCCT's process-global initialisation is not safe to run from two threads at once; the
    /// default multi-threaded harness raced and aborted with `STATUS_HEAP_CORRUPTION` on another
    /// OCCT-bearing binary (`aether-kernel --test auto_kernel`). The product kernel is a
    /// single-threaded component, so these tests take the same lock the other OCCT suites use.
    static OCCT_LOCK: Mutex<()> = Mutex::new(());

    fn occt_lock() -> MutexGuard<'static, ()> {
        OCCT_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// `box` + a true rolling-ball fillet. The fillet routes to OCCT (contract D16 #11), so the
    /// final handle is OCCT-owned; a pristine box would stay analytic-owned and have no inertia.
    ///
    /// `r = 0.001 mm` keeps the geometric perturbation negligible: the four `axis_max(+Z)` edges
    /// (2x100 + 2x80 = 360 mm) remove at most `360*(r^2 - pi*r^2/4) = 7.726e-5 mm^3`, i.e.
    /// `1.93e-10` of the box volume and at most `1.1e-9` of the smallest world-origin second
    /// moment — below the inertia tolerance used below (1e-8), which is itself documented in
    /// `docs/evidence/waves/WP-D1/REPORT.md`.
    const TINY_FILLET_SOURCE: &str = "let body = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    \
        |> fillet(target = edges(convex && axis_max(+Z)), radius = 0.001mm);";

    /// Box extents converted to metres, in `x, y, z` order.
    const A: f64 = 0.1;
    const B: f64 = 0.08;
    const C: f64 = 0.05;
    /// Closed-form mass at 7850 kg/m³, kg.
    const M: f64 = BOX_MASS_KG;
    /// Box centroid in metres.
    const CENTROID_M: [f64; 3] = [0.05, 0.04, 0.025];
    /// Second-moment tolerance for the OCCT B-Rep integration (see `TINY_FILLET_SOURCE`).
    const INERTIA_REL_TOL: f64 = 1e-8;

    fn inertia_of(props: &Value) -> [[f64; 3]; 3] {
        matrix3(&props["inertia_world_origin_kg_m2"], "inertia_world_origin_kg_m2")
    }

    /// `I_cm` of a solid box: diagonal `m*(b²+c²)/12` etc., no products of inertia.
    fn closed_form_centroidal(mass: f64) -> [[f64; 3]; 3] {
        [
            [mass * (B * B + C * C) / 12.0, 0.0, 0.0],
            [0.0, mass * (A * A + C * C) / 12.0, 0.0],
            [0.0, 0.0, mass * (A * A + B * B) / 12.0],
        ]
    }

    /// Parallel-axis theorem: `I_world = I_cm + m*(|c|²·δ_ij - c_i·c_j)`.
    fn translated_to_world(centroidal: [[f64; 3]; 3], mass: f64, c: [f64; 3]) -> [[f64; 3]; 3] {
        let radius_sq: f64 = c.iter().map(|value| value * value).sum();
        let mut world = centroidal;
        for row in 0..3 {
            for col in 0..3 {
                world[row][col] += mass * ((if row == col { radius_sq } else { 0.0 }) - c[row] * c[col]);
            }
        }
        world
    }

    #[test]
    fn inertia_world_origin_consistent() {
        let _serial = occt_lock();
        let backend = LiveAppBackend::new();
        let applied = call_tool(
            &backend,
            "aether_apply_code_patch",
            json!({ "source_code": TINY_FILLET_SOURCE, "density_kg_m3": DENSITY_KG_M3 }),
        );
        assert_eq!(applied["supported"], true, "evaluating box+fillet failed: {applied}");

        // The whole point of the fillet is OCCT ownership (contract D10 allows read-only
        // diagnostics): a box without it would be analytic-owned and could not answer inertia.
        {
            let server = backend.mcp.lock().expect("MCP state lock");
            let handle = server
                .state
                .last_final_handle
                .expect("a successful evaluation must produce a final handle");
            assert_eq!(
                server.state.kernel.backend_of(handle),
                Some(BackendKind::Occt),
                "the true fillet must leave the final handle OCCT-owned (handle {handle})"
            );
        }

        let props = call_tool(&backend, "aether_mass_properties", json!({}));
        assert_eq!(props["supported"], true, "aether_mass_properties failed: {props}");
        assert_eq!(
            props["accuracy"]["source"], "BrepIntegration",
            "an OCCT-owned body must report B-Rep integration as the accuracy source: {props}"
        );
        assert!(
            props["inertia_unavailable_reason"].is_null(),
            "a computed inertia must not carry an unavailable reason: {props}"
        );
        assert_rel_eq(
            number(&props["volume_mm3"], "volume_mm3"),
            BOX_VOLUME_MM3,
            1e-9,
            "OCCT B-Rep box volume_mm3",
        );
        assert_rel_eq(number(&props["mass_kg"], "mass_kg"), M, 1e-9, "OCCT box mass_kg");

        let measured = inertia_of(&props);

        // The flat six-component form is the machine-checkable projection of the same tensor; it
        // must be present (not null) and agree with the 3x3 field component by component.
        let flat = props["inertia_components_kg_m2"]
            .as_array()
            .unwrap_or_else(|| panic!("inertia_components_kg_m2 must be a 6-element array: {props}"));
        assert_eq!(flat.len(), 6, "flat inertia must have 6 components: {props}");
        let flat_expected = [
            measured[0][0],
            measured[1][1],
            measured[2][2],
            measured[0][1],
            measured[0][2],
            measured[1][2],
        ];
        for (index, expected) in flat_expected.iter().enumerate() {
            assert_rel_eq(
                number(&flat[index], &format!("inertia_components_kg_m2[{index}]")),
                *expected,
                1e-15,
                &format!("flat inertia component {index} vs the 3x3 tensor"),
            );
        }

        // (a) Closed form in world coordinates: for a box spanning [0,a]x[0,b]x[0,c],
        //     Ixx = m(b²+c²)/3, Iyy = m(a²+c²)/3, Izz = m(a²+b²)/3 and
        //     Ixy = -m·a·b/4, Ixz = -m·a·c/4, Iyz = -m·b·c/4.
        let world_closed_form = [
            [M * (B * B + C * C) / 3.0, -M * A * B / 4.0, -M * A * C / 4.0],
            [-M * A * B / 4.0, M * (A * A + C * C) / 3.0, -M * B * C / 4.0],
            [-M * A * C / 4.0, -M * B * C / 4.0, M * (A * A + B * B) / 3.0],
        ];
        for row in 0..3 {
            for col in 0..3 {
                assert_rel_eq(
                    measured[row][col],
                    world_closed_form[row][col],
                    INERTIA_REL_TOL,
                    &format!("world-origin inertia[{row}][{col}] (closed form)"),
                );
            }
        }
        // Symmetry is part of the tensor contract, not an accident of the closed form.
        for (row, measured_row) in measured.iter().enumerate() {
            for (col, upper) in measured_row.iter().enumerate().skip(row + 1) {
                assert_rel_eq(
                    *upper,
                    measured[col][row],
                    1e-15,
                    &format!("inertia symmetry [{row}][{col}] vs [{col}][{row}]"),
                );
            }
        }

        // (b) Parallel-axis check: translating the *centroidal* closed-form tensor to the world
        //     origin must reproduce the measured world-origin tensor, and inverting the same
        //     theorem on the measured tensor must reproduce the centroidal closed form. This is
        //     the relation the register's acceptance criterion asks for, verified in both
        //     directions instead of restating one formula twice.
        let centroidal = closed_form_centroidal(M);
        let parallel_axis_expected = translated_to_world(centroidal, M, CENTROID_M);
        for row in 0..3 {
            for col in 0..3 {
                assert_rel_eq(
                    measured[row][col],
                    parallel_axis_expected[row][col],
                    INERTIA_REL_TOL,
                    &format!("world-origin inertia[{row}][{col}] (parallel-axis theorem)"),
                );
            }
        }
        let inverse_parallel_axis = translated_to_world(measured, -M, CENTROID_M);
        for row in 0..3 {
            for col in 0..3 {
                let actual = inverse_parallel_axis[row][col];
                let expected = centroidal[row][col];
                // The measured tensor is an integration result, so the products of inertia that
                // are analytically zero come back as ~1e-12 kg*m^2, not as exact zeros: compare
                // with an absolute floor instead of a relative error against 0.
                assert!(
                    (actual - expected).abs() <= 1e-10,
                    "centroidal inertia[{row}][{col}] after removing the parallel-axis term: \
                     actual {actual:.15e}, expected {expected:.15e} (absolute tolerance 1e-10 kg*m^2)"
                );
            }
        }

        // The `/api/evaluate` snapshot is the product surface a Gate-S-style evaluator reads: the
        // flat six-component vector must be there as well (evaluate-only, no MCP step needed).
        let (status, _, body) = backend.dispatch_http(
            "POST",
            "/api/evaluate",
            serde_json::to_vec(&json!({ "source_code": TINY_FILLET_SOURCE }))
                .unwrap()
                .as_slice(),
        );
        assert_eq!(status, 200, "POST /api/evaluate -> {status}");
        let evaluation: Value = serde_json::from_slice(&body).expect("/api/evaluate must be JSON");
        let snapshot = &evaluation["snapshots"][1];
        let snapshot_flat = snapshot["inertia_components_kg_m2"]
            .as_array()
            .unwrap_or_else(|| panic!("snapshot inertia_components_kg_m2 must be a 6-element array: {snapshot}"));
        assert_eq!(
            snapshot_flat.len(),
            6,
            "snapshot flat inertia must have 6 components: {snapshot}"
        );
        for (index, expected) in world_closed_form
            .iter()
            .enumerate()
            .flat_map(|(row, values)| values.iter().enumerate().map(move |(col, value)| ((row, col), value)))
        {
            // Only the six independent entries exist in the flat form.
            let flat_index = match index {
                (0, 0) => 0,
                (1, 1) => 1,
                (2, 2) => 2,
                (0, 1) => 3,
                (0, 2) => 4,
                (1, 2) => 5,
                _ => continue,
            };
            assert_rel_eq(
                number(
                    &snapshot_flat[flat_index],
                    &format!("snapshot inertia_components[{flat_index}]"),
                ),
                *expected,
                INERTIA_REL_TOL,
                &format!("evaluate snapshot flat inertia component {flat_index} vs closed form"),
            );
        }

        println!(
            "T-WP-D1-B1 OCCT world-origin inertia (kg*m^2): Ixx={:.15e} Iyy={:.15e} Izz={:.15e} \
             Ixy={:.15e} Ixz={:.15e} Iyz={:.15e}",
            measured[0][0], measured[1][1], measured[2][2], measured[0][1], measured[0][2], measured[1][2]
        );
        println!(
            "T-WP-D1-B2 closed-form (kg*m^2):           Ixx={:.15e} Iyy={:.15e} Izz={:.15e} \
             Ixy={:.15e} Ixz={:.15e} Iyz={:.15e}",
            world_closed_form[0][0],
            world_closed_form[1][1],
            world_closed_form[2][2],
            world_closed_form[0][1],
            world_closed_form[0][2],
            world_closed_form[1][2]
        );
    }

    #[test]
    fn occt_workspace_still_reports_analytic_inertia_as_unavailable() {
        let _serial = occt_lock();
        // Negative control: an OCCT build does not magically give analytic-owned handles inertia.
        // A pristine box is analytic-first, so the same tool must keep answering `null` + reason.
        let backend = LiveAppBackend::new();
        let applied = call_tool(
            &backend,
            "aether_apply_code_patch",
            json!({ "source_code": BOX_SOURCE, "density_kg_m3": DENSITY_KG_M3 }),
        );
        assert_eq!(applied["supported"], true, "evaluating the box failed: {applied}");

        let props = call_tool(&backend, "aether_mass_properties", json!({}));
        assert_eq!(props["supported"], true, "aether_mass_properties failed: {props}");
        assert_rel_eq(
            number(&props["mass_kg"], "mass_kg"),
            M,
            1e-9,
            "analytic mass in OCCT build",
        );
        assert!(
            props["inertia_world_origin_kg_m2"].is_null(),
            "an analytic-owned handle has no inertia in any build, got {}",
            props["inertia_world_origin_kg_m2"]
        );
        assert!(
            props["inertia_unavailable_reason"].as_str().map(str::is_empty) == Some(false),
            "the analytic inertia absence must be explained: {props}"
        );
        println!(
            "T-WP-D1-B3 OCCT-build negative control: analytic-owned box inertia={} reason={}",
            props["inertia_world_origin_kg_m2"], props["inertia_unavailable_reason"]
        );
    }
}
