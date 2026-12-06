//! Parametric family generators.
//!
//! Every standard part is produced by one of these functions from a row of
//! [`crate::model::FamilyRow`]'s `sizes` table. Adding a "part" to the library therefore means
//! adding a **row** (a designation and its dimensions), never a new model: the shape of the family
//! lives here once, and every size of that family is the same parametric construction with different
//! numbers.
//!
//! Local frames are the one contract a caller needs when placing a part with `at = [...]`:
//!
//! * fasteners: shaft along `+Z`, head at `z ∈ [0, k]` and the shaft at `z ∈ [-L, 0]` (so a bolt
//!   "hangs from" its bearing face — head bottom at `z = 0`), nut/washer start at `z = 0`;
//! * hollow sections and bearings: the extrusion/axis is `+Z`, `z ∈ [0, L]`, centred on the XY
//!   origin (a tube of `w × h` spans `[-w/2, w/2] × [-h/2, h/2]`);
//! * angle brackets: the two legs run along `+X` and `+Y`, the thickness along `+Z`;
//! * cleat plates: square centred on the origin, `z ∈ [0, T]`.

use std::collections::BTreeMap;

use crate::error::{Result, StandardsError};
use crate::recipe::{Op, PartRecipe};

/// The dimension row of one size, with the family/designation needed for error messages.
pub struct Params<'a> {
    family: &'a str,
    designation: &'a str,
    values: &'a BTreeMap<String, f64>,
}

impl<'a> Params<'a> {
    pub fn new(family: &'a str, designation: &'a str, values: &'a BTreeMap<String, f64>) -> Self {
        Self {
            family,
            designation,
            values,
        }
    }

    /// The raw value of a dimension, or [`StandardsError::MissingParameter`].
    pub fn get(&self, parameter: &str) -> Result<f64> {
        self.values
            .get(parameter)
            .copied()
            .ok_or_else(|| StandardsError::MissingParameter {
                family: self.family.to_string(),
                designation: self.designation.to_string(),
                parameter: parameter.to_string(),
            })
    }

    /// A dimension that must be a finite, strictly positive length.
    pub fn positive(&self, parameter: &str) -> Result<f64> {
        let value = self.get(parameter)?;
        if !value.is_finite() || value <= 0.0 {
            return Err(StandardsError::InvalidParameter {
                family: self.family.to_string(),
                designation: self.designation.to_string(),
                parameter: parameter.to_string(),
                value,
                reason: "must be a finite positive length in mm".to_string(),
            });
        }
        Ok(value)
    }

    /// A dimension that must be finite and `0 < value < upper`.
    pub fn positive_below(&self, parameter: &str, upper: f64, why: &str) -> Result<f64> {
        let value = self.positive(parameter)?;
        if value >= upper {
            return Err(StandardsError::InconsistentSize {
                family: self.family.to_string(),
                designation: self.designation.to_string(),
                reason: format!("'{parameter}' = {value} mm must stay below {upper} mm ({why})"),
            });
        }
        Ok(value)
    }

    /// Report mutually inconsistent dimensions.
    pub fn inconsistent(&self, reason: String) -> StandardsError {
        StandardsError::InconsistentSize {
            family: self.family.to_string(),
            designation: self.designation.to_string(),
            reason,
        }
    }
}

/// Build the recipe for one size row of `family`, dispatching on the family's `generator` name.
pub fn build_recipe(
    generator: &str,
    family: &str,
    designation: &str,
    values: &BTreeMap<String, f64>,
) -> Result<PartRecipe> {
    let p = Params::new(family, designation, values);
    let ops = match generator {
        "socket_head_cap_screw" => socket_head_cap_screw(&p)?,
        "hex_head_bolt" => hex_head_bolt(&p)?,
        "hex_nut" => hex_nut(&p)?,
        "plain_washer" => plain_washer(&p)?,
        "rectangular_hollow_section" => rectangular_hollow_section(&p)?,
        "square_hollow_section" => square_hollow_section(&p)?,
        "circular_hollow_section" => circular_hollow_section(&p)?,
        "bearing_envelope" => bearing_envelope(&p)?,
        "angle_bracket" => angle_bracket(&p)?,
        "cleat_plate" => cleat_plate(&p)?,
        other => {
            return Err(StandardsError::UnknownGenerator {
                family: family.to_string(),
                generator: other.to_string(),
            })
        }
    };
    PartRecipe::new(ops).map_err(|reason| StandardsError::Geometry {
        family: family.to_string(),
        designation: designation.to_string(),
        reason,
    })
}

// ---------------------------------------------------------------------------
// Geometry helpers
// ---------------------------------------------------------------------------

/// A regular hexagon given by its width **across flats**, CCW in the XY plane.
pub fn hexagon_across_flats(across_flats: f64) -> Vec<[f64; 2]> {
    let circumradius = across_flats / 3.0_f64.sqrt();
    (0..6)
        .map(|index| {
            let angle = std::f64::consts::FRAC_PI_3 * index as f64;
            [circumradius * angle.cos(), circumradius * angle.sin()]
        })
        .collect()
}

/// An axis-aligned rectangle centred on the origin, CCW.
pub fn rectangle(width: f64, height: f64) -> Vec<[f64; 2]> {
    vec![
        [-width * 0.5, -height * 0.5],
        [width * 0.5, -height * 0.5],
        [width * 0.5, height * 0.5],
        [-width * 0.5, height * 0.5],
    ]
}

fn z_axis() -> [f64; 3] {
    [0.0, 0.0, 1.0]
}

// ---------------------------------------------------------------------------
// Fasteners
// ---------------------------------------------------------------------------

/// ISO 4762 hexagon socket head cap screw: cylindrical head + nominal-diameter shaft, with the hex
/// socket cut into the head. (Thread not modelled — WP-I8.)
fn socket_head_cap_screw(p: &Params<'_>) -> Result<Vec<Op>> {
    let d = p.positive("d")?;
    let length = p.positive("L")?;
    let dk = p.positive("dk")?;
    let k = p.positive("k")?;
    let socket_af = p.positive("s")?;
    let socket_depth = p.positive_below("t", k, "the socket must not go through the head")?;
    if socket_af >= dk {
        return Err(p.inconsistent(format!(
            "the socket width across flats ({socket_af} mm) must fit inside the head diameter \
             ({dk} mm)"
        )));
    }
    if d >= dk {
        return Err(p.inconsistent(format!(
            "the nominal diameter ({d} mm) must be smaller than the head diameter ({dk} mm)"
        )));
    }
    // 0: head, 1: shaft, 2: socket tool, 3: head minus socket, 4: plus shaft.
    Ok(vec![
        Op::Cylinder {
            radius: dk * 0.5,
            height: k,
            center: [0.0, 0.0, 0.0],
            axis: z_axis(),
        },
        Op::Cylinder {
            radius: d * 0.5,
            height: length,
            center: [0.0, 0.0, -length],
            axis: z_axis(),
        },
        Op::Extrude {
            profile: hexagon_across_flats(socket_af),
            origin: [0.0, 0.0, k - socket_depth],
            normal: z_axis(),
            distance: socket_depth + 1.0,
        },
        Op::Subtract { a: 0, b: 2 },
        Op::Union { a: 3, b: 1 },
    ])
}

/// ISO 4017 hexagon head bolt: hex head + nominal-diameter shaft. (Thread not modelled — WP-I8.)
fn hex_head_bolt(p: &Params<'_>) -> Result<Vec<Op>> {
    let d = p.positive("d")?;
    let length = p.positive("L")?;
    let head_af = p.positive("s")?;
    let k = p.positive("k")?;
    if head_af <= d {
        return Err(p.inconsistent(format!(
            "the head width across flats ({head_af} mm) must be larger than the nominal diameter \
             ({d} mm)"
        )));
    }
    Ok(vec![
        Op::Extrude {
            profile: hexagon_across_flats(head_af),
            origin: [0.0, 0.0, 0.0],
            normal: z_axis(),
            distance: k,
        },
        Op::Cylinder {
            radius: d * 0.5,
            height: length,
            center: [0.0, 0.0, -length],
            axis: z_axis(),
        },
        Op::Union { a: 0, b: 1 },
    ])
}

/// ISO 4032 hexagon nut: hex prism with the approximate coarse-thread **tapping-drill** bore.
///
/// The bore is the ISO tapping drill for a coarse metric thread (about `0.85 d`, e.g. 6.8 mm for
/// M8), i.e. the hole a nut is drilled and tapped from — not the thread minor diameter. The
/// thread itself is not modelled (WP-I8).
fn hex_nut(p: &Params<'_>) -> Result<Vec<Op>> {
    let d = p.positive("d")?;
    let across_flats = p.positive("s")?;
    let height = p.positive("m")?;
    // Approximate coarse-thread tapping drill (about 0.85 d, e.g. 6.8 mm for M8), NOT the thread
    // minor diameter. Threads are not modelled (WP-I8).
    let bore_radius = d * 0.425;
    let circumradius = across_flats / 3.0_f64.sqrt();
    if bore_radius >= circumradius {
        return Err(p.inconsistent(format!(
            "the tapping-drill bore (radius {bore_radius} mm) does not fit inside the \
             across-flats hexagon (circumradius {circumradius} mm)"
        )));
    }
    Ok(vec![
        Op::Extrude {
            profile: hexagon_across_flats(across_flats),
            origin: [0.0, 0.0, 0.0],
            normal: z_axis(),
            distance: height,
        },
        Op::Cylinder {
            radius: bore_radius,
            height: height + 2.0,
            center: [0.0, 0.0, -1.0],
            axis: z_axis(),
        },
        Op::Subtract { a: 0, b: 1 },
    ])
}

/// ISO 7089 plain washer: an annulus of inner diameter `d1`, outer diameter `d2`, thickness `h`.
fn plain_washer(p: &Params<'_>) -> Result<Vec<Op>> {
    let d1 = p.positive("d1")?;
    let d2 = p.positive("d2")?;
    let h = p.positive("h")?;
    if d1 >= d2 {
        return Err(p.inconsistent(format!(
            "the inner diameter ({d1} mm) must be smaller than the outer diameter ({d2} mm)"
        )));
    }
    Ok(vec![
        Op::Cylinder {
            radius: d2 * 0.5,
            height: h,
            center: [0.0, 0.0, 0.0],
            axis: z_axis(),
        },
        Op::Cylinder {
            radius: d1 * 0.5,
            height: h + 2.0,
            center: [0.0, 0.0, -1.0],
            axis: z_axis(),
        },
        Op::Subtract { a: 0, b: 1 },
    ])
}

// ---------------------------------------------------------------------------
// Structural profiles
// ---------------------------------------------------------------------------

fn hollow_rect_section(p: &Params<'_>) -> Result<Vec<Op>> {
    let width = p.positive("w")?;
    let height = p.positive("h")?;
    let wall = p.positive("t")?;
    let length = p.positive("L")?;
    let smallest = width.min(height);
    if wall * 2.0 >= smallest {
        return Err(p.inconsistent(format!(
            "a {wall} mm wall leaves no cavity in a {width} x {height} mm section (the wall must be \
             thinner than half the smaller side)"
        )));
    }
    Ok(vec![
        Op::Extrude {
            profile: rectangle(width, height),
            origin: [0.0, 0.0, 0.0],
            normal: z_axis(),
            distance: length,
        },
        Op::Extrude {
            profile: rectangle(width - 2.0 * wall, height - 2.0 * wall),
            origin: [0.0, 0.0, -1.0],
            normal: z_axis(),
            distance: length + 2.0,
        },
        Op::Subtract { a: 0, b: 1 },
    ])
}

fn rectangular_hollow_section(p: &Params<'_>) -> Result<Vec<Op>> {
    hollow_rect_section(p)
}

fn square_hollow_section(p: &Params<'_>) -> Result<Vec<Op>> {
    hollow_rect_section(p)
}

fn circular_hollow_section(p: &Params<'_>) -> Result<Vec<Op>> {
    let outer_diameter = p.positive("od")?;
    let wall = p.positive("t")?;
    let length = p.positive("L")?;
    if wall * 2.0 >= outer_diameter {
        return Err(p.inconsistent(format!(
            "a {wall} mm wall leaves no bore in a {outer_diameter} mm outside diameter"
        )));
    }
    Ok(vec![
        Op::Cylinder {
            radius: outer_diameter * 0.5,
            height: length,
            center: [0.0, 0.0, 0.0],
            axis: z_axis(),
        },
        Op::Cylinder {
            radius: outer_diameter * 0.5 - wall,
            height: length + 2.0,
            center: [0.0, 0.0, -1.0],
            axis: z_axis(),
        },
        Op::Subtract { a: 0, b: 1 },
    ])
}

// ---------------------------------------------------------------------------
// Bearings
// ---------------------------------------------------------------------------

/// Deep groove ball bearing **envelope**: one ring between the bore and the outside diameter.
///
/// This is the space a bearing occupies in an assembly, nothing more. Register M25 records
/// 「轴承仅包络」 as a capability gap and this family does **not** close it: races and rolling
/// elements are absent, so the report books that item as `not_covered`.
fn bearing_envelope(p: &Params<'_>) -> Result<Vec<Op>> {
    let outer_diameter = p.positive("od")?;
    let bore_diameter = p.positive("id")?;
    let width = p.positive("w")?;
    if bore_diameter >= outer_diameter {
        return Err(p.inconsistent(format!(
            "the bore ({bore_diameter} mm) must be smaller than the outside diameter \
             ({outer_diameter} mm)"
        )));
    }
    Ok(vec![
        Op::Cylinder {
            radius: outer_diameter * 0.5,
            height: width,
            center: [0.0, 0.0, 0.0],
            axis: z_axis(),
        },
        Op::Cylinder {
            radius: bore_diameter * 0.5,
            height: width + 2.0,
            center: [0.0, 0.0, -1.0],
            axis: z_axis(),
        },
        Op::Subtract { a: 0, b: 1 },
    ])
}

// ---------------------------------------------------------------------------
// Connectors
// ---------------------------------------------------------------------------

/// Equal-leg angle bracket: the L profile is the cross-section, extruded along `+Z` by the bracket
/// width. Legs run along `+X` and `+Y`, so `(0, 0, 0)` is the outside corner.
fn angle_bracket(p: &Params<'_>) -> Result<Vec<Op>> {
    let leg_x = p.positive("a")?;
    let leg_y = p.positive("b")?;
    let thickness = p.positive("t")?;
    let width = p.positive("w")?;
    if thickness * 2.0 >= leg_x.min(leg_y) {
        return Err(p.inconsistent(format!(
            "a {thickness} mm leg thickness is not a thin-walled angle on a {leg_x} x {leg_y} mm \
             bracket"
        )));
    }
    Ok(vec![Op::Extrude {
        profile: vec![
            [0.0, 0.0],
            [leg_x, 0.0],
            [leg_x, thickness],
            [thickness, thickness],
            [thickness, leg_y],
            [0.0, leg_y],
        ],
        origin: [0.0, 0.0, 0.0],
        normal: z_axis(),
        distance: width,
    }])
}

/// Square cleat / flange plate: a `W x W` plate of thickness `T` with a central bore `dc` and four
/// fixing holes `dh` on a square pitch `pcd`, centred on the XY origin.
fn cleat_plate(p: &Params<'_>) -> Result<Vec<Op>> {
    let width = p.positive("W")?;
    let thickness = p.positive("T")?;
    let centre_bore = p.positive("dc")?;
    let fixing_hole = p.positive("dh")?;
    let pitch = p.positive("pcd")?;
    let half_pitch = pitch * 0.5;
    if half_pitch + fixing_hole * 0.5 >= width * 0.5 {
        return Err(p.inconsistent(format!(
            "a fixing hole on a {pitch} mm pitch does not stay inside the {width} mm plate"
        )));
    }
    if centre_bore * 0.5 + fixing_hole * 0.5 >= half_pitch * std::f64::consts::SQRT_2 {
        return Err(p.inconsistent(
            "the central bore touches the fixing-hole circle; increase the pitch or shrink the bores".to_string(),
        ));
    }
    let cutter_height = thickness + 2.0;
    let mut ops = vec![
        // 0: plate
        Op::Extrude {
            profile: rectangle(width, width),
            origin: [0.0, 0.0, 0.0],
            normal: z_axis(),
            distance: thickness,
        },
        // 1: central bore
        Op::Cylinder {
            radius: centre_bore * 0.5,
            height: cutter_height,
            center: [0.0, 0.0, -1.0],
            axis: z_axis(),
        },
    ];
    // 2..5: the four fixing holes.
    for (x, y) in [
        (-half_pitch, -half_pitch),
        (half_pitch, -half_pitch),
        (half_pitch, half_pitch),
        (-half_pitch, half_pitch),
    ] {
        ops.push(Op::Cylinder {
            radius: fixing_hole * 0.5,
            height: cutter_height,
            center: [x, y, -1.0],
            axis: z_axis(),
        });
    }
    // 6: plate minus central bore, then subtract the four fixing holes one at a time (6..9).
    ops.push(Op::Subtract { a: 0, b: 1 });
    for hole in 2..6 {
        let previous = ops.len() - 1;
        ops.push(Op::Subtract { a: previous, b: hole });
    }
    Ok(ops)
}

/// The generator names this build implements, for the catalog's self-check.
pub const GENERATOR_NAMES: &[&str] = &[
    "socket_head_cap_screw",
    "hex_head_bolt",
    "hex_nut",
    "plain_washer",
    "rectangular_hollow_section",
    "square_hollow_section",
    "circular_hollow_section",
    "bearing_envelope",
    "angle_bracket",
    "cleat_plate",
];
