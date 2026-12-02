use aether_contracts::{
    ConstructiveOpKind, ConstructiveStepSnapshot, GeometryKernelTrait, PhysicalUnit, SemanticPredicateContract,
    SemanticSelectorContract, TopologyDomain,
};
use aether_math::sketch_solver::{PlanarSketchSolver, SketchConstraint};
use aether_math::units::Quantity;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use crate::ast::{BinaryOp, Expr, ModuleAst, PipelineCall, SketchDecl, SketchItemAst};

#[derive(Debug, Clone)]
pub struct CachedStepEntry {
    pub step_hash: u64,
    pub solid_handle: u64,
    pub snapshot: ConstructiveStepSnapshot,
}

#[derive(Debug, Clone)]
pub struct EvaluationReport {
    pub snapshots: Vec<ConstructiveStepSnapshot>,
    pub final_handle: Option<u64>,
    pub cache_hits: usize,
    pub kernel_calls: usize,
}

/// Incremental Feature DAG Evaluator with deterministic structural hashing.
#[derive(Default)]
pub struct IncrementalDagEvaluator {
    cache: HashMap<usize, CachedStepEntry>,
}

impl IncrementalDagEvaluator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    pub fn evaluate(
        &mut self,
        module: &ModuleAst,
        kernel: &dyn GeometryKernelTrait,
    ) -> Result<EvaluationReport, String> {
        let mut env: HashMap<String, f64> = HashMap::new();
        for p in &module.params {
            let qty = Quantity::from_contract_unit(p.default_value, p.unit);
            env.insert(p.name.clone(), qty.value);
        }
        let solved_sketches = solve_module_sketches(&module.sketches)?;

        let mut snapshots = Vec::new();
        let mut cache_hits = 0usize;
        let mut kernel_calls = 0usize;
        let mut step_index = 0usize;
        let mut current_handle: Option<u64> = None;
        let mut prev_hash: u64 = 0x9E37_79B9_7F4A_7C15;

        for pipeline in &module.features {
            current_handle = None;
            for call in &pipeline.steps {
                let eval_args = eval_call_args(call, &env, &solved_sketches)?;
                let step_hash = compute_step_hash(prev_hash, &call.op_name, &eval_args);

                if let Some(cached) = self.cache.get(&step_index) {
                    if cached.step_hash == step_hash {
                        cache_hits += 1;
                        current_handle = Some(cached.solid_handle);
                        snapshots.push(cached.snapshot.clone());
                        prev_hash = step_hash;
                        step_index += 1;
                        continue;
                    }
                }

                // Cache miss: execute real kernel call and invalidate downstream steps
                kernel_calls += 1;
                let (new_handle, op_kind, feat_name) = execute_call_on_kernel(
                    kernel,
                    current_handle,
                    call,
                    &eval_args,
                    &pipeline.var_name,
                    &solved_sketches,
                )?;
                let mut snap = kernel.export_snapshot(new_handle, step_index, &feat_name, op_kind, call.span)?;
                snap.feature_name = feat_name;

                self.cache.insert(
                    step_index,
                    CachedStepEntry {
                        step_hash,
                        solid_handle: new_handle,
                        snapshot: snap.clone(),
                    },
                );
                // Invalidate steps > step_index in case topology changed
                self.cache.retain(|&idx, _| idx <= step_index);

                current_handle = Some(new_handle);
                snapshots.push(snap);
                prev_hash = step_hash;
                step_index += 1;
            }
        }

        Ok(EvaluationReport {
            snapshots,
            final_handle: current_handle,
            cache_hits,
            kernel_calls,
        })
    }
}

#[derive(Debug, Clone)]
enum EvalVal {
    Scalar(f64),
    Vec3([f64; 3]),
    Text(String),
    Selector(SemanticSelectorContract),
}

fn eval_call_args(
    call: &PipelineCall,
    env: &HashMap<String, f64>,
    solved_sketches: &HashMap<String, Vec<[f64; 2]>>,
) -> Result<Vec<(String, EvalVal)>, String> {
    let mut out = Vec::with_capacity(call.args.len());
    for a in &call.args {
        if a.name == "sketch" {
            if let Expr::Ident(id, _) = &a.value {
                if solved_sketches.contains_key(id) {
                    out.push((a.name.clone(), EvalVal::Text(id.clone())));
                    continue;
                }
            }
        }
        out.push((a.name.clone(), eval_expr(&a.value, env)?));
    }
    Ok(out)
}

pub fn eval_expr_scalar(expr: &Expr, env: &HashMap<String, f64>) -> Result<f64, String> {
    match eval_expr(expr, env)? {
        EvalVal::Scalar(v) => Ok(v),
        _ => Err("Expected scalar expression".into()),
    }
}

fn eval_expr(expr: &Expr, env: &HashMap<String, f64>) -> Result<EvalVal, String> {
    match expr {
        Expr::Number { value, unit, .. } => {
            if *unit == PhysicalUnit::Degree {
                Ok(EvalVal::Scalar(*value))
            } else {
                Ok(EvalVal::Scalar(Quantity::from_contract_unit(*value, *unit).value))
            }
        }
        Expr::String(s, _) => Ok(EvalVal::Text(s.clone())),
        Expr::Ident(name, _) => env
            .get(name)
            .copied()
            .map(EvalVal::Scalar)
            .ok_or_else(|| format!("Undefined parameter '{}'", name)),
        Expr::VecLit(items, _) => {
            let mut v = [0.0; 3];
            for (i, it) in items.iter().take(3).enumerate() {
                v[i] = eval_expr_scalar(it, env)?;
            }
            Ok(EvalVal::Vec3(v))
        }
        Expr::Selector(sel, _) => Ok(EvalVal::Selector(sel.clone())),
        Expr::UnaryNeg(inner, _) => Ok(EvalVal::Scalar(-eval_expr_scalar(inner, env)?)),
        Expr::Binary { op, left, right, .. } => {
            let l = eval_expr_scalar(left, env)?;
            let r = eval_expr_scalar(right, env)?;
            let res = match op {
                BinaryOp::Add => l + r,
                BinaryOp::Sub => l - r,
                BinaryOp::Mul => l * r,
                BinaryOp::Div => {
                    if r.abs() < 1e-15 {
                        return Err("Division by zero in AetherScript expression".into());
                    }
                    l / r
                }
            };
            Ok(EvalVal::Scalar(res))
        }
    }
}

fn get_scalar(args: &[(String, EvalVal)], key: &str, default: f64) -> f64 {
    for (k, v) in args {
        if k == key {
            if let EvalVal::Scalar(val) = v {
                return *val;
            }
        }
    }
    default
}

fn get_vec3(args: &[(String, EvalVal)], key: &str, default: [f64; 3]) -> [f64; 3] {
    for (k, v) in args {
        if k == key {
            if let EvalVal::Vec3(val) = v {
                return *val;
            }
        }
    }
    default
}

fn get_text(args: &[(String, EvalVal)], key: &str, default: &str) -> String {
    for (k, v) in args {
        if k == key {
            if let EvalVal::Text(val) = v {
                return val.clone();
            }
        }
    }
    default.to_string()
}

fn get_selector(args: &[(String, EvalVal)], key: &str) -> SemanticSelectorContract {
    for (k, v) in args {
        if k == key {
            if let EvalVal::Selector(sel) = v {
                return sel.clone();
            }
        }
    }
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(aether_contracts::EdgeConvexityTag::Convex),
    }
}

fn solve_module_sketches(sketches: &[SketchDecl]) -> Result<HashMap<String, Vec<[f64; 2]>>, String> {
    let mut map = HashMap::new();
    for sk in sketches {
        if sk.items.is_empty() {
            continue;
        }
        let mut solver = PlanarSketchSolver::default();
        let mut pt_ids: HashMap<String, usize> = HashMap::new();
        let mut pt_order: Vec<String> = Vec::new();
        let mut line_ids: HashMap<String, usize> = HashMap::new();
        let mut line_pairs: Vec<(usize, usize)> = Vec::new();
        let mut circle_ids: HashMap<String, usize> = HashMap::new();

        for item in &sk.items {
            match item {
                SketchItemAst::Point { name, x, y, fixed } => {
                    let id = solver.add_point(*x, *y, *fixed);
                    pt_ids.insert(name.clone(), id);
                    pt_order.push(name.clone());
                }
                SketchItemAst::Line { name, p1, p2 } => {
                    if let (Some(&i1), Some(&i2)) = (pt_ids.get(p1), pt_ids.get(p2)) {
                        let id = solver.add_line(i1, i2);
                        line_ids.insert(name.clone(), id);
                        line_pairs.push((i1, i2));
                    }
                }
                SketchItemAst::Circle {
                    name,
                    center,
                    radius,
                    fixed_radius,
                } => {
                    if let Some(&cid) = pt_ids.get(center) {
                        let id = solver.add_circle(cid, *radius, *fixed_radius);
                        circle_ids.insert(name.clone(), id);
                    }
                }
                SketchItemAst::Constraint { kind, args, scalar } => match kind.as_str() {
                    "horizontal" => {
                        if let Some(&l) = args.first().and_then(|a| line_ids.get(a)) {
                            solver.add_constraint(SketchConstraint::Horizontal { line: l });
                        }
                    }
                    "vertical" => {
                        if let Some(&l) = args.first().and_then(|a| line_ids.get(a)) {
                            solver.add_constraint(SketchConstraint::Vertical { line: l });
                        }
                    }
                    "parallel" => {
                        if let (Some(&l1), Some(&l2)) = (
                            args.first().and_then(|a| line_ids.get(a)),
                            args.get(1).and_then(|a| line_ids.get(a)),
                        ) {
                            solver.add_constraint(SketchConstraint::Parallel { line1: l1, line2: l2 });
                        }
                    }
                    "perpendicular" => {
                        if let (Some(&l1), Some(&l2)) = (
                            args.first().and_then(|a| line_ids.get(a)),
                            args.get(1).and_then(|a| line_ids.get(a)),
                        ) {
                            solver.add_constraint(SketchConstraint::Perpendicular { line1: l1, line2: l2 });
                        }
                    }
                    "coincident" => {
                        if let (Some(&p1), Some(&p2)) = (
                            args.first().and_then(|a| pt_ids.get(a)),
                            args.get(1).and_then(|a| pt_ids.get(a)),
                        ) {
                            solver.add_constraint(SketchConstraint::Coincident { p1, p2 });
                        }
                    }
                    "distance" => {
                        if let (Some(&p1), Some(&p2), Some(d)) = (
                            args.first().and_then(|a| pt_ids.get(a)),
                            args.get(1).and_then(|a| pt_ids.get(a)),
                            *scalar,
                        ) {
                            solver.add_constraint(SketchConstraint::DistancePointPoint { p1, p2, dist: d });
                        }
                    }
                    "tangent" => {
                        if let (Some(&l), Some(&c)) = (
                            args.first().and_then(|a| line_ids.get(a)),
                            args.get(1).and_then(|a| circle_ids.get(a)),
                        ) {
                            solver.add_constraint(SketchConstraint::TangentLineCircle { line: l, circle: c });
                        }
                    }
                    "symmetric" => {
                        if let (Some(&p1), Some(&p2), Some(&ax)) = (
                            args.first().and_then(|a| pt_ids.get(a)),
                            args.get(1).and_then(|a| pt_ids.get(a)),
                            args.get(2).and_then(|a| line_ids.get(a)),
                        ) {
                            solver.add_constraint(SketchConstraint::SymmetricPointsAboutAxis { p1, p2, axis_line: ax });
                        }
                    }
                    "dist_line" => {
                        if let (Some(&pt), Some(&ln), Some(d)) = (
                            args.first().and_then(|a| pt_ids.get(a)),
                            args.get(1).and_then(|a| line_ids.get(a)),
                            *scalar,
                        ) {
                            solver.add_constraint(SketchConstraint::DistancePointLine {
                                point: pt,
                                line: ln,
                                dist: d,
                            });
                        }
                    }
                    _ => {}
                },
            }
        }
        let _res = solver.solve(30, 1e-9);
        let loop_pts = extract_closed_sketch_loop(&solver, &pt_ids, &pt_order, &line_pairs);
        if loop_pts.len() >= 3 {
            map.insert(sk.name.clone(), loop_pts);
        }
    }
    Ok(map)
}

fn extract_closed_sketch_loop(
    solver: &PlanarSketchSolver,
    pt_ids: &HashMap<String, usize>,
    pt_order: &[String],
    line_pairs: &[(usize, usize)],
) -> Vec<[f64; 2]> {
    if line_pairs.len() >= 3 {
        let mut adj: HashMap<usize, Vec<usize>> = HashMap::new();
        for &(a, b) in line_pairs {
            if a != b {
                adj.entry(a).or_default().push(b);
                adj.entry(b).or_default().push(a);
            }
        }
        // Walk from the first vertex in a degree>=2 component to recover the closed boundary loop
        let cycle_start = line_pairs
            .iter()
            .map(|&(a, _)| a)
            .find(|a| adj.get(a).is_some_and(|nbrs| nbrs.len() >= 2));
        if let Some(start) = cycle_start {
            let mut visited = Vec::new();
            let mut prev = usize::MAX;
            let mut curr = start;
            for _ in 0..=line_pairs.len() {
                visited.push(curr);
                let Some(nbrs) = adj.get(&curr) else {
                    break;
                };
                let next_opt = nbrs
                    .iter()
                    .copied()
                    .find(|&nb| nb != prev && (nb == start || !visited.contains(&nb)));
                match next_opt {
                    Some(next) if next == start && visited.len() >= 3 => {
                        return visited
                            .into_iter()
                            .map(|id| [solver.points[id].x, solver.points[id].y])
                            .collect();
                    }
                    Some(next) => {
                        prev = curr;
                        curr = next;
                    }
                    None => break,
                }
            }
        }
    }
    pt_order
        .iter()
        .filter_map(|name| pt_ids.get(name))
        .map(|&id| [solver.points[id].x, solver.points[id].y])
        .collect()
}

fn execute_call_on_kernel(
    kernel: &dyn GeometryKernelTrait,
    cur_handle: Option<u64>,
    call: &PipelineCall,
    args: &[(String, EvalVal)],
    var_name: &str,
    solved_sketches: &HashMap<String, Vec<[f64; 2]>>,
) -> Result<(u64, ConstructiveOpKind, String), String> {
    let tag = get_text(args, "tag", call.op_name.as_str());
    match call.op_name.as_str() {
        "box" => {
            let dx = get_scalar(args, "dx", 100.0);
            let dy = get_scalar(args, "dy", 80.0);
            let dz = get_scalar(args, "dz", 50.0);
            let h = kernel.create_box(dx, dy, dz, var_name)?;
            Ok((h, ConstructiveOpKind::Extrude, var_name.to_string()))
        }
        "extrude" => {
            let sk_name = get_text(args, "sketch", "");
            let dist = get_scalar(args, "distance", 50.0);
            let draft = get_scalar(args, "draft", 0.0);
            let origin = get_vec3(args, "origin", [0.0, 0.0, 0.0]);
            let normal = get_vec3(args, "normal", [0.0, 0.0, 1.0]);
            let pts_owned: Vec<[f64; 2]> = if let Some(sk) = solved_sketches.get(&sk_name) {
                sk.clone()
            } else {
                let w = get_scalar(args, "width", 100.0);
                let d = get_scalar(args, "depth", 80.0);
                vec![[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]]
            };
            let h = kernel.extrude_polygon(&pts_owned, origin, normal, dist, draft, &tag)?;
            if let Some(base) = cur_handle {
                let merged = kernel.boolean_op(base, h, ConstructiveOpKind::BooleanUnion, &tag)?;
                Ok((merged, ConstructiveOpKind::BooleanUnion, tag))
            } else {
                Ok((h, ConstructiveOpKind::Extrude, tag))
            }
        }
        "revolve" => {
            let sk_name = get_text(args, "sketch", "");
            let angle = get_scalar(args, "angle", 360.0);
            let axis_origin = get_vec3(args, "axis_origin", [0.0, 0.0, 0.0]);
            let axis_dir = get_vec3(args, "axis", [0.0, 0.0, 1.0]);
            let profile: Vec<[f64; 2]> = if let Some(sk) = solved_sketches.get(&sk_name) {
                sk.clone()
            } else {
                let r_in = get_scalar(args, "inner_radius", 10.0);
                let r_out = get_scalar(args, "outer_radius", 30.0);
                let h = get_scalar(args, "height", 40.0);
                vec![[r_in, 0.0], [r_out, 0.0], [r_out, h], [r_in, h]]
            };
            let h = kernel.revolve_profile(&profile, axis_origin, axis_dir, angle, &tag)?;
            if let Some(base) = cur_handle {
                let merged = kernel.boolean_op(base, h, ConstructiveOpKind::BooleanUnion, &tag)?;
                Ok((merged, ConstructiveOpKind::Revolve, tag))
            } else {
                Ok((h, ConstructiveOpKind::Revolve, tag))
            }
        }
        "sweep" => {
            let sk_name = get_text(args, "sketch", "");
            let profile: Vec<[f64; 2]> = if let Some(sk) = solved_sketches.get(&sk_name) {
                sk.clone()
            } else {
                let w = get_scalar(args, "width", 12.0);
                let h = get_scalar(args, "height", 8.0);
                vec![
                    [-w * 0.5, -h * 0.5],
                    [w * 0.5, -h * 0.5],
                    [w * 0.5, h * 0.5],
                    [-w * 0.5, h * 0.5],
                ]
            };
            let len = get_scalar(args, "length", 80.0);
            let bend = get_scalar(args, "bend_offset", 25.0);
            let path = [[0.0, 0.0, 0.0], [len * 0.5, 0.0, 0.0], [len, bend, 0.0]];
            let h = kernel.sweep_profile(&profile, &path, &tag)?;
            Ok((h, ConstructiveOpKind::SweepG2, tag))
        }
        "cylinder" => {
            let r = get_scalar(args, "radius", 10.0);
            let height = get_scalar(args, "height", 50.0);
            let center = get_vec3(args, "center", [0.0, 0.0, 0.0]);
            let axis = get_vec3(args, "axis", [0.0, 0.0, 1.0]);
            let h = kernel.create_cylinder(r, height, center, axis, &tag)?;
            Ok((h, ConstructiveOpKind::Extrude, tag))
        }
        "boolean_union" => {
            let base = cur_handle.ok_or("boolean_union requires a base solid")?;
            let dx = get_scalar(args, "dx", 30.0);
            let dy = get_scalar(args, "dy", 30.0);
            let dz = get_scalar(args, "dz", 20.0);
            let center = get_vec3(args, "center", [0.0, 0.0, 0.0]);
            let pts = [
                [center[0], center[1]],
                [center[0] + dx, center[1]],
                [center[0] + dx, center[1] + dy],
                [center[0], center[1] + dy],
            ];
            let tool = kernel.extrude_polygon(&pts, [0.0, 0.0, center[2]], [0.0, 0.0, 1.0], dz, 0.0, &tag)?;
            let h = kernel.boolean_op(base, tool, ConstructiveOpKind::BooleanUnion, &tag)?;
            Ok((h, ConstructiveOpKind::BooleanUnion, tag))
        }
        "boolean_intersect" => {
            let base = cur_handle.ok_or("boolean_intersect requires a base solid")?;
            let r = get_scalar(args, "radius", 40.0);
            let depth = get_scalar(args, "depth", 80.0);
            let center = get_vec3(args, "center", [50.0, 40.0, -10.0]);
            let tool = kernel.create_cylinder(r, depth, center, [0.0, 0.0, 1.0], &tag)?;
            let h = kernel.boolean_op(base, tool, ConstructiveOpKind::BooleanIntersect, &tag)?;
            Ok((h, ConstructiveOpKind::BooleanIntersect, tag))
        }
        "drill_hole" | "boolean_subtract" | "hole_wizard" => {
            let base = cur_handle.ok_or("drill_hole requires an existing base solid")?;
            let default_d = match get_text(args, "thread", "").as_str() {
                "M4" => 4.5,
                "M6" => 6.6,
                "M8" => 9.0,
                "M10" => 11.0,
                "M12" => 13.5,
                _ => 20.0,
            };
            let r = get_scalar(args, "diameter", default_d) * 0.5;
            let r = get_scalar(args, "radius", r);
            let depth = get_scalar(args, "depth", 60.0);
            let center = get_vec3(args, "center", [50.0, 40.0, 0.0]);
            let axis = get_vec3(args, "axis", [0.0, 0.0, 1.0]);
            let tool = kernel.create_cylinder(r, depth, center, axis, &tag)?;
            let h = kernel.boolean_op(base, tool, ConstructiveOpKind::BooleanSubtract, &tag)?;
            Ok((h, ConstructiveOpKind::BooleanSubtract, tag))
        }
        "counterbore" => {
            let base = cur_handle.ok_or("counterbore requires an existing base solid")?;
            let center = get_vec3(args, "center", [50.0, 40.0, 0.0]);
            let cb_r = get_scalar(args, "cbore_diam", 20.0) * 0.5;
            let cb_d = get_scalar(args, "cbore_depth", 8.0);
            let b_r = get_scalar(args, "bore_diam", 10.0) * 0.5;
            let b_d = get_scalar(args, "bore_depth", 50.0);
            let t1 = kernel.create_cylinder(b_r, b_d, center, [0.0, 0.0, 1.0], "cbore_through")?;
            let h1 = kernel.boolean_op(base, t1, ConstructiveOpKind::BooleanSubtract, "cbore_through")?;
            let t2 = kernel.create_cylinder(
                cb_r,
                cb_d,
                [center[0], center[1], b_d - cb_d],
                [0.0, 0.0, 1.0],
                "cbore_pocket",
            )?;
            let h2 = kernel.boolean_op(h1, t2, ConstructiveOpKind::BooleanSubtract, "counterbore")?;
            Ok((h2, ConstructiveOpKind::BooleanSubtract, "counterbore".into()))
        }
        "pattern_circular" => {
            let mut base = cur_handle.ok_or("pattern_circular requires an existing base solid")?;
            let count = (get_scalar(args, "count", 6.0).round() as usize).clamp(1, 32);
            let pcd_r = get_scalar(args, "pcd", 80.0) * 0.5;
            let r = get_scalar(args, "hole_diam", 8.0) * 0.5;
            let center = get_vec3(args, "center", [50.0, 40.0, 0.0]);
            let depth = get_scalar(args, "depth", 55.0);
            for k in 0..count {
                let ang = std::f64::consts::TAU * (k as f64) / (count as f64);
                let cx = center[0] + pcd_r * ang.cos();
                let cy = center[1] + pcd_r * ang.sin();
                let tool = kernel.create_cylinder(
                    r,
                    depth,
                    [cx, cy, center[2]],
                    [0.0, 0.0, 1.0],
                    &format!("pat_hole_{}", k),
                )?;
                base = kernel.boolean_op(
                    base,
                    tool,
                    ConstructiveOpKind::BooleanSubtract,
                    &format!("pat_hole_{}", k),
                )?;
            }
            Ok((base, ConstructiveOpKind::CircularPattern, "pattern_circular".into()))
        }
        "linear_pattern" => {
            let mut base = cur_handle.ok_or("linear_pattern requires an existing base solid")?;
            let cx = (get_scalar(args, "count_x", 3.0).round() as usize).clamp(1, 16);
            let cy = (get_scalar(args, "count_y", 1.0).round() as usize).clamp(1, 16);
            let sx = get_scalar(args, "spacing_x", 25.0);
            let sy = get_scalar(args, "spacing_y", 25.0);
            let r = get_scalar(args, "hole_diam", 6.0) * 0.5;
            let origin = get_vec3(args, "origin", [20.0, 20.0, 0.0]);
            let depth = get_scalar(args, "depth", 55.0);
            for ix in 0..cx {
                for iy in 0..cy {
                    let pt = [origin[0] + ix as f64 * sx, origin[1] + iy as f64 * sy, origin[2]];
                    let tool =
                        kernel.create_cylinder(r, depth, pt, [0.0, 0.0, 1.0], &format!("lin_hole_{}_{}", ix, iy))?;
                    base = kernel.boolean_op(
                        base,
                        tool,
                        ConstructiveOpKind::BooleanSubtract,
                        &format!("lin_hole_{}_{}", ix, iy),
                    )?;
                }
            }
            Ok((base, ConstructiveOpKind::LinearPattern, "linear_pattern".into()))
        }
        "mirror" => {
            let base = cur_handle.ok_or("mirror requires an existing solid")?;
            let plane_origin = get_vec3(args, "plane_origin", [0.0, 0.0, 0.0]);
            let plane_normal = get_vec3(args, "plane_normal", [1.0, 0.0, 0.0]);
            let h = kernel.mirror_solid(base, plane_origin, plane_normal, true, &tag)?;
            Ok((h, ConstructiveOpKind::BooleanUnion, tag))
        }
        "rib" => {
            let base = cur_handle.ok_or("rib requires an existing base solid")?;
            let w = get_scalar(args, "thickness", 6.0);
            let len = get_scalar(args, "length", 40.0);
            let h_rib = get_scalar(args, "height", 25.0);
            let origin = get_vec3(args, "origin", [20.0, 37.0, 50.0]);
            let pts = [
                [origin[0], origin[1]],
                [origin[0] + len, origin[1]],
                [origin[0] + len, origin[1] + w],
                [origin[0], origin[1] + w],
            ];
            let rib_solid = kernel.extrude_polygon(&pts, [0.0, 0.0, origin[2]], [0.0, 0.0, 1.0], h_rib, 0.0, &tag)?;
            let merged = kernel.boolean_op(base, rib_solid, ConstructiveOpKind::BooleanUnion, &tag)?;
            Ok((merged, ConstructiveOpKind::BooleanUnion, tag))
        }
        "fillet" => {
            let base = cur_handle.ok_or("fillet requires an existing base solid")?;
            let sel = get_selector(args, "target");
            let r = get_scalar(args, "radius", 2.0);
            let (h, _) = kernel.apply_fillet(base, &sel, r, &tag)?;
            Ok((h, ConstructiveOpKind::Fillet, tag))
        }
        "chamfer" => {
            let base = cur_handle.ok_or("chamfer requires an existing base solid")?;
            let sel = get_selector(args, "target");
            let d = get_scalar(args, "distance", 1.5);
            let h = kernel.apply_chamfer(base, &sel, d, &tag)?;
            Ok((h, ConstructiveOpKind::Chamfer, tag))
        }
        "shell" => {
            let base = cur_handle.ok_or("shell requires an existing base solid")?;
            let sel = get_selector(args, "open_faces");
            let t = get_scalar(args, "thickness", 2.0);
            let h = kernel.apply_shell(base, &sel, t, &tag)?;
            Ok((h, ConstructiveOpKind::ShellHollow, tag))
        }
        "sheetmetal_flange" => {
            let dx = get_scalar(args, "length", 120.0);
            let dy = get_scalar(args, "width", 80.0);
            let t = get_scalar(args, "thickness", 2.0);
            let h = kernel.create_box(dx, dy, t, "sheetmetal_flange")?;
            Ok((h, ConstructiveOpKind::SheetMetalFlange, "sheetmetal_flange".into()))
        }
        "loft_g3" | "blend_surface" => {
            let w0 = get_scalar(args, "width", 100.0);
            let d0 = get_scalar(args, "depth", 60.0);
            let h = get_scalar(args, "height", 40.0);
            let taper = get_scalar(args, "taper", 0.65);
            let s0 = vec![[0.0, 0.0, 0.0], [w0, 0.0, 0.0], [w0, d0, 0.0], [0.0, d0, 0.0]];
            let s1 = vec![
                [w0 * (1.0 - taper) * 0.5, d0 * (1.0 - taper) * 0.5, h * 0.5],
                [w0 * (1.0 + taper) * 0.5, d0 * (1.0 - taper) * 0.5, h * 0.5],
                [w0 * (1.0 + taper) * 0.5, d0 * (1.0 + taper) * 0.5, h * 0.5],
                [w0 * (1.0 - taper) * 0.5, d0 * (1.0 + taper) * 0.5, h * 0.5],
            ];
            let s2 = vec![
                [w0 * 0.25, d0 * 0.25, h],
                [w0 * 0.75, d0 * 0.25, h],
                [w0 * 0.75, d0 * 0.75, h],
                [w0 * 0.25, d0 * 0.75, h],
            ];
            let loft_h = kernel.loft_sections(&[s0, s1, s2], &call.op_name)?;
            Ok((loft_h, ConstructiveOpKind::LoftClassA, call.op_name.clone()))
        }
        "route_tube_ybc" | "unfold_dxf" | "export_stp" => {
            let base = cur_handle.ok_or("operation requires an existing solid")?;
            let op_k = if call.op_name == "route_tube_ybc" {
                ConstructiveOpKind::TubeRouteYbc
            } else {
                ConstructiveOpKind::SheetMetalFlange
            };
            Ok((base, op_k, call.op_name.clone()))
        }
        other => Err(format!("Unsupported AetherScript pipeline operation '{}'", other)),
    }
}

fn compute_step_hash(prev: u64, op_name: &str, args: &[(String, EvalVal)]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    prev.hash(&mut h);
    op_name.hash(&mut h);
    for (k, v) in args {
        k.hash(&mut h);
        match v {
            EvalVal::Scalar(x) => ((x * 1e6).round() as i64).hash(&mut h),
            EvalVal::Vec3(arr) => {
                for x in arr {
                    ((x * 1e6).round() as i64).hash(&mut h);
                }
            }
            EvalVal::Text(s) => s.hash(&mut h),
            EvalVal::Selector(sel) => format!("{:?}", sel).hash(&mut h),
        }
    }
    h.finish()
}
