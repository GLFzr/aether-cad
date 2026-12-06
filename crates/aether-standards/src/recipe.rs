//! The single source of truth for a standard part's shape: a short recipe of kernel operations.
//!
//! A family generator never writes geometry twice. It returns a [`PartRecipe`] — an ordered list of
//! [`Op`]s where every boolean refers to earlier operations by index — and the recipe has exactly
//! two consumers:
//!
//! * [`PartRecipe::execute`] drives the kernel through `aether_contracts::GeometryKernelTrait`
//!   directly (extrude a profile, build a cylinder, boolean-subtract a bore), so the catalog can
//!   produce **real B-Rep solids** without going through any text;
//! * [`PartRecipe::emit_dsl`] writes the equivalent `.aether` model fragment (a `sketch` block for
//!   every profile extrusion plus one `let` pipeline step per operation), so the very same part can
//!   be referenced by an ordinary `part("...", solid = <let>)` declaration and assembled by the
//!   WP-D2 `build_assembly` entry.
//!
//! Because both consumers walk the same `Op` list, "the catalog says this part is 1,247 mm³" and
//! "the assembly's `part(...)` says this part is 1,247 mm³" are the same shape by construction —
//! the catalog witness asserts exactly that.

use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};

use crate::error::{Result, StandardsError};

/// One kernel operation of a standard part.
///
/// Indices in [`Op::Union`] / [`Op::Subtract`] refer to **operation positions** in
/// [`PartRecipe::ops`], not to kernel handles: the recipe is executed and emitted in order, so an
/// operation can only reference operations before it.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// Extrude a closed 2-D profile along `normal` from `origin` by `distance` mm.
    Extrude {
        /// Closed CCW polygon of the profile, mm.
        profile: Vec<[f64; 2]>,
        /// Origin of the profile plane, mm.
        origin: [f64; 3],
        /// Extrusion direction (normalised by the kernel), mm.
        normal: [f64; 3],
        /// Extrusion length, mm (> 0).
        distance: f64,
    },
    /// A right circular cylinder whose base centre is `center`, extending `height` along `axis`.
    Cylinder {
        /// Radius, mm (> 0).
        radius: f64,
        /// Height along `axis`, mm (> 0).
        height: f64,
        /// Base centre, mm.
        center: [f64; 3],
        /// Axis direction, mm.
        axis: [f64; 3],
    },
    /// Exact union of two earlier operations.
    Union { a: usize, b: usize },
    /// Exact subtraction: `a` minus `b`.
    Subtract { a: usize, b: usize },
}

impl Op {
    /// A short human-readable name used in kernel feature tags and error messages.
    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::Extrude { .. } => "extrude",
            Self::Cylinder { .. } => "cylinder",
            Self::Union { .. } => "union",
            Self::Subtract { .. } => "subtract",
        }
    }
}

/// A standard part's shape as an ordered list of kernel operations.
#[derive(Debug, Clone, PartialEq)]
pub struct PartRecipe {
    ops: Vec<Op>,
}

impl PartRecipe {
    /// Build a recipe, validating the internal operation references.
    pub fn new(ops: Vec<Op>) -> std::result::Result<Self, String> {
        if ops.is_empty() {
            return Err("a standard-part recipe needs at least one operation".to_string());
        }
        for (index, op) in ops.iter().enumerate() {
            let refs: [Option<usize>; 2] = match op {
                Op::Union { a, b } | Op::Subtract { a, b } => [Some(*a), Some(*b)],
                _ => [None, None],
            };
            for reference in refs.into_iter().flatten() {
                if reference >= index {
                    return Err(format!(
                        "operation #{index} ({}) references operation #{reference}, which is not \
                         earlier in the recipe (a recipe is a linear build order)",
                        op.kind_name()
                    ));
                }
            }
        }
        Ok(Self { ops })
    }

    /// The operations, in build order.
    pub fn ops(&self) -> &[Op] {
        &self.ops
    }

    /// Index of the operation whose result is the finished part.
    pub fn final_op(&self) -> usize {
        self.ops.len() - 1
    }

    /// Build the part through the kernel trait, returning the final solid handle.
    ///
    /// Every operation is a real geometric kernel call; nothing here is a bounding box and nothing
    /// is a mesh approximation unless the kernel itself degrades (which the catalog witness refuses
    /// by checking the `representation_honesty` of the produced handle).
    pub fn execute(&self, kernel: &dyn GeometryKernelTrait) -> std::result::Result<u64, String> {
        let mut handles: Vec<u64> = Vec::with_capacity(self.ops.len());
        for (index, op) in self.ops.iter().enumerate() {
            let tag = format!("standard_{}_{index}", op.kind_name());
            let handle = match op {
                Op::Extrude {
                    profile,
                    origin,
                    normal,
                    distance,
                } => kernel.extrude_polygon(profile, *origin, *normal, *distance, 0.0, &tag)?,
                Op::Cylinder {
                    radius,
                    height,
                    center,
                    axis,
                } => kernel.create_cylinder(*radius, *height, *center, *axis, &tag)?,
                Op::Union { a, b } => {
                    kernel.boolean_op(handles[*a], handles[*b], ConstructiveOpKind::BooleanUnion, &tag)?
                }
                Op::Subtract { a, b } => {
                    kernel.boolean_op(handles[*a], handles[*b], ConstructiveOpKind::BooleanSubtract, &tag)?
                }
            };
            handles.push(handle);
        }
        handles
            .pop()
            .ok_or_else(|| "a standard-part recipe produced no solid".to_string())
    }

    /// Emit this recipe as an `.aether` model fragment and return the name of the `let` variable
    /// holding the finished solid.
    ///
    /// `namespace` prefixes every generated sketch/solid name, so several standard parts can live in
    /// one assembly module without colliding. `out` receives the generated source, in order, so the
    /// caller can also prepend `@param` declarations or append `part(...)`/`mate(...)` statements.
    pub fn emit_dsl(&self, namespace: &str, out: &mut String) -> Result<String> {
        let ns = sanitize_ident(namespace);
        if ns.is_empty() {
            return Err(StandardsError::AssemblySpec(
                "an emitted standard part needs a non-empty namespace (part instance name)".to_string(),
            ));
        }
        for (index, op) in self.ops.iter().enumerate() {
            match op {
                Op::Extrude {
                    profile,
                    origin,
                    normal,
                    distance,
                } => {
                    if profile.len() < 3 {
                        return Err(StandardsError::AssemblySpec(format!(
                            "operation #{index} extrudes a {}-point profile; a closed profile needs at \
                             least 3 points",
                            profile.len()
                        )));
                    }
                    let sketch = format!("{ns}_sk{index}");
                    out.push_str(&format!("sketch {sketch} {{\n"));
                    for (point_index, point) in profile.iter().enumerate() {
                        out.push_str(&format!(
                            "    point p{point_index} = [{}, {}];\n",
                            num(point[0]),
                            num(point[1])
                        ));
                    }
                    for point_index in 0..profile.len() {
                        let next = (point_index + 1) % profile.len();
                        out.push_str(&format!("    line l{point_index}(p{point_index}, p{next});\n"));
                    }
                    out.push_str("}\n");
                    out.push_str(&format!(
                        "let {ns}_s{index} = extrude(sketch = {sketch}, distance = {}mm, origin = [{}], normal = [{}]);\n",
                        num(*distance),
                        vec3(*origin),
                        vec3(*normal)
                    ));
                }
                Op::Cylinder {
                    radius,
                    height,
                    center,
                    axis,
                } => {
                    out.push_str(&format!(
                        "let {ns}_s{index} = cylinder(radius = {}mm, height = {}mm, center = [{}], axis = [{}]);\n",
                        num(*radius),
                        num(*height),
                        vec3(*center),
                        vec3(*axis)
                    ));
                }
                Op::Union { a, b } => {
                    out.push_str(&format!(
                        "let {ns}_s{index} = boolean_union(base = {ns}_s{a}, tool = {ns}_s{b});\n"
                    ));
                }
                Op::Subtract { a, b } => {
                    out.push_str(&format!(
                        "let {ns}_s{index} = boolean_subtract(base = {ns}_s{a}, tool = {ns}_s{b});\n"
                    ));
                }
            }
        }
        Ok(format!("{ns}_s{}", self.final_op()))
    }
}

/// Format a millimetre value for the `.aether` source: plain decimal, no trailing zeros, no `-0`.
pub(crate) fn num(value: f64) -> String {
    if !value.is_finite() {
        return format!("{value}");
    }
    let value = if value == 0.0 { 0.0 } else { value };
    // Shortest round-trip formatting: the emitted number parses back to the *same* f64, so the
    // `.aether` model built from this recipe is bit-for-bit the geometry the recipe builds directly
    // through the kernel trait. A fixed-precision format here would shift a hexagon's circumradius
    // by ~1e-6 mm and make the two channels disagree.
    let text = format!("{value}");
    if text == "-0" {
        "0".to_string()
    } else {
        text
    }
}

fn vec3(components: [f64; 3]) -> String {
    format!(
        "{}mm, {}mm, {}mm",
        num(components[0]),
        num(components[1]),
        num(components[2])
    )
}

/// Coerce a caller-supplied name into an `.aether` identifier.
///
/// The emitted model is generated text, so a part instance name like `M8 bolt` must not be pasted in
/// raw: every character that is not `A-Z a-z 0-9 _` becomes `_`, and a leading digit is prefixed.
pub fn sanitize_ident(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        out.insert(0, 'p');
    }
    out
}
