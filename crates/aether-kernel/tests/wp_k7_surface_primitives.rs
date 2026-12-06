//! WP-K7: closed analytic **surface primitives** — sphere / cone (frustum & apex) / torus
//! (contract v3.5 D18; register R21 and M12 "half": user-reachable surface primitives).
//!
//! The three witness tests are the required completion criteria:
//!
//! * [`sphere_volume_matches_closed_form`] — the ball volume is `4/3*pi*r^3` on **both** backends
//!   to rel 1e-6: the analytic backend integrates its exact analytic surface (and carries the
//!   closed form of the represented sphere), the OCCT backend integrates the B-Rep OCCT built
//!   (`BRepGProp`), so the two numbers are independent witnesses of the same closed form.
//! * [`cone_torus_step_is_analytic`] — a cone/frustum and a torus enclose
//!   `pi*h*(r1^2+r1*r2+r2^2)/3` and `2*pi^2*R*r^2`; their STEP export is an analytic
//!   `MANIFOLD_SOLID_BREP` with `CONICAL_SURFACE` / `TOROIDAL_SURFACE` faces (never only a
//!   `FACETED_BREP`), and the re-parsed body measures the same volume.
//! * [`surface_primitives_normals_are_correct`] — the G1/G2 derivative channels are measurable to
//!   1e-6: sphere normal is exactly radial, cone normal makes the cone half-angle with the axis,
//!   torus normal is the analytic `cos(v)*radial + sin(v)*axis`, and the Gaussian / principal
//!   curvatures match their closed forms.
//!
//! Illegal parameters are explicit `Err` (never a degenerate body), and the DSL exposes all three
//! primitives through the product kernel. The OCCT half of each witness lives behind
//! `--features occt` because that is the only build in which the OCCT backend is linked.

use aether_contracts::{GeometryKernelTrait, SurfaceTypeTag};
use aether_kernel::brep::AnalyticalSurface;
use aether_kernel::tessellator::HybridGeometryKernel;
use nalgebra::Vector3;

/// Contract tolerance for every volume witness (both backends).
const REL: f64 = 1e-6;
/// Curvature channels are closed-form, so they may be asserted much tighter than the volume.
const CURV_REL: f64 = 1e-9;

fn assert_rel(actual: f64, expected: f64, tol: f64, what: &str) {
    let scale = expected.abs().max(1.0);
    let rel = (actual - expected).abs() / scale;
    assert!(
        rel <= tol,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, rel={rel:.3e} > {tol:.1e}"
    );
}

fn sphere_volume(r: f64) -> f64 {
    4.0 / 3.0 * std::f64::consts::PI * r * r * r
}
fn cone_volume(r1: f64, r2: f64, h: f64) -> f64 {
    std::f64::consts::PI * h * (r1 * r1 + r1 * r2 + r2 * r2) / 3.0
}
fn torus_volume(major: f64, minor: f64) -> f64 {
    2.0 * std::f64::consts::PI * std::f64::consts::PI * major * minor * minor
}

/// Unit vector from `from` to `to`.
fn unit(from: [f64; 3], to: [f64; 3]) -> [f64; 3] {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    [d[0] / n, d[1] / n, d[2] / n]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Radial direction at azimuth `u` about the given axis (independent re-derivation from the one in
/// `brep.rs`: it uses the same documented `+X` hint rule, so it is the same reference frame but a
/// separate expression).
fn radial(u: f64, axis: [f64; 3]) -> [f64; 3] {
    let ax = {
        let n = dot(axis, axis).sqrt();
        [axis[0] / n, axis[1] / n, axis[2] / n]
    };
    let hint = if ax[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let hd = dot(hint, ax);
    let mut x = [hint[0] - ax[0] * hd, hint[1] - ax[1] * hd, hint[2] - ax[2] * hd];
    let xn = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
    x = [x[0] / xn, x[1] / xn, x[2] / xn];
    let y = [
        ax[1] * x[2] - ax[2] * x[1],
        ax[2] * x[0] - ax[0] * x[2],
        ax[0] * x[1] - ax[1] * x[0],
    ];
    [
        x[0] * u.cos() + y[0] * u.sin(),
        x[1] * u.cos() + y[1] * u.sin(),
        x[2] * u.cos() + y[2] * u.sin(),
    ]
}

// ---------------------------------------------------------------------------
// Criterion 1: sphere volume == 4/3*pi*r^3 on both backends (rel 1e-6)
// ---------------------------------------------------------------------------

#[test]
fn sphere_volume_matches_closed_form() {
    // ---- analytic backend: exact analytic surface, closed-form volume -------------------
    let kernel = HybridGeometryKernel::new();
    // Radius/centre sweeps (one case translated off the origin so a placement bug cannot hide).
    let cases: [(f64, [f64; 3]); 4] = [
        (1.0, [0.0, 0.0, 0.0]),
        (12.5, [3.0, -4.0, 5.0]),
        (30.0, [0.0, 0.0, 0.0]),
        (100.0, [120.0, -80.0, 42.0]),
    ];
    for (radius, center) in cases {
        let handle = kernel
            .sphere_solid(radius, center, "sphere")
            .unwrap_or_else(|e| panic!("analytic sphere_solid(r={radius}) must build: {e}"));
        let metrics = kernel.solid_metrics(handle).expect("sphere metrics");
        assert_rel(
            metrics.volume_mm3,
            sphere_volume(radius),
            REL,
            &format!("analytic sphere volume r={radius}"),
        );
        assert!(
            metrics.is_watertight,
            "the analytic sphere delivery mesh must be closed"
        );
        // The exact surface (not the mesh) fixes the placement: centroid and bbox are the ball's.
        for (axis, (actual, expected)) in metrics.centroid_mm.iter().zip(center.iter()).enumerate() {
            let centroid_error = (actual - expected).abs();
            assert!(
                centroid_error <= 1e-9 * radius.max(1.0),
                "sphere centroid[{axis}]: |{actual:.15e} - {expected:.15e}| = {centroid_error:.3e} > 1e-9*R"
            );
            assert_rel(
                metrics.bbox_min_mm[axis] - expected,
                -radius,
                REL,
                "sphere bbox_min - center",
            );
            assert_rel(
                metrics.bbox_max_mm[axis] - expected,
                radius,
                REL,
                "sphere bbox_max - center",
            );
        }

        // Honesty: a full sphere has degenerate poles, so the analytic B-Rep cannot be exact here;
        // the result must say it is a faceted delivery of the analytic surface (contract D17), not
        // claim a closed B-Rep it does not have.
        let snapshot = kernel
            .export_snapshot(
                handle,
                0,
                "sphere",
                aether_contracts::ConstructiveOpKind::SurfacePrimitive,
                aether_contracts::SourceSpanContract::default(),
            )
            .expect("sphere snapshot");
        let honesty = snapshot
            .representation_honesty
            .as_ref()
            .expect("the sphere snapshot must state its representation (contract D17)");
        assert!(
            honesty.degraded,
            "a full sphere has no closed 2-manifold exact topology here, so its snapshot must              report the faceted delivery as degraded instead of claiming an exact B-Rep"
        );
        assert_eq!(snapshot.volume_after_mm3, metrics.volume_mm3);
    }

    // ---- OCCT backend (independent BRepGProp integration of the BRepPrimAPI ball) -------
    #[cfg(feature = "occt")]
    {
        use aether_kernel_occt::OcctKernel;
        let occt = OcctKernel::new();
        for (radius, center) in cases {
            let handle = occt
                .sphere_solid(radius, center, "sphere")
                .unwrap_or_else(|e| panic!("OCCT sphere_solid(r={radius}) must build: {e}"));
            let metrics = occt.solid_metrics(handle).expect("occt sphere metrics");
            assert_rel(
                metrics.volume_mm3,
                sphere_volume(radius),
                REL,
                &format!("OCCT sphere volume r={radius}"),
            );
            // Contract D5: OCCT integrates second moments about the **world origin** at unit
            // density. A solid ball has I_cm = (2/5) V R^2 per axis, and the parallel-axis term
            // V*(d^2) is already included by the backend.
            let inertia = metrics
                .inertia_world_origin_unit_density
                .expect("OCCT must integrate inertia");
            let v = sphere_volume(radius);
            let base = 0.4 * v * radius * radius;
            let [cx, cy, cz] = center;
            let expected = [
                base + v * (cy * cy + cz * cz),
                base + v * (cx * cx + cz * cz),
                base + v * (cx * cx + cy * cy),
            ];
            for axis in 0..3 {
                assert_rel(
                    inertia[axis][axis],
                    expected[axis],
                    REL,
                    &format!("OCCT sphere I{axis}{axis} about the world origin"),
                );
            }
        }
        // Router policy (Lead review P3-1 / D-034): the product default build is OCCT, so the
        // closed-form volume must be produced by the *OCCT* body (which is also a real manifold),
        // not by the analytic faceted fallback. The faceted analytic sphere is reserved for the
        // pure-analytic build (`HybridGeometryKernel` directly, i.e. `--no-default-features`).
        let auto = aether_kernel::auto_kernel::AutoKernel::new();
        let handle = auto
            .sphere_solid(25.0, [0.0, 0.0, 0.0], "world_sphere")
            .expect("AutoKernel sphere");
        assert_eq!(
            auto.backend_of(handle),
            Some(aether_kernel::auto_kernel::BackendKind::Occt),
            "the product-default router must build the sphere on OCCT, not on the analytic faceted path"
        );
        assert_rel(
            auto.solid_metrics(handle).expect("auto metrics").volume_mm3,
            sphere_volume(25.0),
            REL,
            "AutoKernel sphere volume",
        );
    }
}

// ---------------------------------------------------------------------------
// Criterion 2: cone/torus STEP is analytic (surface B-Rep, not FACETED) + closed-form volumes
// ---------------------------------------------------------------------------

#[test]
fn cone_torus_step_is_analytic() {
    let kernel = HybridGeometryKernel::new();
    let axis = [0.0, 0.0, 1.0];
    let center = [10.0, -20.0, 30.0];

    // ---- cone (frustum): volume == pi*h*(r1^2+r1*r2+r2^2)/3 -----------------------------
    let cone = kernel
        .cone_solid(20.0, 12.0, 50.0, center, axis, "cone")
        .expect("analytic cone");
    let cone_metrics = kernel.solid_metrics(cone).expect("cone metrics");
    assert_rel(
        cone_metrics.volume_mm3,
        cone_volume(20.0, 12.0, 50.0),
        REL,
        "analytic cone volume",
    );
    assert!(cone_metrics.is_watertight, "the exact cone B-Rep must be closed");
    // The apex cone is also a legal request (r2 == 0); its volume is pi*h*r1^2/3.
    let apex = kernel
        .cone_solid(20.0, 0.0, 50.0, center, axis, "cone_apex")
        .expect("analytic apex cone");
    assert_rel(
        kernel.solid_metrics(apex).expect("apex metrics").volume_mm3,
        cone_volume(20.0, 0.0, 50.0),
        REL,
        "analytic apex-cone volume",
    );

    // ---- torus: volume == 2*pi^2*R*r^2 ------------------------------------------------
    let torus = kernel
        .torus_solid(40.0, 10.0, center, axis, "torus")
        .expect("analytic torus");
    let torus_metrics = kernel.solid_metrics(torus).expect("torus metrics");
    assert_rel(
        torus_metrics.volume_mm3,
        torus_volume(40.0, 10.0),
        REL,
        "analytic torus volume",
    );
    assert!(torus_metrics.is_watertight, "the exact torus B-Rep must be closed");
    // Genus-1 sanity: the exact B-Rep is a closed 2-manifold of genus 1.
    if let Some(exact) = kernel.get_solid(torus).expect("torus handle").solid.exact_brep.as_ref() {
        assert_eq!(
            exact
                .validate_closed_manifold()
                .expect("torus must be a closed 2-manifold"),
            1,
            "a torus is genus 1"
        );
    } else {
        panic!("the analytic torus must carry an exact B-Rep");
    }

    // ---- STEP export: analytic surfaces, AP242, and no faceted fallback ----------------
    for (name, handle) in [("cone", cone), ("torus", torus)] {
        let bytes = kernel.write_step(handle).unwrap_or_else(|e| panic!("{name} STEP: {e}"));
        let text = std::str::from_utf8(&bytes).expect("STEP is ASCII");
        assert!(
            text.contains("MANIFOLD_SOLID_BREP"),
            "{name} STEP must be an analytic MANIFOLD_SOLID_BREP, got length {}",
            bytes.len()
        );
        assert!(
            text.contains("ADVANCED_FACE"),
            "{name} STEP must carry ADVANCED_FACE (analytic B-Rep), not only FACE_SURFACE"
        );
        assert!(
            !text.contains("FACETED_BREP"),
            "{name} STEP must not fall back to FACETED_BREP when the exact B-Rep exists"
        );
        assert!(
            text.contains("FILE_SCHEMA(('AP242"),
            "{name} STEP must declare AP242 for the analytic writer"
        );
        let surface_token = if name == "cone" {
            "CONICAL_SURFACE"
        } else {
            "TOROIDAL_SURFACE"
        };
        assert!(
            text.contains(surface_token),
            "{name} STEP must encode {surface_token} (analytic surface), stepped entity list missing"
        );
        // Re-parsing our own AP242 file must reproduce the same closed-form volume (the parser
        // rebuilds the exact B-Rep from the analytic surface entities).
        let reread = kernel
            .read_step(&bytes)
            .unwrap_or_else(|e| panic!("{name} STEP roundtrip: {e}"));
        let expected = if name == "cone" {
            cone_volume(20.0, 12.0, 50.0)
        } else {
            torus_volume(40.0, 10.0)
        };
        assert_rel(
            kernel.solid_metrics(reread).expect("reread metrics").volume_mm3,
            expected,
            REL,
            &format!("{name} STEP roundtrip volume"),
        );
    }

    // ---- OCCT backend: same closed form, same analytic surface entity classes ----------
    #[cfg(feature = "occt")]
    {
        use aether_kernel_occt::OcctKernel;
        let occt = OcctKernel::new();
        let cone = occt
            .cone_solid(20.0, 12.0, 50.0, center, axis, "cone")
            .expect("OCCT cone");
        assert_rel(
            occt.solid_metrics(cone).expect("occt cone metrics").volume_mm3,
            cone_volume(20.0, 12.0, 50.0),
            REL,
            "OCCT cone volume",
        );
        let torus = occt.torus_solid(40.0, 10.0, center, axis, "torus").expect("OCCT torus");
        assert_rel(
            occt.solid_metrics(torus).expect("occt torus metrics").volume_mm3,
            torus_volume(40.0, 10.0),
            REL,
            "OCCT torus volume",
        );
        for (name, handle, token) in [("cone", cone, "CONICAL_SURFACE"), ("torus", torus, "TOROIDAL_SURFACE")] {
            let text = String::from_utf8(occt.write_step(handle).expect("occt STEP")).expect("STEP is ASCII");
            assert!(
                text.contains(token),
                "OCCT {name} STEP must encode {token}, got {} bytes",
                text.len()
            );
            assert!(
                !text.contains("FACETED_BREP"),
                "OCCT {name} STEP must be a surface B-Rep"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Criterion 3: normals (and the G2 curvature channel) are correct to 1e-6
// ---------------------------------------------------------------------------

#[test]
fn surface_primitives_normals_are_correct() {
    // ---- sphere: outward normal is exactly radial (u = azimuth, v = elevation) ---------
    let sphere = AnalyticalSurface::Sphere {
        center: [3.0, -4.0, 5.0],
        radius: 30.0,
    };
    for i in 0..12 {
        let u = std::f64::consts::TAU * (i as f64) / 12.0;
        for j in 1..4 {
            let v = -1.2 + 0.8 * (j as f64);
            let n = sphere.normal_at(u, v).expect("sphere normal is closed-form");
            // Independent radial direction from the parameterisation: p - center.
            let p = [
                3.0 + 30.0 * u.cos() * v.cos(),
                -4.0 + 30.0 * u.sin() * v.cos(),
                5.0 + 30.0 * v.sin(),
            ];
            let expected = unit([3.0, -4.0, 5.0], p);
            for k in 0..3 {
                assert_rel(n[k], expected[k], 1e-6, "sphere radial normal component");
            }
        }
    }
    // G0: every sampled point is at distance R from the centre.
    // G1: the unit normal is the same radial direction (above).
    // G2: Gaussian curvature 1/R^2 and principal curvatures [1/R, 1/R].
    for (u, v) in [(0.3, -0.7), (2.1, 0.0), (4.0, 1.1)] {
        assert_rel(
            sphere.gaussian_curvature_at(u, v).expect("sphere K"),
            1.0 / (30.0 * 30.0),
            CURV_REL,
            "sphere Gaussian curvature",
        );
        let k = sphere.principal_curvatures_at(u, v).expect("sphere principal");
        assert_rel(k[0], 1.0 / 30.0, CURV_REL, "sphere k_min");
        assert_rel(k[1], 1.0 / 30.0, CURV_REL, "sphere k_max");
    }
    // The built ball's face normals are radial per latitude band (the analytic surface is what the
    // faces represent; the facet normals are not allowed to disagree with it).
    let kernel = HybridGeometryKernel::new();
    let center = [-7.0, 11.0, 3.0];
    let handle = kernel.sphere_solid(30.0, center, "sphere").expect("sphere");
    let faces = kernel.face_metadata(handle).expect("sphere faces");
    assert!(!faces.is_empty());
    let sphere_solid = kernel.get_solid(handle).expect("sphere handle").solid.clone();
    for face in &faces {
        assert_eq!(face.surface_kind, SurfaceTypeTag::Sphere);
        // The representative normal must be the real radial direction at a real point of the face
        // (the first triangle's centroid). Deriving it from the face centroid instead would
        // degenerate to +/-Z, because a full latitude band's centroid lies on the axis.
        let brep_face = sphere_solid
            .faces
            .iter()
            .find(|f| f.face_id == face.face_id)
            .expect("face id must exist in the B-Rep");
        let tri = brep_face.triangles[0];
        let tri_centroid = [
            (sphere_solid.vertices[tri[0]][0] + sphere_solid.vertices[tri[1]][0] + sphere_solid.vertices[tri[2]][0])
                / 3.0,
            (sphere_solid.vertices[tri[0]][1] + sphere_solid.vertices[tri[1]][1] + sphere_solid.vertices[tri[2]][1])
                / 3.0,
            (sphere_solid.vertices[tri[0]][2] + sphere_solid.vertices[tri[1]][2] + sphere_solid.vertices[tri[2]][2])
                / 3.0,
        ];
        let expected = unit(center, tri_centroid);
        assert!(
            dot(face.normal, expected) >= 1.0 - 1e-9,
            "sphere face {} normal {:?} must be radial at its first triangle centroid (expected ~{expected:?})",
            face.face_id,
            face.normal
        );
    }

    // Independent mesh-geometry check (review P3-3): the delivered *triangles* must themselves be
    // a radial tessellation of the sphere — every vertex on the sphere (G0) and every facet normal
    // radial at its own centroid (G1). This does not reuse the `face.normal` construction and so
    // catches a stored-but-wrong representative normal / a collapsed mesh.
    let mut worst_facet_angle = 0.0_f64;
    for face in &sphere_solid.faces {
        for tri in &face.triangles {
            let p0 = Vector3::from(sphere_solid.vertices[tri[0]]);
            let p1 = Vector3::from(sphere_solid.vertices[tri[1]]);
            let p2 = Vector3::from(sphere_solid.vertices[tri[2]]);
            let facet = (p1 - p0).cross(&(p2 - p0));
            assert!(facet.norm() > 1e-12, "sphere triangle must be non-degenerate");
            let centroid = (p0 + p1 + p2) / 3.0;
            let radial = (centroid - Vector3::from(center)).normalize();
            let angle = facet.normalize().dot(&radial).clamp(-1.0, 1.0).acos();
            worst_facet_angle = worst_facet_angle.max(angle);
        }
    }
    assert!(
        worst_facet_angle <= 0.1,
        "sphere facet normals must point radially (worst angle {worst_facet_angle:.6} rad)"
    );
    for vertex in &sphere_solid.vertices {
        let radius = (Vector3::from(*vertex) - Vector3::from(center)).norm();
        assert!(
            (radius - 30.0).abs() <= 1e-9,
            "every sphere vertex must lie on the analytic sphere: |v-c|={radius:.15e}"
        );
    }

    // ---- cone (frustum): normal = cos(alpha)*radial - sin(alpha)*axis ---------------
    let (r1, r2, h): (f64, f64, f64) = (20.0, 12.0, 50.0);
    let alpha = ((r2 - r1) / h).atan();
    let cone = AnalyticalSurface::Cone {
        origin: [0.0, 0.0, 0.0],
        axis: [0.0, 0.0, 1.0],
        radius: r1,
        semi_angle_deg: alpha.to_degrees(),
    };
    for i in 0..12 {
        let u = std::f64::consts::TAU * (i as f64) / 12.0;
        for v in [0.0, h * 0.25, h * 0.5, h] {
            let n = cone.normal_at(u, v).expect("cone normal is closed-form");
            let rad = radial(u, [0.0, 0.0, 1.0]);
            // Independent construction: outward normal of r(v) generator.
            let expected = [alpha.cos() * rad[0], alpha.cos() * rad[1], -alpha.sin()];
            for k in 0..3 {
                assert_rel(n[k], expected[k], 1e-6, "cone lateral normal component");
            }
            // "cone angle correct": the normal makes exactly the half-angle with the base plane,
            // i.e. n . radial == cos(alpha) and n . axis == -sin(alpha).
            assert_rel(dot(n, rad), alpha.cos(), 1e-6, "cone normal radial component");
            assert_rel(
                dot(n, [0.0, 0.0, 1.0]),
                -alpha.sin(),
                1e-6,
                "cone normal axial component",
            );
            // G2: a cone is developable (K == 0) and its nonzero principal curvature is
            // cos(alpha)/r(v) with r(v) = r1 + v*tan(alpha).
            assert_eq!(
                cone.gaussian_curvature_at(u, v).expect("cone K"),
                0.0,
                "a cone is developable (K = 0)"
            );
            let k = cone.principal_curvatures_at(u, v).expect("cone principal");
            let rv = r1 + v * alpha.tan();
            assert_rel(k[0], 0.0, 1e-12, "cone k_min");
            assert_rel(k[1], alpha.cos() / rv, 1e-6, "cone k_max = cos(alpha)/r(v)");
        }
    }
    // The built frustum carries a Cone face whose tangent plane is the analytic one: the face
    // normal must satisfy the same cone-angle relation for some azimuth (the stored normal is a
    // representative direction of the full-ring face).
    let cone_handle = kernel
        .cone_solid(r1, r2, h, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "cone")
        .expect("cone");
    let cone_faces = kernel.face_metadata(cone_handle).expect("cone faces");
    let cone_face = cone_faces
        .iter()
        .find(|f| f.surface_kind == SurfaceTypeTag::Cone)
        .expect("cone solid must carry a Cone face");
    let horizontal = (cone_face.normal[0] * cone_face.normal[0] + cone_face.normal[1] * cone_face.normal[1]).sqrt();
    assert_rel(
        horizontal,
        alpha.cos(),
        1e-9,
        "cone face normal magnitude off-axis must be cos(alpha)",
    );
    assert_rel(
        cone_face.normal[2],
        -alpha.sin(),
        1e-9,
        "cone face normal axial component must be -sin(alpha) (outward on a narrow-up cone)",
    );

    // ---- torus: normal = cos(v)*radial + sin(v)*axis ---------------------------------
    let (major, minor) = (40.0, 10.0);
    let torus = AnalyticalSurface::Torus {
        center: [0.0, 0.0, 0.0],
        axis: [0.0, 0.0, 1.0],
        major_radius: major,
        minor_radius: minor,
    };
    for i in 0..10 {
        let u = std::f64::consts::TAU * (i as f64) / 10.0;
        for j in 0..8 {
            let v = std::f64::consts::TAU * (j as f64) / 8.0;
            let n = torus.normal_at(u, v).expect("torus normal is closed-form");
            let rad = radial(u, [0.0, 0.0, 1.0]);
            let expected = [v.cos() * rad[0], v.cos() * rad[1], v.sin()];
            for k in 0..3 {
                assert_rel(n[k], expected[k], 1e-6, "torus normal component");
            }
            // G0: the point lies on the torus (tube distance to the ring circle == r).
            let p = [
                (major + minor * v.cos()) * u.cos(),
                (major + minor * v.cos()) * u.sin(),
                minor * v.sin(),
            ];
            let ring_dist = ((p[0] * p[0] + p[1] * p[1]).sqrt() - major).powi(2) + p[2] * p[2];
            assert_rel(ring_dist.sqrt(), minor, 1e-12, "torus point tube distance");
            // G2: analytic Gaussian curvature cos(v)/(r*(R + r*cos(v))) and principal
            // curvatures [cos(v)/(R + r*cos(v)), 1/r].
            let k_expected = v.cos() / (minor * (major + minor * v.cos()));
            assert_rel(
                torus.gaussian_curvature_at(u, v).expect("torus K"),
                k_expected,
                CURV_REL,
                "torus Gaussian curvature",
            );
            let k = torus.principal_curvatures_at(u, v).expect("torus principal");
            assert_rel(k[0], v.cos() / (major + minor * v.cos()), CURV_REL, "torus k1");
            assert_rel(k[1], 1.0 / minor, CURV_REL, "torus k2");
        }
    }
    // The built torus carries a Torus face (the analytic surface tag feeds the G0/G1/G2 and
    // selector channels) and is a unit-normal representative.
    let torus_handle = kernel
        .torus_solid(major, minor, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "torus")
        .expect("torus");
    let torus_faces = kernel.face_metadata(torus_handle).expect("torus faces");
    assert_eq!(torus_faces.len(), 1, "the exact torus has one toroidal face");
    assert_eq!(torus_faces[0].surface_kind, SurfaceTypeTag::Torus);
    assert_rel(
        (dot(torus_faces[0].normal, torus_faces[0].normal)).sqrt(),
        1.0,
        1e-12,
        "torus face representative normal must be a unit vector",
    );
    // The representative normal must be the real analytic torus normal at a real vertex of the
    // face (independent derivation from that vertex's position), not a degenerate average.
    let torus_solid = kernel.get_solid(torus_handle).expect("torus handle").solid.clone();
    let torus_brep_face = &torus_solid.faces[0];
    let vertex = torus_solid.vertices[torus_brep_face.triangles[0][0]];
    let local = [vertex[0], vertex[1], vertex[2]];
    let axial = local[2];
    let radial_mag = (local[0] * local[0] + local[1] * local[1]).sqrt();
    let v_angle = axial.atan2(radial_mag - major);
    let u_angle = local[1].atan2(local[0]);
    let rad = radial(u_angle, [0.0, 0.0, 1.0]);
    let expected = [v_angle.cos() * rad[0], v_angle.cos() * rad[1], v_angle.sin()];
    for (k, expected_component) in expected.iter().enumerate() {
        assert_rel(
            torus_faces[0].normal[k],
            *expected_component,
            1e-6,
            "torus face representative normal component",
        );
    }
}

// ---------------------------------------------------------------------------
// Illegal parameters -> Err on both backends (never a degenerate body)
// ---------------------------------------------------------------------------

#[test]
fn surface_primitives_reject_illegal_parameters() {
    let kernel = HybridGeometryKernel::new();
    let axis = [0.0, 0.0, 1.0];

    let sphere_cases = [
        (0.0, [0.0, 0.0, 0.0]),
        (-5.0, [0.0, 0.0, 0.0]),
        (f64::NAN, [0.0, 0.0, 0.0]),
        (10.0, [f64::INFINITY, 0.0, 0.0]),
    ];
    for (radius, center) in sphere_cases {
        let err = kernel
            .sphere_solid(radius, center, "bad")
            .expect_err("an illegal sphere request must Err");
        assert!(!err.is_empty(), "the refusal must carry a reason");
    }

    let cone_cases = [
        (0.0, 5.0, 10.0),  // r1 must be > 0
        (-1.0, 5.0, 10.0), // r1 negative
        (5.0, -1.0, 10.0), // r2 negative
        (5.0, f64::NAN, 10.0),
        (5.0, 5.0, 0.0), // height must be > 0
        (5.0, 5.0, -10.0),
    ];
    for (r1, r2, h) in cone_cases {
        let err = kernel
            .cone_solid(r1, r2, h, [0.0, 0.0, 0.0], axis, "bad")
            .expect_err("an illegal cone request must Err");
        assert!(!err.is_empty(), "the refusal must carry a reason");
    }

    let torus_cases = [
        (0.0, 5.0),   // major must be > 0
        (10.0, 0.0),  // minor must be > 0
        (10.0, 10.0), // self-intersecting: minor >= major
        (10.0, 12.0),
        (10.0, -1.0),
    ];
    for (major, minor) in torus_cases {
        let err = kernel
            .torus_solid(major, minor, [0.0, 0.0, 0.0], axis, "bad")
            .expect_err("an illegal torus request must Err");
        assert!(!err.is_empty(), "the refusal must carry a reason");
    }

    // The tagged validation refusals must be reported *without* a silent OCCT retry that could
    // build a differently-shaped body (contract D16 / WP-S7 rule).
    #[cfg(feature = "occt")]
    {
        use aether_kernel::auto_kernel::AutoKernel;
        let auto = AutoKernel::new();
        let err = auto
            .sphere_solid(-1.0, [0.0, 0.0, 0.0], "bad")
            .expect_err("AutoKernel must surface the validation refusal");
        assert!(
            err.contains("radius"),
            "the refusal must mention the offending argument, got: {err}"
        );
        assert!(
            auto.fallbacks().is_empty(),
            "a validation refusal must not be retried on OCCT, got {:?}",
            auto.fallbacks()
        );
    }
}
// ---------------------------------------------------------------------------
// Lead review fixes (D-034): product routing, axis-following centroid, zero-axis Err,
// faceted-delivery accuracy claim
// ---------------------------------------------------------------------------

/// Lead review P3-1: in the product-default build (OCCT available) the closed surface primitives
/// must be true manifold bodies, not the analytic backend's faceted fallback. The pure-analytic
/// build (this same test's `HybridGeometryKernel` half) remains the only place where a faceted,
/// D17-degraded sphere is allowed.
#[cfg(feature = "occt")]
#[test]
fn occt_default_sphere_is_manifold() {
    use aether_kernel::auto_kernel::AutoKernel;

    let kernel = AutoKernel::new();
    let cases: [(&str, u64, f64); 3] = [
        (
            "sphere",
            kernel
                .sphere_solid(30.0, [0.0, 0.0, 0.0], "sphere")
                .expect("product sphere"),
            4.0 / 3.0 * std::f64::consts::PI * 27000.0,
        ),
        (
            "cone-frustum",
            kernel
                .cone_solid(20.0, 12.0, 50.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "cone")
                .expect("product cone"),
            std::f64::consts::PI * 50.0 * (400.0 + 240.0 + 144.0) / 3.0,
        ),
        (
            "torus",
            kernel
                .torus_solid(40.0, 10.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "torus")
                .expect("product torus"),
            2.0 * std::f64::consts::PI * std::f64::consts::PI * 40.0 * 100.0,
        ),
    ];
    for (name, handle, expected) in cases {
        assert_eq!(
            kernel.backend_of(handle),
            Some(aether_kernel::auto_kernel::BackendKind::Occt),
            "the product-default router must build {name} on OCCT (P3-1)"
        );
        assert_rel(
            kernel.solid_metrics(handle).expect("product metrics").volume_mm3,
            expected,
            REL,
            &format!("product {name} volume"),
        );
        let bytes = kernel.write_step(handle).expect("product STEP");
        let text = String::from_utf8(bytes).expect("STEP is ASCII");
        let entity = match name {
            "sphere" => "SPHERICAL_SURFACE",
            "cone-frustum" => "CONICAL_SURFACE",
            _ => "TOROIDAL_SURFACE",
        };
        assert!(
            text.contains("MANIFOLD_SOLID_BREP"),
            "product {name} STEP must be a true MANIFOLD_SOLID_BREP"
        );
        assert!(
            text.contains(entity),
            "product {name} STEP must carry the analytic {entity} entity"
        );
        assert!(
            !text.contains("FACETED_BREP"),
            "product {name} must not ship a faceted approximation in the OCCT default build"
        );
        // D17: a clean manifold delivery must not be flagged degraded.
        let snapshot = kernel
            .export_snapshot(
                handle,
                0,
                name,
                aether_contracts::ConstructiveOpKind::SurfacePrimitive,
                aether_contracts::SourceSpanContract::default(),
            )
            .expect("product snapshot");
        let honesty = snapshot
            .representation_honesty
            .as_ref()
            .expect("product snapshot must state its representation");
        assert!(
            !honesty.degraded,
            "the OCCT-delivered {name} is a true manifold body and must not be marked degraded"
        );
    }

    // Scope check: the faceted fallback is still what the *pure analytic* backend delivers — the
    // two builds differ deliberately (P3-1), and the facet path stays honest about itself.
    let analytic = HybridGeometryKernel::new();
    let faceted = analytic
        .sphere_solid(30.0, [0.0, 0.0, 0.0], "analytic_sphere")
        .expect("analytic sphere");
    let faceted_solid = analytic.get_solid(faceted).expect("analytic handle").solid.clone();
    assert!(
        faceted_solid.exact_brep.is_none(),
        "the pure-analytic sphere has no exact B-Rep (degenerate poles) and must say so"
    );
    let faceted_step = String::from_utf8(analytic.write_step(faceted).expect("analytic STEP")).expect("ASCII");
    assert!(
        faceted_step.contains("FACETED_BREP"),
        "the pure-analytic build still exports the faceted sphere (honest degradation)"
    );
}

/// Lead review P1-1: the apex cone's centre of mass must follow the requested axis. The old
/// implementation hard-coded `base.z + height/4`, which silently disagreed with the OCCT backend
/// for every non-Z axis.
#[test]
fn cone_centroid_follows_axis() {
    let analytic = HybridGeometryKernel::new();
    let center = [10.0, -20.0, 30.0];
    let height = 50.0;
    let axes: [[f64; 3]; 4] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 2.0, 3.0]];
    for axis in axes {
        let axis_len = dot(axis, axis).sqrt();
        let unit_axis = [axis[0] / axis_len, axis[1] / axis_len, axis[2] / axis_len];
        let handle = analytic
            .cone_solid(20.0, 0.0, height, center, axis, "apex_cone")
            .expect("analytic apex cone");
        let metrics = analytic.solid_metrics(handle).expect("analytics metrics");
        // Closed form: solid right cone -> centroid at h/4 above the base, along the request axis.
        for (component, unit_component) in unit_axis.iter().enumerate() {
            let expected = center[component] + unit_component * height * 0.25;
            let actual = metrics.centroid_mm[component];
            assert!(
                (actual - expected).abs() <= 1e-6,
                "apex-cone centroid[{component}] for axis {axis:?}: actual={actual:.15e}, \
                 expected={expected:.15e}"
            );
        }

        #[cfg(feature = "occt")]
        {
            use aether_kernel_occt::OcctKernel;
            let occt = OcctKernel::new();
            let occt_handle = occt
                .cone_solid(20.0, 0.0, height, center, axis, "apex_cone")
                .expect("OCCT apex cone");
            let occt_metrics = occt.solid_metrics(occt_handle).expect("OCCT metrics");
            for component in 0..3 {
                let delta = (metrics.centroid_mm[component] - occt_metrics.centroid_mm[component]).abs();
                assert!(
                    delta <= 1e-6,
                    "two-backend apex-cone centroid[{component}] for axis {axis:?}: \
                     analytic={:.15e}, OCCT={:.15e}, |delta|={delta:.3e}",
                    metrics.centroid_mm[component],
                    occt_metrics.centroid_mm[component]
                );
            }
        }
    }
}

/// Lead review P1-3: a zero-length `axis` is an explicit `Err` on both backends, never a silent
/// `+Z` substitution (contract v3.5.1 D18.1 erratum).
#[test]
fn zero_axis_is_error() {
    let analytic = HybridGeometryKernel::new();
    let center = [0.0, 0.0, 0.0];
    let bad_axes: [[f64; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [1e-15, 0.0, 0.0],
        [f64::NAN, 0.0, 1.0],
        [0.0, f64::INFINITY, 0.0],
    ];
    for axis in bad_axes {
        let cone_err = analytic
            .cone_solid(5.0, 5.0, 10.0, center, axis, "bad_axis")
            .expect_err("a zero/non-finite axis must be refused by the analytic cone");
        assert!(
            cone_err.contains("axis"),
            "cone refusal must name the axis, got: {cone_err}"
        );
        let torus_err = analytic
            .torus_solid(10.0, 2.0, center, axis, "bad_axis")
            .expect_err("a zero/non-finite axis must be refused by the analytic torus");
        assert!(
            torus_err.contains("axis"),
            "torus refusal must name the axis, got: {torus_err}"
        );
    }

    #[cfg(feature = "occt")]
    {
        use aether_kernel::auto_kernel::AutoKernel;
        let auto = AutoKernel::new();
        for axis in bad_axes {
            let cone_err = auto
                .cone_solid(5.0, 5.0, 10.0, center, axis, "bad_axis")
                .expect_err("the product router must refuse a zero axis before OCCT");
            assert!(
                cone_err.contains("axis"),
                "product cone refusal must name the axis: {cone_err}"
            );
            let torus_err = auto
                .torus_solid(10.0, 2.0, center, axis, "bad_axis")
                .expect_err("the product router must refuse a zero axis before OCCT");
            assert!(
                torus_err.contains("axis"),
                "product torus refusal must name the axis: {torus_err}"
            );
        }
    }
}

/// Lead review P1-2: the faceted analytic delivery claims a 0.05 mm chord accuracy in its D17
/// record, so the delivered mesh must actually honour it — measured on the delivered triangles, not
/// restated from the construction. The mesh volume is reported next to the exact closed form as a
/// sanity trend (the exact value stays the analytic volume).
#[test]
fn sphere_delivery_accuracy_claim_is_met() {
    let kernel = HybridGeometryKernel::new();
    let declared = 0.05_f64; // EXACT_TESSELLATION_CHORD_TOL_MM, mirrored by the D17 record.
    let center = [0.0, 0.0, 0.0];

    // The 30 mm case is the one the review measured at 0.257 mm on the old fixed 12x48 grid, so it
    // is listed first: the red evidence for this witness points straight at the accuracy defect.
    for radius in [30.0, 12.5, 1.0, 100.0] {
        let handle = kernel.sphere_solid(radius, center, "sphere").expect("analytic sphere");
        let solid = kernel.get_solid(handle).expect("sphere handle").solid.clone();
        let c = Vector3::from(center);
        let mut worst = 0.0_f64;
        for face in &solid.faces {
            for tri in &face.triangles {
                for k in 0..3 {
                    let a = Vector3::from(solid.vertices[tri[k]]);
                    let b = Vector3::from(solid.vertices[tri[(k + 1) % 3]]);
                    let mid = (a + b) * 0.5;
                    let dev = (radius - (mid - c).norm()).abs();
                    worst = worst.max(dev);
                }
            }
        }
        assert!(
            worst <= declared + 1e-9,
            "sphere r={radius}: measured max chord deviation {worst:.6} mm exceeds the declared \
             {declared:.3} mm accuracy (D17 / A07)"
        );
        // The D17 record must state the same bound that the mesh was measured against.
        let snapshot = kernel
            .export_snapshot(
                handle,
                0,
                "sphere",
                aether_contracts::ConstructiveOpKind::SurfacePrimitive,
                aether_contracts::SourceSpanContract::default(),
            )
            .expect("sphere snapshot");
        let honesty = snapshot.representation_honesty.as_ref().expect("honesty");
        assert!(honesty.degraded, "a faceted sphere delivery must be marked degraded");
        assert_eq!(
            honesty.accuracy.value,
            Some(declared),
            "the D17 accuracy record must declare the 0.05 mm chord bound the mesh honours"
        );
        let reason = honesty.degraded_reason.as_deref().unwrap_or("");
        assert!(
            reason.contains("0.05"),
            "the degraded reason should mention the chord bound, got: {reason}"
        );
        // Mesh divergence volume should be a close approximation of the exact closed form now that
        // the chord bound is met (it is reported only as a trend; the exact value is the claim).
        let mesh = kernel.solid_mesh(handle).expect("sphere mesh");
        let verts: Vec<[f64; 3]> = mesh
            .positions
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| [c[0] as f64, c[1] as f64, c[2] as f64])
            .collect();
        let tris: Vec<[usize; 3]> = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| [c[0] as usize, c[1] as usize, c[2] as usize])
            .collect();
        let mesh_volume = aether_kernel::exact_tessellator::mesh_divergence_volume(&verts, &tris);
        assert_rel(
            mesh_volume,
            4.0 / 3.0 * std::f64::consts::PI * radius * radius * radius,
            5e-3,
            &format!("sphere r={radius} delivered-mesh volume trend"),
        );
    }

    // The apex cone is the other faceted primitive: its lateral generators are exact straight lines,
    // so the only chords are the base polygon edges, which the adaptive sector count bounds.
    for r1 in [20.0, 100.0] {
        let h = 50.0;
        let handle = kernel
            .cone_solid(r1, 0.0, h, center, [0.0, 0.0, 1.0], "apex_cone")
            .expect("analytic apex cone");
        let solid = kernel.get_solid(handle).expect("apex handle").solid.clone();
        // Only the lateral (conical) faces are chords of the cone; the base disk is a plane face,
        // not part of the lateral surface, so it must not be measured against `r(z)`.
        let slant = (r1 * r1 + h * h).sqrt();
        let normal_projection = h / slant; // perpendicular distance = |delta_radial| * cos(half-angle)
        let mut worst = 0.0_f64;
        for face in &solid.faces {
            if !matches!(face.surface, AnalyticalSurface::Cone { .. }) {
                continue;
            }
            for tri in &face.triangles {
                for k in 0..3 {
                    let a = Vector3::from(solid.vertices[tri[k]]);
                    let b = Vector3::from(solid.vertices[tri[(k + 1) % 3]]);
                    let mid = (a + b) * 0.5;
                    let radial = (mid.x * mid.x + mid.y * mid.y).sqrt();
                    let axial = mid.z;
                    let surface_r = r1 * (1.0 - axial / h);
                    let deviation = (radial - surface_r).abs() * normal_projection;
                    assert!(
                        deviation.is_finite(),
                        "apex cone chord deviation must be finite, got {deviation}"
                    );
                    worst = worst.max(deviation);
                }
            }
        }
        assert!(
            worst <= declared + 1e-9,
            "apex cone r1={r1}: measured max chord deviation {worst:.6} mm exceeds {declared:.3} mm"
        );
    }
}
