use aether_contracts::{ParamMutabilityKind, PhysicalUnit};
use std::collections::HashMap;

use crate::ast::{Expr, ModuleAst};
use crate::evaluator::eval_expr_scalar;

/// Three-level lossless bidirectional AST rewriter preserving all comments and parametric formulas.
pub struct BidirectionalAstRewriter;

impl BidirectionalAstRewriter {
    /// Rewrite a named argument of a specific feature step (`step_index`) to `new_value_mm_or_deg`
    /// using the 3-level mutability strategy (`DirectLiteral`, `SingleParamRef`, `CompoundExpression`).
    pub fn rewrite_step_argument(
        src: &str,
        module: &ModuleAst,
        step_index: usize,
        arg_name: &str,
        new_value: f64,
    ) -> Result<String, String> {
        let mut flat_steps = Vec::new();
        for f in &module.features {
            for s in &f.steps {
                flat_steps.push(s);
            }
        }
        let call = flat_steps
            .get(step_index)
            .ok_or_else(|| format!("Step index {} out of range", step_index))?;
        let arg = call
            .args
            .iter()
            .find(|a| a.name == arg_name)
            .ok_or_else(|| format!("Argument '{}' not found on step {}", arg_name, step_index))?;

        let mut env = HashMap::new();
        for p in &module.params {
            env.insert(p.name.clone(), p.default_value);
        }

        match arg.value.mutability_kind() {
            ParamMutabilityKind::DirectLiteral => {
                let sp = arg.value.span();
                let unit_suffix = match &arg.value {
                    Expr::Number { unit, .. } => unit_suffix_str(*unit),
                    _ => "mm",
                };
                let replacement = format!("{:.3}{}", new_value, unit_suffix);
                Ok(replace_byte_span(src, sp.start_byte, sp.end_byte, &replacement))
            }
            ParamMutabilityKind::SingleParamRef => {
                let ident_name = match &arg.value {
                    Expr::Ident(n, _) => n,
                    _ => return Err("Expected Ident for SingleParamRef".into()),
                };
                let param = module
                    .params
                    .iter()
                    .find(|p| &p.name == ident_name)
                    .ok_or_else(|| format!("Parameter '{}' not declared", ident_name))?;
                let sp = param.literal_span;
                let clamped = new_value.clamp(param.min, param.max);
                let replacement = format!("{:.3}{}", clamped, unit_suffix_str(param.unit));
                Ok(replace_byte_span(src, sp.start_byte, sp.end_byte, &replacement))
            }
            ParamMutabilityKind::CompoundExpression => {
                let current_val = eval_expr_scalar(&arg.value, &env)?;
                let delta = new_value - current_val;
                let sp = arg.value.span();
                let orig_slice = &src[sp.start_byte..sp.end_byte];
                let replacement = if delta >= 0.0 {
                    format!("{} + {:.3}mm /* @gui_delta */", orig_slice, delta)
                } else {
                    format!("{} - {:.3}mm /* @gui_delta */", orig_slice, delta.abs())
                };
                Ok(replace_byte_span(src, sp.start_byte, sp.end_byte, &replacement))
            }
        }
    }

    /// Directly rewrite a top-level `@param` declaration value (for GUI slider dragging).
    pub fn rewrite_param_value(
        src: &str,
        module: &ModuleAst,
        param_name: &str,
        new_value: f64,
    ) -> Result<String, String> {
        let param = module
            .params
            .iter()
            .find(|p| p.name == param_name)
            .ok_or_else(|| format!("Parameter '{}' not found", param_name))?;
        let clamped = new_value.clamp(param.min, param.max);
        let replacement = format!("{:.3}{}", clamped, unit_suffix_str(param.unit));
        Ok(replace_byte_span(
            src,
            param.literal_span.start_byte,
            param.literal_span.end_byte,
            &replacement,
        ))
    }

    /// Append a new pipe stage (e.g. `|> fillet(...)`) right before the terminating `;` of a feature.
    pub fn append_feature_pipe(
        src: &str,
        module: &ModuleAst,
        feature_var_name: &str,
        pipe_snippet: &str,
    ) -> Result<String, String> {
        let feat = module
            .features
            .iter()
            .find(|f| f.var_name == feature_var_name)
            .ok_or_else(|| format!("Feature '{}' not found", feature_var_name))?;
        let pos = feat.semi_span.start_byte;
        let mut out = String::with_capacity(src.len() + pipe_snippet.len() + 8);
        out.push_str(&src[..pos]);
        out.push_str("\n    ");
        out.push_str(pipe_snippet.trim());
        out.push_str(&src[pos..]);
        Ok(out)
    }
}

fn replace_byte_span(src: &str, start: usize, end: usize, replacement: &str) -> String {
    let mut out = String::with_capacity(src.len() + replacement.len());
    out.push_str(&src[..start]);
    out.push_str(replacement);
    out.push_str(&src[end..]);
    out
}

fn unit_suffix_str(u: PhysicalUnit) -> &'static str {
    match u {
        PhysicalUnit::Millimeter => "mm",
        PhysicalUnit::Centimeter => "cm",
        PhysicalUnit::Meter => "m",
        PhysicalUnit::Inch => "in",
        PhysicalUnit::Degree => "deg",
        PhysicalUnit::Radian => "rad",
        PhysicalUnit::Newton => "N",
        PhysicalUnit::MegaPascal => "MPa",
        PhysicalUnit::Dimensionless => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evaluator::{eval_expr_scalar, IncrementalDagEvaluator};
    use crate::parser::parse_aether_module;
    use aether_kernel::tessellator::HybridGeometryKernel;

    const SERVO_VALVE_SCRIPT: &str = r#"
// Aerospace Hydraulic Servo Valve Housing
@param(group = "Body", min = 50mm, max = 300mm)
param body_length = 100.0mm;
@param(group = "Body", min = 40mm, max = 200mm)
param body_width = 80.0mm;
@param(group = "Bore", min = 5mm, max = 40mm)
param bore_diam = 20.0mm +-0.02mm;
@param(group = "Finishing", min = 0.5mm, max = 10mm)
param fillet_r = 2.0mm;

/* Primary datum & sketch */
sketch flange_profile { line, arc }
surface aero_cap { nurbs_g3 }

let valve = extrude(width = body_length, depth = body_width, distance = 50.0mm)
    |> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = bore_diam, depth = 50.0mm)
    |> drill_hole(center = [15.0mm, 15.0mm, 0.0mm], diameter = 6.0mm, depth = 50.0mm)
    |> drill_hole(center = [85.0mm, 15.0mm, 0.0mm], diameter = 6.0mm, depth = 50.0mm)
    |> drill_hole(center = [85.0mm, 65.0mm, 0.0mm], diameter = 6.0mm, depth = 50.0mm)
    |> fillet(target = edges(convex && axis_max(+Z)), radius = fillet_r)
    |> chamfer(target = edges(convex && axis_min(+Z)), distance = 1.0mm);
"#;

    #[test]
    fn test_parse_and_eval_aerospace_servo_valve() {
        let ast = parse_aether_module(SERVO_VALVE_SCRIPT).unwrap();
        assert_eq!(ast.params.len(), 4);
        assert_eq!(ast.sketches.len(), 1);
        assert_eq!(ast.surfaces.len(), 1);
        assert_eq!(ast.features[0].steps.len(), 7);
        assert_eq!(ast.to_ui_parameters().len(), 4);

        let kernel = HybridGeometryKernel::new();
        let mut eval = IncrementalDagEvaluator::new();
        let report = eval.evaluate(&ast, &kernel).unwrap();
        assert_eq!(report.snapshots.len(), 7);
        assert_eq!(report.cache_hits, 0);
        assert_eq!(report.kernel_calls, 7);
    }

    #[test]
    fn test_incremental_dag_cache_hit_ratio() {
        let ast1 = parse_aether_module(SERVO_VALVE_SCRIPT).unwrap();
        let kernel = HybridGeometryKernel::new();
        let mut eval = IncrementalDagEvaluator::new();
        let r1 = eval.evaluate(&ast1, &kernel).unwrap();
        assert_eq!(r1.cache_hits, 0);
        assert_eq!(r1.kernel_calls, 7);

        // Modify step 6 (index 5: fillet_r = 2.0mm -> 3.0mm)
        let modified = BidirectionalAstRewriter::rewrite_param_value(
            SERVO_VALVE_SCRIPT,
            &ast1,
            "fillet_r",
            3.0,
        )
        .unwrap();
        let ast2 = parse_aether_module(&modified).unwrap();
        let r2 = eval.evaluate(&ast2, &kernel).unwrap();
        assert_eq!(r2.cache_hits, 5, "first 5 steps must hit cache");
        assert_eq!(r2.kernel_calls, 2, "only steps 6 and 7 recompute");
    }

    #[test]
    fn test_three_level_bidirectional_ast_rewriter() {
        let src = r#"
// Header comment 保持不变
@param(group = "Dim", min = 10mm, max = 200mm)
param body_len = 80.0mm;
/* Multi-line
   comment 必须保留 */
let part = extrude(width = body_len * 0.5 + 10.0mm, depth = body_len, distance = 30.0mm); // trailing comment
"#;
        let ast1 = parse_aether_module(src).unwrap();
        // Level 1: DirectLiteral (`distance = 30.0mm` -> 42.5mm)
        let s1 = BidirectionalAstRewriter::rewrite_step_argument(src, &ast1, 0, "distance", 42.5)
            .unwrap();
        let ast2 = parse_aether_module(&s1).unwrap();
        assert_eq!(
            eval_expr_scalar(&ast2.features[0].steps[0].args[2].value, &HashMap::new()).unwrap(),
            42.5
        );

        // Level 2: SingleParamRef (`depth = body_len` -> 120.0mm modifies top param)
        let s2 =
            BidirectionalAstRewriter::rewrite_step_argument(&s1, &ast2, 0, "depth", 120.0).unwrap();
        let ast3 = parse_aether_module(&s2).unwrap();
        assert!((ast3.params[0].default_value - 120.0).abs() < 1e-6);

        // Level 3: CompoundExpression (`width = body_len * 0.5 + 10.0mm`, now = 70.0 -> drag to 85.0)
        let s3 =
            BidirectionalAstRewriter::rewrite_step_argument(&s2, &ast3, 0, "width", 85.0).unwrap();
        assert!(s3.contains("/* @gui_delta */"));
        let ast4 = parse_aether_module(&s3).unwrap();
        let mut env = HashMap::new();
        env.insert("body_len".into(), ast4.params[0].default_value);
        let new_w = eval_expr_scalar(&ast4.features[0].steps[0].args[0].value, &env).unwrap();
        assert!((new_w - 85.0).abs() < 1e-6);

        // Comments preserved verbatim
        assert!(s3.contains("// Header comment 保持不变"));
        assert!(s3.contains("/* Multi-line\n   comment 必须保留 */"));
        assert!(s3.contains("// trailing comment"));
    }

    #[test]
    fn test_constrained_sketch_extrude_revolve_mirror_rib_hole_wizard() {
        let script = r#"
sketch rect_plate {
    point p0 = [0.0, 0.0] fixed;
    point p1 = [78.0, 1.5];
    point p2 = [80.0, 48.0];
    point p3 = [0.0, 50.0];
    line l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p3);
    line l3(p3, p0);
    horizontal(l0);
    horizontal(l2);
    vertical(l1);
    vertical(l3);
    distance(p0, p1, 80.0);
    distance(p1, p2, 50.0);
}

let housing = extrude(sketch = rect_plate, distance = 12.0mm)
    |> hole_wizard(center = [20.0mm, 25.0mm, 0.0mm], diameter = 8.0mm, depth = 12.0mm)
    |> rib(origin = [35.0mm, 23.0mm, 12.0mm], length = 30.0mm, thickness = 4.0mm, height = 10.0mm)
    |> mirror(plane_origin = [80.0mm, 0.0mm, 0.0mm], plane_normal = [1.0, 0.0, 0.0]);

let collar = revolve(inner_radius = 8.0mm, outer_radius = 16.0mm, height = 20.0mm, angle = 360.0);
"#;
        let ast = parse_aether_module(script).unwrap();
        assert_eq!(ast.sketches[0].items.len(), 14);
        let kernel = HybridGeometryKernel::new();
        let mut eval = IncrementalDagEvaluator::new();
        let rep = eval.evaluate(&ast, &kernel).unwrap();
        assert_eq!(rep.snapshots.len(), 5);
        assert!(rep.snapshots.iter().all(|s| s.is_watertight));
        assert!(rep.snapshots[0].volume_after_mm3 > 45_000.0);
        assert!(rep.snapshots[4].volume_after_mm3 > 10_000.0);
    }

    #[test]
    fn test_sketch_dsl_circle_tangent_symmetric_and_dist_line() {
        let script = r#"
sketch cam_profile {
    point c0 = [0.0, 0.0] fixed;
    point ax0 = [0.0, -50.0] fixed;
    point ax1 = [0.0, 50.0] fixed;
    point p_top_l = [-35.0, 18.0];
    point p_top_r = [30.0, 22.0];
    point p_bot_l = [-35.0, -20.0];
    point p_bot_r = [35.0, -20.0];
    line axis_y(ax0, ax1);
    line l_top(p_top_l, p_top_r);
    line l_right(p_top_r, p_bot_r);
    line l_bot(p_bot_r, p_bot_l);
    line l_left(p_bot_l, p_top_l);
    circle bore(c0, 12.0) fixed;
    horizontal(l_top);
    horizontal(l_bot);
    symmetric(p_top_l, p_top_r, axis_y);
    dist_line(c0, l_top, 12.0);
    tangent(l_top, bore);
}

let part = extrude(sketch = cam_profile, distance = 15.0mm);
"#;
        let ast = parse_aether_module(script).unwrap();
        assert!(ast.sketches[0].items.iter().any(|it| matches!(it, crate::ast::SketchItemAst::Circle { .. })));
        let kernel = HybridGeometryKernel::new();
        let mut eval = IncrementalDagEvaluator::new();
        let rep = eval.evaluate(&ast, &kernel).unwrap();
        assert_eq!(rep.snapshots.len(), 1);
        assert!(rep.snapshots[0].is_watertight);
        assert!(rep.snapshots[0].volume_after_mm3 > 1_000.0);
    }
}
