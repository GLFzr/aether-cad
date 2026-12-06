//! The assembly bridge: turn a list of catalog parts plus mates into one `.aether` assembly module.
//!
//! This is the whole "standard parts can be assembled" story, and it deliberately writes **source
//! text** rather than constructing `AssemblyBuild` behind the product's back: the emitted module uses
//! the ordinary `part("...", solid = <let>, part_number = "...", material = "...", at = [...])` and
//! `mate("A", "B", type = "...")` declarations, so it is assembled by exactly the WP-D2 entry point
//! (BOM with masses, measured mate satisfaction) and exported by the WP-S11 STEP writer with one
//! `MANIFOLD_SOLID_BREP` per part. A standard part is therefore not a special case in the model: it
//! is a library-generated `part(...)` like any other.

use crate::catalog::{Catalog, StandardPart};
use crate::error::{Result, StandardsError};
use crate::recipe::{num, sanitize_ident};

/// One placed instance of a catalog part in an assembly.
#[derive(Debug, Clone, PartialEq)]
pub struct StandardPartInstance {
    /// Assembly instance name (unique inside the module; the `part("...")` name).
    pub instance: String,
    /// Catalog id of the library part, e.g. `ISO4762-M8x30`.
    pub catalog_id: String,
    /// Declared placement translation of the part's local frame, mm.
    pub at: [f64; 3],
}

impl StandardPartInstance {
    /// An instance at the origin; use [`Self::at`] to place it.
    pub fn new(instance: impl Into<String>, catalog_id: impl Into<String>) -> Self {
        Self {
            instance: instance.into(),
            catalog_id: catalog_id.into(),
            at: [0.0; 3],
        }
    }

    /// Place the instance at `at` mm.
    pub fn at(mut self, at: [f64; 3]) -> Self {
        self.at = at;
        self
    }
}

/// The mate kinds the `.aether` assembly entry accepts (WP-D2 subset).
///
/// These mirror the four DSL mate kinds one-for-one; the residual each one measures is documented
/// on [`crate::catalog`]'s sibling module docs and in the assembly witness. WP-D2 ships no DOF
/// solver (WP-I3 owns it), so a mate is *measured* on the declared placement.
#[derive(Debug, Clone, PartialEq)]
pub enum StandardMateSpec {
    /// Two local points must coincide in the assembly frame.
    Coincident {
        /// First part instance.
        a: String,
        /// Second part instance.
        b: String,
        /// Point in `a`'s local frame, mm.
        point_a: [f64; 3],
        /// Point in `b`'s local frame, mm.
        point_b: [f64; 3],
        /// Optional tolerance override, mm.
        tol_mm: Option<f64>,
    },
    /// Two planar faces kept at an exact signed separation along the first face's normal.
    Offset {
        /// First part instance.
        a: String,
        /// Second part instance.
        b: String,
        /// Face origin in `a`'s local frame, mm.
        origin_a: [f64; 3],
        /// Face normal in `a`'s local frame.
        normal_a: [f64; 3],
        /// Face origin in `b`'s local frame, mm.
        origin_b: [f64; 3],
        /// Face normal in `b`'s local frame.
        normal_b: [f64; 3],
        /// Target separation along `normal_a`, mm.
        distance_mm: f64,
        /// Optional tolerance override, mm.
        tol_mm: Option<f64>,
    },
    /// Two axes must stay parallel.
    Parallel {
        /// First part instance.
        a: String,
        /// Second part instance.
        b: String,
        /// Axis direction in `a`'s local frame.
        axis_a: [f64; 3],
        /// Axis direction in `b`'s local frame.
        axis_b: [f64; 3],
        /// Optional tolerance override, mm.
        tol_mm: Option<f64>,
    },
    /// Two planar faces kept at an exact angle between their normals.
    Angle {
        /// First part instance.
        a: String,
        /// Second part instance.
        b: String,
        /// Normal in `a`'s local frame.
        normal_a: [f64; 3],
        /// Normal in `b`'s local frame.
        normal_b: [f64; 3],
        /// Target angle between the normals, degrees (0..=180).
        angle_deg: f64,
        /// Optional tolerance override, mm.
        tol_mm: Option<f64>,
    },
}

impl StandardMateSpec {
    /// The two instances this mate connects.
    pub fn parts(&self) -> (&str, &str) {
        match self {
            Self::Coincident { a, b, .. }
            | Self::Offset { a, b, .. }
            | Self::Parallel { a, b, .. }
            | Self::Angle { a, b, .. } => (a, b),
        }
    }
}

/// Emit one `.aether` assembly module for the given placed catalog parts and mates.
///
/// Every instance becomes `sketch`/`let` pipelines (generated from its dimension row) followed by a
/// `part(...)` declaration; every mate becomes a `mate(...)` declaration. Callers parse the result
/// with `aether_lang::parser::parse_aether_module` and hand it to
/// `aether_assembly::assembly::build_assembly`.
pub fn assembly_module_source(
    catalog: &Catalog,
    instances: &[StandardPartInstance],
    mates: &[StandardMateSpec],
) -> Result<String> {
    if instances.is_empty() {
        return Err(StandardsError::AssemblySpec(
            "an assembly needs at least one standard-part instance".to_string(),
        ));
    }

    // Validate instance names and namespaces before emitting a single line, so a bad request never
    // produces a half-written module.
    let mut instance_names: Vec<&str> = Vec::with_capacity(instances.len());
    let mut namespaces: Vec<String> = Vec::with_capacity(instances.len());
    let mut resolved: Vec<&StandardPart> = Vec::with_capacity(instances.len());
    for instance in instances {
        if instance.instance.trim().is_empty() {
            return Err(StandardsError::AssemblySpec(
                "a standard-part instance needs a non-empty name".to_string(),
            ));
        }
        if instance_names.contains(&instance.instance.as_str()) {
            return Err(StandardsError::AssemblySpec(format!(
                "part instance name '{}' is declared more than once; instances that are the same \
                 件号 share the part number, not the name",
                instance.instance
            )));
        }
        let namespace = sanitize_ident(&instance.instance);
        if namespaces.contains(&namespace) {
            return Err(StandardsError::AssemblySpec(format!(
                "part instance name '{}' collides with another instance after the name is made \
                 into a model identifier (both become '{namespace}')",
                instance.instance
            )));
        }
        instance_names.push(instance.instance.as_str());
        namespaces.push(namespace);
        resolved.push(catalog.find_id(&instance.catalog_id)?);
    }

    let mut source = String::new();
    source.push_str(&format!(
        "// AETHER standard-parts assembly, generated by aether-standards from the dimension tables.\n\
         // {} catalog part instance(s), {} mate(s). Do not hand-edit: regenerate from the library.\n",
        instances.len(),
        mates.len()
    ));

    for (instance, part) in instances.iter().zip(&resolved) {
        let namespace = sanitize_ident(&instance.instance);
        let solid_var = part.emit_geometry(&namespace, &mut source)?;
        source.push_str(&part_line(part, instance, &solid_var));
    }

    for (index, mate) in mates.iter().enumerate() {
        let (a, b) = mate.parts();
        for name in [a, b] {
            if !instance_names.contains(&name) {
                return Err(StandardsError::AssemblySpec(format!(
                    "mate #{index} names part '{name}', which is not declared by this assembly \
                     (declared: {})",
                    instance_names.join(", ")
                )));
            }
        }
        source.push_str(&mate_line(index, mate));
    }

    Ok(source)
}

fn part_line(part: &StandardPart, instance: &StandardPartInstance, solid_var: &str) -> String {
    let mut line = format!(
        "part(\"{}\", solid = {solid_var}, part_number = \"{}\"",
        instance.instance,
        part.catalog_id()
    );
    if let Some(material) = part.material() {
        line.push_str(&format!(", material = \"{material}\""));
    }
    line.push_str(&format!(
        ", at = [{}mm, {}mm, {}mm]);\n",
        num(instance.at[0]),
        num(instance.at[1]),
        num(instance.at[2])
    ));
    line
}

fn mate_line(index: usize, mate: &StandardMateSpec) -> String {
    let (a, b) = mate.parts();
    let mut line = format!("mate(\"{a}\", \"{b}\"");
    let push_tol = |line: &mut String, tol_mm: &Option<f64>| {
        if let Some(tol) = tol_mm {
            line.push_str(&format!(", tol = {}mm", num(*tol)));
        }
    };
    match mate {
        StandardMateSpec::Coincident {
            point_a,
            point_b,
            tol_mm,
            ..
        } => {
            line.push_str(&format!(
                ", type = \"coincident\", point_a = [{}], point_b = [{}]",
                vec3(*point_a),
                vec3(*point_b)
            ));
            push_tol(&mut line, tol_mm);
        }
        StandardMateSpec::Offset {
            origin_a,
            normal_a,
            origin_b,
            normal_b,
            distance_mm,
            tol_mm,
            ..
        } => {
            line.push_str(&format!(
                ", type = \"offset\", origin_a = [{}], normal_a = [{}], origin_b = [{}], \
                 normal_b = [{}], distance = {}mm",
                vec3(*origin_a),
                vec3(*normal_a),
                vec3(*origin_b),
                vec3(*normal_b),
                num(*distance_mm)
            ));
            push_tol(&mut line, tol_mm);
        }
        StandardMateSpec::Parallel {
            axis_a, axis_b, tol_mm, ..
        } => {
            line.push_str(&format!(
                ", type = \"parallel\", axis_a = [{}], axis_b = [{}]",
                vec3(*axis_a),
                vec3(*axis_b)
            ));
            push_tol(&mut line, tol_mm);
        }
        StandardMateSpec::Angle {
            normal_a,
            normal_b,
            angle_deg,
            tol_mm,
            ..
        } => {
            line.push_str(&format!(
                ", type = \"angle\", normal_a = [{}], normal_b = [{}], angle = {}deg",
                vec3(*normal_a),
                vec3(*normal_b),
                num(*angle_deg)
            ));
            push_tol(&mut line, tol_mm);
        }
    }
    debug_assert!(!line.contains('\n'));
    let _ = index;
    line.push_str(");\n");
    line
}

fn vec3(components: [f64; 3]) -> String {
    format!(
        "{}mm, {}mm, {}mm",
        num(components[0]),
        num(components[1]),
        num(components[2])
    )
}
