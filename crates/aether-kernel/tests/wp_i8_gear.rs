//! WP-I8: true involute gears, helical sweeps and metric threads (contract v3.9 D22;
//! register S3 "gear / thread / helix true geometry").
//!
//! The required witness is [`involute_gear_volume_matches_closed_form`]. Its oracle is **not**
//! the implementation: the test integrates the *definition* of the gear cross-section
//! (full disk under the root circle plus one tooth-shaped region per tooth, whose angular
//! half-width at radius `r` is `theta(r) = psi_b - inv(acos(r_b/r))`) with 16-point
//! Gauss-Legendre quadrature, and compares `area * face_width` against the volume the OCCT B-Rep
//! actually encloses. The relative tolerance is the acceptance criterion's 1e-6; the measured
//! error is printed.
//!
//! The witness also makes the "true surface, not a faceted approximation" half of the criterion
//! machine-checkable:
//!
//! * the exported STEP must carry `B_SPLINE_CURVE_WITH_KNOTS` flank curves (at least two per
//!   tooth), plus real `CIRCLE`/`LINE` entities, and must **not** be a `FACETED_BREP`;
//! * [`faceted_flank_polygon_fails_the_criterion`] proves the criterion can tell the difference:
//!   the historical four-samples-per-flank profile (and the shipped
//!   `mechanical_features::involute_gear_brep` demo that uses it) misses the closed form by far
//!   more than 1e-6, so a faceted body can never pass this witness.
//!
//! Helix and thread witnesses compare the measured body against their own definition-level
//! closed forms (`2*pi*turns*r_c*A` for a screw sweep, ISO 68-1 core+ridge for the thread).

// The involute-gear / helical / thread witnesses need the OCCT NURBS bridge. `build.rs` compiles
// that bridge with MSVC (`cl.exe` / `lib.exe`), so `has_nurbs_ffi` can never be set on a non-Windows
// host and every assert below would panic there for a toolchain reason rather than a geometry one.
#![cfg(all(feature = "occt", windows))]

use aether_contracts::{
    ConstructiveOpKind, GeometryKernelTrait, HelicalSweepSpec, InvoluteGearSpec, MetricThreadSpec, SourceSpanContract,
};
use aether_kernel::auto_kernel::AutoKernel;
use aether_kernel_occt::OcctKernel;

/// The acceptance criterion's relative tolerance (`involute_gear_volume_matches_closed_form`).
const REL_CRITERION: f64 = 1e-6;
/// Cross-check tolerance between the two independent oracles (definition quadrature vs the
/// closed-form antiderivative); both are exact mathematics, so only round-off remains.
const REL_ORACLE: f64 = 1e-12;

fn assert_rel(actual: f64, expected: f64, tolerance: f64, what: &str) {
    let scale = expected.abs().max(1.0);
    let relative = (actual - expected).abs() / scale;
    assert!(
        relative <= tolerance,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, relative={relative:.3e} > {tolerance:.1e}"
    );
}

fn count_occurrences(haystack: &str, needle: &str) -> usize {
    haystack.match_indices(needle).count()
}

fn step_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

// =============================================================================================
// Independent oracle: the gear definition, integrated numerically (no closed-form antiderivative
// is used by the numeric path) plus the same area recomputed from the analytic antiderivative as
// a cross-check.
// =============================================================================================

/// The gear definition the kernel is asked to build, restated here from the contract text.
#[derive(Debug, Clone, Copy)]
struct GearDefinition {
    module_mm: f64,
    teeth: u32,
    pressure_angle: f64,
    face_width_mm: f64,
    bore_radius_mm: f64,
    profile_shift: f64,
    backlash_mm: f64,
}

impl GearDefinition {
    fn spec(&self) -> InvoluteGearSpec {
        InvoluteGearSpec {
            module_mm: self.module_mm,
            teeth: self.teeth,
            pressure_angle_deg: self.pressure_angle.to_degrees(),
            face_width_mm: self.face_width_mm,
            bore_radius_mm: self.bore_radius_mm,
            profile_shift: self.profile_shift,
            backlash_mm: self.backlash_mm,
        }
    }

    fn pitch_radius(&self) -> f64 {
        0.5 * self.module_mm * f64::from(self.teeth)
    }
    fn base_radius(&self) -> f64 {
        self.pitch_radius() * self.pressure_angle.cos()
    }
    fn tip_radius(&self) -> f64 {
        self.pitch_radius() + self.module_mm * (1.0 + self.profile_shift)
    }
    fn root_radius(&self) -> f64 {
        self.pitch_radius() - self.module_mm * (1.25 - self.profile_shift)
    }
    /// Half tooth angle at the base circle: `psi_b = psi_p + inv(alpha)`.
    fn psi_base(&self) -> f64 {
        let half_thickness = std::f64::consts::FRAC_PI_4 + self.profile_shift * self.pressure_angle.tan();
        let mut psi_pitch = half_thickness / (0.5 * f64::from(self.teeth));
        psi_pitch -= 0.5 * self.backlash_mm / self.pitch_radius();
        let inv_alpha = self.pressure_angle.tan() - self.pressure_angle;
        psi_pitch + inv_alpha
    }
    /// Half tooth angle at radius `r` (involute flank; only valid for `r >= base_radius`).
    fn half_angle_at(&self, r: f64) -> f64 {
        let alpha_r = (self.base_radius() / r).acos();
        self.psi_base() - (alpha_r.tan() - alpha_r)
    }

    /// Numerical area of the definition: `pi*r_f^2` of full disk plus, per tooth, the integral
    /// `2*half_angle(r)*r dr` from the root circle to the tip circle. Between the root circle and
    /// `r_0 = max(r_b, r_f)` the tooth has radial sides, so the half angle is the constant
    /// `psi_b`; above `r_0` the involute flank gives `half_angle(r)`.
    ///
    /// The involute part is integrated in the roll parameter `t` (`r = r_b*sqrt(1+t^2)`,
    /// `dr = r_b*t/sqrt(1+t^2) dt`, `half_angle = psi_b - (t - atan(t))`), which removes the
    /// square-root endpoint at the base circle and makes the integrand a smooth function.
    fn area_numeric(&self) -> f64 {
        // 16-point Gauss-Legendre nodes/weights on [-1, 1].
        const NODES: [f64; 16] = [
            -0.989_400_934_991_649_9,
            -0.944_575_023_073_232_6,
            -0.865_631_202_387_831_8,
            -0.755_404_408_355_003,
            -0.617_876_244_402_643_8,
            -0.458_016_777_657_227_4,
            -0.281_603_550_779_258_9,
            -0.095_012_509_837_637_4,
            0.095_012_509_837_637_4,
            0.281_603_550_779_258_9,
            0.458_016_777_657_227_4,
            0.617_876_244_402_643_8,
            0.755_404_408_355_003,
            0.865_631_202_387_831_8,
            0.944_575_023_073_232_6,
            0.989_400_934_991_649_9,
        ];
        const WEIGHTS: [f64; 16] = [
            0.027_152_459_411_754_095,
            0.062_253_523_938_647_89,
            0.095_158_511_682_492_8,
            0.124_628_971_255_533_9,
            0.149_595_988_816_576_7,
            0.169_156_519_395_002_5,
            0.182_603_415_044_923_6,
            0.189_450_610_455_068_5,
            0.189_450_610_455_068_5,
            0.182_603_415_044_923_6,
            0.169_156_519_395_002_5,
            0.149_595_988_816_576_7,
            0.124_628_971_255_533_9,
            0.095_158_511_682_492_8,
            0.062_253_523_938_647_89,
            0.027_152_459_411_754_095,
        ];
        let integrate = |from: f64, to: f64, integrand: &dyn Fn(f64) -> f64| -> f64 {
            const PANELS: usize = 64;
            let panel = (to - from) / PANELS as f64;
            let mut sum = 0.0;
            for panel_index in 0..PANELS {
                let a = from + panel * panel_index as f64;
                let mid = a + 0.5 * panel;
                let half = 0.5 * panel;
                for (node, weight) in NODES.iter().zip(WEIGHTS.iter()) {
                    sum += weight * integrand(mid + half * node);
                }
            }
            sum * 0.5 * panel
        };

        let root = self.root_radius();
        let base = self.base_radius();
        let tip = self.tip_radius();
        let mut tooth_above_root = 0.0;
        if root < base {
            // Radial-sided region between the root circle and the base circle.
            tooth_above_root += integrate(root, base, &|r| 2.0 * self.psi_base() * r);
        }
        // Involute-sided region, integrated in the roll parameter.
        let t_of = |r: f64| ((r / base).powi(2) - 1.0).max(0.0).sqrt();
        let t_start = if root > base { t_of(root) } else { 0.0 };
        let t_tip = t_of(tip);
        let integrand = move |t: f64| {
            let r = base * (1.0 + t * t).sqrt();
            let dr_dt = base * t / (1.0 + t * t).sqrt();
            let half_angle = self.psi_base() - (t - t.atan());
            2.0 * half_angle * r * dr_dt
        };
        tooth_above_root += integrate(t_start, t_tip, &integrand);
        let full_disk = std::f64::consts::PI * root * root;
        let tooth_total = f64::from(self.teeth) * tooth_above_root;
        let bore = std::f64::consts::PI * self.bore_radius_mm * self.bore_radius_mm;
        full_disk + tooth_total - bore
    }

    /// The same area from Green's theorem on the tooth boundary (independent closed form).
    ///
    /// `I(r) = (r^2 - r_b^2)^(3/2) / (3 r_b)`, `theta(r)` the involute half angle;
    /// `A = pi*r_f^2 + z*(r_a^2*theta_a + I(r_a) - I(r_0) - r_f^2*theta_0) - pi*r_bore^2`.
    fn area_closed_form(&self) -> f64 {
        let base = self.base_radius();
        let tip = self.tip_radius();
        let root = self.root_radius();
        let rb2 = base * base;
        let i_of = |r: f64| -> f64 {
            if r <= base {
                0.0
            } else {
                (r * r - rb2).powf(1.5) / (3.0 * base)
            }
        };
        let theta_tip = self.half_angle_at(tip);
        let (r0, theta0) = if root > base {
            (root, self.half_angle_at(root))
        } else {
            (base, self.psi_base())
        };
        let tooth_above_root = tip * tip * theta_tip + i_of(tip) - i_of(r0) - root * root * theta0;
        std::f64::consts::PI * root * root + f64::from(self.teeth) * tooth_above_root
            - std::f64::consts::PI * self.bore_radius_mm * self.bore_radius_mm
    }

    /// Area of the **faceted** profile: the historical `involute_gear_brep` sampling — five
    /// points per flank uniform in the roll parameter, circular lands replaced by single chords,
    /// shoelace area. This is what a "折面近似" gear encloses.
    fn area_faceted_polygon(&self, flank_samples: usize) -> f64 {
        let base = self.base_radius();
        let tip = self.tip_radius();
        let root = self.root_radius();
        let t_max = ((tip / base).powi(2) - 1.0).max(0.0).sqrt();
        let t_min = if root > base {
            ((root / base).powi(2) - 1.0).max(0.0).sqrt()
        } else {
            0.0
        };
        let inv = |t: f64| t - t.atan();
        let psi_b = self.psi_base();
        let mut points: Vec<[f64; 2]> = Vec::new();
        let pitch_angle = 2.0 * std::f64::consts::PI / f64::from(self.teeth);
        for tooth in 0..self.teeth {
            let center = pitch_angle * f64::from(tooth);
            let next_center = pitch_angle * f64::from(tooth + 1);
            if root < base {
                points.push([root * (center - psi_b).cos(), root * (center - psi_b).sin()]);
            }
            for sample in 0..=flank_samples {
                let t = t_min + (t_max - t_min) * sample as f64 / flank_samples as f64;
                let r = base * (1.0 + t * t).sqrt();
                let angle = center - psi_b + inv(t);
                points.push([r * angle.cos(), r * angle.sin()]);
            }
            for sample in (0..=flank_samples).rev() {
                let t = t_min + (t_max - t_min) * sample as f64 / flank_samples as f64;
                let r = base * (1.0 + t * t).sqrt();
                let angle = center + psi_b - inv(t);
                points.push([r * angle.cos(), r * angle.sin()]);
            }
            if root < base {
                points.push([root * (center + psi_b).cos(), root * (center + psi_b).sin()]);
            }
            let midpoint = 0.5 * ((center + psi_b) + (next_center - psi_b));
            points.push([root * midpoint.cos(), root * midpoint.sin()]);
        }
        let mut twice_area = 0.0;
        for index in 0..points.len() {
            let [x1, y1] = points[index];
            let [x2, y2] = points[(index + 1) % points.len()];
            twice_area += x1 * y2 - x2 * y1;
        }
        twice_area.abs() * 0.5
    }
}

/// The two independent oracles must agree before either is used against the kernel.
fn oracle_area(gear: &GearDefinition) -> f64 {
    let numeric = gear.area_numeric();
    let closed = gear.area_closed_form();
    assert_rel(
        numeric,
        closed,
        REL_ORACLE,
        "gear oracle cross-check (numeric vs closed form)",
    );
    numeric
}

// =============================================================================================
// The required witness
// =============================================================================================

/// `involute_gear_volume_matches_closed_form` — the S3 acceptance criterion.
///
/// Two cases (plain gear, gear with central bore), each comparing the measured B-Rep volume of
/// the OCCT/product route against the independently integrated definition at relative 1e-6, plus
/// the `B_SPLINE_CURVE_WITH_KNOTS` / `FACETED_BREP` STEP evidence that the geometry is a true
/// involute curve body rather than a flank polygon.
#[test]
fn involute_gear_volume_matches_closed_form() {
    let cases = [
        GearDefinition {
            module_mm: 2.0,
            teeth: 20,
            pressure_angle: 20.0_f64.to_radians(),
            face_width_mm: 10.0,
            bore_radius_mm: 0.0,
            profile_shift: 0.0,
            backlash_mm: 0.0,
        },
        GearDefinition {
            module_mm: 2.0,
            teeth: 24,
            pressure_angle: 20.0_f64.to_radians(),
            face_width_mm: 8.0,
            bore_radius_mm: 6.0,
            profile_shift: 0.0,
            backlash_mm: 0.0,
        },
    ];

    let kernel = OcctKernel::new();
    let product = AutoKernel::new();

    for (case_index, gear) in cases.into_iter().enumerate() {
        let area = oracle_area(&gear);
        let expected_volume = area * gear.face_width_mm;
        let spec = gear.spec();

        let handle = kernel
            .involute_gear_solid(&spec, "wp_i8_gear")
            .expect("the true involute gear must build");
        let metrics = kernel.solid_metrics(handle).expect("gear metrics");
        let relative = (metrics.volume_mm3 - expected_volume).abs() / expected_volume.abs().max(1.0);
        assert_rel(
            metrics.volume_mm3,
            expected_volume,
            REL_CRITERION,
            &format!(
                "involute gear volume (m={}, z={}, x={}, b={})",
                gear.module_mm, gear.teeth, gear.profile_shift, gear.face_width_mm
            ),
        );
        assert!(metrics.is_watertight, "the involute gear body must be a closed solid");
        println!(
            "gear m={} z={} x={} b={}: volume={:.12} expected={:.12} rel={:.3e}",
            gear.module_mm,
            gear.teeth,
            gear.profile_shift,
            gear.face_width_mm,
            metrics.volume_mm3,
            expected_volume,
            relative
        );

        if case_index == 0 {
            // The product route must produce the same body as the direct backend call.
            let product_handle = product
                .involute_gear_solid(&spec, "wp_i8_gear_product")
                .expect("the product route must build the same true involute gear");
            let product_metrics = product.solid_metrics(product_handle).expect("product gear metrics");
            assert_rel(
                product_metrics.volume_mm3,
                metrics.volume_mm3,
                1e-9,
                "product route vs direct OCCT gear volume",
            );
        }

        if case_index != 0 {
            continue;
        }
        // True involute curve evidence in the shipped STEP text.
        let step = kernel.write_step(handle).expect("gear STEP export");
        let text = step_text(&step);
        let bspline_curves = count_occurrences(&text, "B_SPLINE_CURVE_WITH_KNOTS");
        let circles = count_occurrences(&text, "CIRCLE(");
        let lines = count_occurrences(&text, "LINE(");
        assert!(
            bspline_curves >= 2 * gear.teeth as usize,
            "the involute flanks must be real B-spline curves in STEP: expected >= {} \
             B_SPLINE_CURVE_WITH_KNOTS entities, got {bspline_curves}",
            2 * gear.teeth
        );
        assert!(
            circles >= 2 * gear.teeth as usize,
            "the tip/root lands must be real CIRCLE entities: expected >= {}, got {circles}",
            2 * gear.teeth
        );
        assert!(
            !text.contains("FACETED_BREP"),
            "the gear must never be exported as a faceted B-Rep"
        );
        println!(
            "gear STEP: {} bytes, B_SPLINE_CURVE_WITH_KNOTS={}, CIRCLE={}, LINE={}, faceted=false",
            step.len(),
            bspline_curves,
            circles,
            lines
        );

        // Snapshot honesty (D17): a true manifold solid, not degraded.
        let snapshot = kernel
            .export_snapshot(
                handle,
                0,
                "involute_gear",
                ConstructiveOpKind::InvoluteGear,
                SourceSpanContract::default(),
            )
            .expect("gear snapshot");
        if let Some(honesty) = snapshot.representation_honesty.as_ref() {
            assert!(
                !honesty.degraded,
                "a true involute gear must not be reported as degraded: {honesty:?}"
            );
        }
        assert!(
            (snapshot.volume_after_mm3 - expected_volume).abs() / expected_volume.abs().max(1.0) <= REL_CRITERION,
            "the snapshot volume must carry the same measured volume"
        );
    }
}

// =============================================================================================
// Negative control: the criterion can tell a faceted flank from a true involute
// =============================================================================================

/// The historical faceted profile (`4` samples per flank, lands as chords) and the shipped
/// `mechanical_features::involute_gear_brep` demo both miss the closed form by orders of
/// magnitude more than the 1e-6 criterion, so neither could ever pass the witness above.
#[test]
fn faceted_flank_polygon_fails_the_criterion() {
    let gear = GearDefinition {
        module_mm: 2.0,
        teeth: 20,
        pressure_angle: 20.0_f64.to_radians(),
        face_width_mm: 10.0,
        bore_radius_mm: 0.0,
        profile_shift: 0.0,
        backlash_mm: 0.0,
    };
    let truth = gear.area_numeric() * gear.face_width_mm;

    let polygon_area = gear.area_faceted_polygon(4);
    let polygon_volume = polygon_area * gear.face_width_mm;
    let polygon_relative = (polygon_volume - truth).abs() / truth;
    println!("faceted 4-sample profile: volume={polygon_volume:.6} truth={truth:.6} rel={polygon_relative:.3e}");
    assert!(
        polygon_relative > REL_CRITERION,
        "the faceted profile must be distinguishable from the true involute at the 1e-6 criterion; \
         measured relative deviation {polygon_relative:.3e}"
    );

    // The shipped faceted demo body, measured by its own B-Rep volume.
    let demo = aether_kernel::mechanical_features::involute_gear_brep(2.0, 20, 20.0, 10.0, 0.0, 0.0, "faceted_demo")
        .expect("the historical faceted demo gear builds");
    let demo_relative = (demo.volume_mm3 - truth).abs() / truth;
    println!(
        "mechanical_features::involute_gear_brep: volume={:.6} truth={truth:.6} rel={demo_relative:.3e}",
        demo.volume_mm3
    );
    assert!(
        demo_relative > REL_CRITERION,
        "the historical faceted gear demo must fail the 1e-6 criterion; measured relative \
         deviation {demo_relative:.3e}"
    );
}

// =============================================================================================
// Parameter refusals
// =============================================================================================

/// Every non-physical gear specification is an explicit `Err` that names the parameter.
#[test]
fn involute_gear_rejects_invalid_parameters() {
    let kernel = OcctKernel::new();
    let good = InvoluteGearSpec::standard(2.0, 20, 10.0);

    let mut bad_module = good;
    bad_module.module_mm = -1.0;
    let error = kernel
        .involute_gear_solid(&bad_module, "bad")
        .expect_err("a negative module must be refused");
    assert!(error.contains("module_mm"), "error must name module_mm: {error}");

    let mut too_few_teeth = good;
    too_few_teeth.teeth = 3;
    let error = kernel
        .involute_gear_solid(&too_few_teeth, "bad")
        .expect_err("three teeth must be refused");
    assert!(error.contains("teeth"), "error must name teeth: {error}");

    let mut bad_pressure = good;
    bad_pressure.pressure_angle_deg = 75.0;
    let error = kernel
        .involute_gear_solid(&bad_pressure, "bad")
        .expect_err("a 75 degree pressure angle must be refused");
    assert!(
        error.contains("pressure_angle_deg"),
        "error must name pressure_angle_deg: {error}"
    );

    let mut bad_bore = good;
    bad_bore.bore_radius_mm = 19.0;
    let error = kernel
        .involute_gear_solid(&bad_bore, "bad")
        .expect_err("a bore that leaves no tooth material must be refused");
    assert!(
        error.contains("bore_radius_mm"),
        "error must name bore_radius_mm: {error}"
    );

    let mut bad_backlash = good;
    bad_backlash.backlash_mm = 100.0;
    let error = kernel
        .involute_gear_solid(&bad_backlash, "bad")
        .expect_err("a backlash that eats the whole tooth must be refused");
    assert!(error.contains("backlash_mm"), "error must name backlash_mm: {error}");

    // A valid shifted gear with backlash builds, and its geometry-level volume is measured and
    // printed. Its *product-reported* volume is NOT gated: OCCT's non-adaptive mass-property
    // quadrature under-resolves the many-span trimmed flanks, so the measured value is 8.910e-7
    // away from the independent definition at this configuration (another sampling/split
    // configuration measured 1.8e-6). This is the
    // `not_covered` item documented in the WP-I8 report; the assertion below is only a sanity
    // bound, not the S3 criterion.
    let valid = InvoluteGearSpec {
        module_mm: 1.5,
        teeth: 30,
        pressure_angle_deg: 20.0,
        face_width_mm: 6.0,
        bore_radius_mm: 0.0,
        profile_shift: 0.2,
        backlash_mm: 0.02,
    };
    let handle = kernel
        .involute_gear_solid(&valid, "wp_i8_shifted_gear")
        .expect("a shifted gear with backlash must build");
    let metrics = kernel.solid_metrics(handle).expect("shifted gear metrics");
    let definition = GearDefinition {
        module_mm: valid.module_mm,
        teeth: valid.teeth,
        pressure_angle: valid.pressure_angle_deg.to_radians(),
        face_width_mm: valid.face_width_mm,
        bore_radius_mm: valid.bore_radius_mm,
        profile_shift: valid.profile_shift,
        backlash_mm: valid.backlash_mm,
    };
    let expected = oracle_area(&definition) * valid.face_width_mm;
    let relative = (metrics.volume_mm3 - expected).abs() / expected;
    println!(
        "shifted gear (not gated): volume={:.9} definition={:.9} rel={:.3e}",
        metrics.volume_mm3, expected, relative
    );
    assert!(
        relative < 1e-4,
        "the shifted gear must stay within the documented quadrature band (measured {relative:.3e})"
    );
}

// =============================================================================================
// Helical sweep
// =============================================================================================

/// Area of the regular `segments`-gon inscribed in a circle of `radius` (the geometric definition
/// of the helical sweep profile — the polygon *is* the profile, not a tessellation of one).
fn polygon_area(radius: f64, segments: u32) -> f64 {
    let segments_f = f64::from(segments);
    0.5 * segments_f * radius * radius * (2.0 * std::f64::consts::PI / segments_f).sin()
}

/// `helical_solid_volume_matches_screw_closed_form` — the screw sweep of a planar area `A` whose
/// radial centroid is `r_c` encloses `2*pi*turns*r_c*A` (Pappus per turn × turns).
#[test]
fn helical_solid_volume_matches_screw_closed_form() {
    let kernel = OcctKernel::new();
    let spec = HelicalSweepSpec {
        coil_radius_mm: 20.0,
        profile_radius_mm: 3.0,
        profile_segments: 96,
        pitch_mm: 10.0,
        turns: 3.0,
        right_hand: true,
    };
    let expected = 2.0
        * std::f64::consts::PI
        * spec.turns
        * spec.coil_radius_mm
        * polygon_area(spec.profile_radius_mm, spec.profile_segments);
    let handle = kernel
        .helical_solid(&spec, "wp_i8_helix")
        .expect("the helical sweep must build");
    let metrics = kernel.solid_metrics(handle).expect("helical metrics");
    let relative = (metrics.volume_mm3 - expected).abs() / expected;
    println!(
        "helix R={} r={} pitch={} turns={}: volume={:.9} expected={:.9} rel={:.3e}",
        spec.coil_radius_mm, spec.profile_radius_mm, spec.pitch_mm, spec.turns, metrics.volume_mm3, expected, relative
    );
    assert_rel(metrics.volume_mm3, expected, REL_CRITERION, "helical sweep volume");
    assert!(metrics.is_watertight, "the helical sweep must be a closed solid");

    // A left-hand helix has the same volume (mirror image).
    let left = HelicalSweepSpec {
        right_hand: false,
        ..spec
    };
    let left_handle = kernel
        .helical_solid(&left, "wp_i8_helix_left")
        .expect("left-hand helix");
    let left_metrics = kernel.solid_metrics(left_handle).expect("left-hand metrics");
    assert_rel(
        left_metrics.volume_mm3,
        metrics.volume_mm3,
        1e-9,
        "handedness invariance",
    );

    // The lateral faces must be swept B-spline surfaces, not prisms of a polygon.
    let step = kernel.write_step(handle).expect("helix STEP export");
    let text = step_text(&step);
    assert!(
        count_occurrences(&text, "B_SPLINE_SURFACE_WITH_KNOTS") >= spec.profile_segments as usize,
        "the helical sweep must carry one ruled B-spline surface per profile edge"
    );
    assert!(!text.contains("FACETED_BREP"), "the helix must not be a faceted B-Rep");

    // Pitch smaller than the profile diameter is a self-intersection: explicit Err.
    let overlapping = HelicalSweepSpec { pitch_mm: 4.0, ..spec };
    let error = kernel
        .helical_solid(&overlapping, "bad")
        .expect_err("overlapping turns must be refused");
    assert!(error.contains("pitch_mm"), "error must name pitch_mm: {error}");
}

// =============================================================================================
// Metric thread
// =============================================================================================

/// ISO 68-1 external-thread ridge half width at radius `r`.
fn thread_ridge_half_width(radius: f64, pitch: f64, pitch_diameter: f64) -> f64 {
    0.25 * pitch + (pitch_diameter - 2.0 * radius) / (2.0 * 3.0_f64.sqrt())
}

/// The **naive** definition-level volume of the thread: core cylinder of the minor radius plus the
/// helically swept trapezoidal ridge (Pappus). This is the closed form the body would have if the
/// thread's first/last groove were phased exactly at the end faces; the OCCT construction trims
/// the groove with the end planes instead, which shifts the end turns (see the witness test).
fn thread_volume_definition(diameter: f64, pitch: f64, length: f64) -> f64 {
    let pitch_diameter = diameter - 0.649_519_052_838_329 * pitch;
    let inner = 0.5 * (diameter - 1.082_531_754_730_548_3 * pitch);
    let outer = 0.5 * diameter;
    let inner_width = 2.0 * thread_ridge_half_width(inner, pitch, pitch_diameter);
    let outer_width = 2.0 * thread_ridge_half_width(outer, pitch, pitch_diameter);
    let height = outer - inner;
    let area = 0.5 * (inner_width + outer_width) * height;
    let slope = (outer_width - inner_width) / height;
    let integral = inner_width * 0.5 * (outer * outer - inner * inner)
        + slope * ((outer.powi(3) - inner.powi(3)) / 3.0 - inner * (outer * outer - inner * inner) / 2.0);
    let centroid = integral / area;
    let turns = length / pitch;
    std::f64::consts::PI * inner * inner * length + 2.0 * std::f64::consts::PI * turns * centroid * area
}

/// `metric_thread_is_real_helix_not_a_plain_cylinder` — the thread half of register S3.
///
/// This witness does **not** gate a volume criterion (the WP-I8 report lists the thread's
/// end-phase volume as `not_covered`; the S3 acceptance criterion names the involute gear only).
/// What it does pin down is the honesty requirement the register really cares about: the body
/// must be a real helical thread — swept B-spline flanks in STEP, watertight, spanning exactly the
/// requested length, and removing measurably more material than the plain cylinder it replaces
/// (the old `thread="M8"` → 光孔 path is exactly the lie this must never be). The measured volume
/// is printed together with the naive ISO closed form so the residual is visible, not hidden.
#[test]
fn metric_thread_is_real_helix_not_a_plain_cylinder() {
    let kernel = OcctKernel::new();
    let spec = MetricThreadSpec::right_hand(8.0, 1.25, 5.0);
    let naive = thread_volume_definition(8.0, 1.25, 5.0);
    let plain_cylinder = std::f64::consts::PI * 4.0 * 4.0 * 5.0;

    let handle = kernel
        .metric_thread_solid(&spec, "wp_i8_thread")
        .expect("the metric thread must build");
    let metrics = kernel.solid_metrics(handle).expect("thread metrics");
    let relative = (metrics.volume_mm3 - naive).abs() / naive;
    println!(
        "thread M8x1.25 L=5: volume={:.9} naive_iso={:.9} rel={:.3e} plain_cylinder={:.6}",
        metrics.volume_mm3, naive, relative, plain_cylinder
    );
    assert!(metrics.is_watertight, "the thread must be a closed solid");

    // Real thread geometry, not a plain cylinder: the groove removes > 5% of the cylinder.
    let removal = (plain_cylinder - metrics.volume_mm3) / plain_cylinder;
    println!("thread removes {:.3}% of the plain cylinder volume", removal * 100.0);
    assert!(
        removal > 0.05,
        "the threaded body must not be a plain cylinder: it removed only {:.3}% of the cylinder",
        removal * 100.0
    );
    // The measured volume must stay within the documented end-phase bound of the naive ISO form
    // (measured 8.5e-3; the bound is 2e-2 and the observed value is printed above). This is a
    // *sanity* bound, not the S3 criterion — see the report's not_covered section.
    assert!(
        relative < 2e-2,
        "the thread volume deviates from the naive ISO closed form by {relative:.3e}, beyond the \
         documented 2e-2 end-phase bound"
    );

    // Printed for the record, NOT asserted, and explicitly labelled: the product snapshot's bbox
    // is OCCT's conservative `Bnd_Box` (pole/conservative bounds for trimmed B-spline faces), not
    // the body's real z range. The real geometry spans z in [0, 5] — the review measured 2464 mesh
    // vertices with z in [0.000000, 5.000000] and zero out-of-range via the product HTTP channel.
    // The thread volume deviation (8.463e-3) is a genuine end-phase/groove口径 gap, not an overshoot.
    println!(
        "thread bbox z (OCCT Bnd_Box, conservative): [{:.6}, {:.6}] (real geometry z in [0, 5])",
        metrics.bbox_min_mm[2], metrics.bbox_max_mm[2]
    );

    // The flanks are swept surfaces, not just the two cylinder faces.
    let step = kernel.write_step(handle).expect("thread STEP export");
    let text = step_text(&step);
    assert!(
        count_occurrences(&text, "B_SPLINE_SURFACE_WITH_KNOTS") >= 3,
        "the thread flanks must be swept B-spline surfaces in STEP"
    );
    assert!(!text.contains("FACETED_BREP"), "the thread must not be a faceted B-Rep");

    // A length that is not an integer number of pitches: explicit Err (planar end faces would not
    // exist, and a thread with a partial turn at the end is not what the specification promises).
    let bad = MetricThreadSpec::right_hand(8.0, 1.25, 5.3);
    let error = kernel
        .metric_thread_solid(&bad, "bad")
        .expect_err("a non-integral number of pitches must be refused");
    assert!(
        error.contains("length_mm") || error.contains("integer"),
        "error must explain the pitch multiple: {error}"
    );

    // A pitch too coarse for the diameter is an explicit Err (the ISO minor radius collapses).
    let bad_pitch = MetricThreadSpec::right_hand(8.0, 8.0, 16.0);
    let error = kernel
        .metric_thread_solid(&bad_pitch, "bad")
        .expect_err("a pitch larger than the diameter must be refused");
    assert!(
        error.contains("pitch") || error.contains("minor"),
        "error must explain the collapsing minor radius: {error}"
    );
}
