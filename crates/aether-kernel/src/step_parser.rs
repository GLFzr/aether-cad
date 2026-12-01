use crate::exact_brep::{
    Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, StepPmiAnnotation,
    TopoAdvancedFace, TopoEdge, TopoLoop, TopoOrientedCoEdge, TopoShell, TopoVertex,
};
use nalgebra::{Point3, Vector3};
use std::collections::BTreeMap;

/// ISO 10303-21 (.stp / .step) Part 21 Parser & Exact B-Rep Reconstructor.
pub struct StepPart21Parser {
    entities: BTreeMap<u32, String>,
    pub is_ap242: bool,
}

impl StepPart21Parser {
    pub fn parse_stp_to_solid(stp_text: &str) -> Result<ExactManifoldSolidBRep, String> {
        if !stp_text.contains("ISO-10303-21;") {
            return Err("Missing ISO-10303-21 header".into());
        }
        let is_ap242 = stp_text.contains("AP242_MANAGED_MODEL_BASED_3D_ENGINEERING");
        let mut entities = BTreeMap::new();

        // Extract DATA; ... ENDSEC;
        let data_start = stp_text
            .find("DATA;")
            .ok_or_else(|| "Missing DATA; section".to_string())?;
        let data_body = &stp_text[data_start + 5..];
        let data_end = data_body
            .find("ENDSEC;")
            .ok_or_else(|| "Missing ENDSEC; after DATA".to_string())?;
        let data_sec = &data_body[..data_end];

        for raw_stmt in data_sec.split(';') {
            let stmt = raw_stmt.trim();
            if stmt.is_empty() || !stmt.starts_with('#') {
                continue;
            }
            if let Some(eq_pos) = stmt.find('=') {
                let id_str = stmt[1..eq_pos].trim();
                if let Ok(id) = id_str.parse::<u32>() {
                    let body = stmt[eq_pos + 1..].trim().to_string();
                    entities.insert(id, body);
                }
            }
        }

        let parser = Self { entities, is_ap242 };
        parser.reconstruct_solid()
    }

    fn reconstruct_solid(&self) -> Result<ExactManifoldSolidBRep, String> {
        // Locate MANIFOLD_SOLID_BREP
        let mut brep_name = "ParsedSolid".to_string();
        let mut shell_id = None;
        for body in self.entities.values() {
            if let Some((etype, args)) = split_entity_call(body) {
                if etype == "MANIFOLD_SOLID_BREP" {
                    let parts = split_top_level_args(args);
                    if parts.len() >= 2 {
                        brep_name = unquote(&parts[0]);
                        shell_id = parse_ref(&parts[1]);
                        break;
                    }
                }
            }
        }
        let shell_eid = shell_id.ok_or_else(|| "No MANIFOLD_SOLID_BREP found in STEP".to_string())?;
        let shell_body = self
            .entities
            .get(&shell_eid)
            .ok_or_else(|| format!("Missing shell #{}", shell_eid))?;
        let (shell_type, shell_args) = split_entity_call(shell_body)
            .ok_or_else(|| "Invalid CLOSED_SHELL syntax".to_string())?;
        let is_closed = shell_type == "CLOSED_SHELL";
        let s_parts = split_top_level_args(shell_args);
        let face_refs = parse_ref_list(s_parts.get(1).map(String::as_str).unwrap_or("()"));

        let mut vertices = BTreeMap::new();
        let mut edges = BTreeMap::new();
        let mut faces = BTreeMap::new();
        let mut face_ids = Vec::with_capacity(face_refs.len());

        for f_step_id in face_refs {
            let f_body = self
                .entities
                .get(&f_step_id)
                .ok_or_else(|| format!("Missing ADVANCED_FACE #{}", f_step_id))?;
            let (_, f_args) = split_entity_call(f_body)
                .ok_or_else(|| format!("Invalid ADVANCED_FACE #{}", f_step_id))?;
            let fp = split_top_level_args(f_args);
            let prov = unquote(&fp[0]);
            let bound_refs = parse_ref_list(&fp[1]);
            let surf_ref = parse_ref(&fp[2]).ok_or("Missing surface ref")?;
            let same_sense = parse_bool(&fp[3]);

            let surface = self.parse_surface(surf_ref)?;
            let mut bounds = Vec::with_capacity(bound_refs.len());
            for b_ref in bound_refs {
                let b_body = self
                    .entities
                    .get(&b_ref)
                    .ok_or_else(|| format!("Missing bound #{}", b_ref))?;
                let (b_type, b_args) = split_entity_call(b_body)
                    .ok_or_else(|| format!("Invalid bound #{}", b_ref))?;
                let bp = split_top_level_args(b_args);
                let is_outer = b_type == "FACE_OUTER_BOUND";
                let el_ref = parse_ref(&bp[1]).ok_or("Missing EDGE_LOOP ref")?;
                let lp_ori = parse_bool(&bp[2]);

                let el_body = self
                    .entities
                    .get(&el_ref)
                    .ok_or_else(|| format!("Missing EDGE_LOOP #{}", el_ref))?;
                let (_, el_args) = split_entity_call(el_body).ok_or("Invalid EDGE_LOOP")?;
                let elp = split_top_level_args(el_args);
                let oe_refs = parse_ref_list(&elp[1]);

                let mut coedges = Vec::with_capacity(oe_refs.len());
                for oe_ref in oe_refs {
                    let oe_body = self
                        .entities
                        .get(&oe_ref)
                        .ok_or_else(|| format!("Missing ORIENTED_EDGE #{}", oe_ref))?;
                    let (_, oe_args) =
                        split_entity_call(oe_body).ok_or("Invalid ORIENTED_EDGE")?;
                    let oep = split_top_level_args(oe_args);
                    let ec_ref = parse_ref(&oep[3]).ok_or("Missing EDGE_CURVE ref")?;
                    let ori = parse_bool(&oep[4]);

                    if let std::collections::btree_map::Entry::Vacant(e) = edges.entry(ec_ref) {
                        let edge = self.parse_edge_curve(ec_ref, &mut vertices)?;
                        e.insert(edge);
                    }
                    coedges.push(TopoOrientedCoEdge {
                        edge_id: ec_ref,
                        orientation: ori,
                        pcurve_uv: None,
                    });
                }

                bounds.push(TopoLoop {
                    id: b_ref,
                    is_outer_bound: is_outer,
                    coedges,
                    orientation: lp_ori,
                });
            }

            faces.insert(
                f_step_id,
                TopoAdvancedFace {
                    id: f_step_id,
                    surface,
                    same_sense,
                    bounds,
                    provenance_feature: prov,
                    rgb_color: None,
                },
            );
            face_ids.push(f_step_id);
        }

        // Parse AP242 PMI annotations
        let mut pmi_annotations = Vec::new();
        for body in self.entities.values() {
            if let Some((etype, args)) = split_entity_call(body) {
                let parts = split_top_level_args(args);
                match etype.as_str() {
                    "DATUM_FEATURE" if !parts.is_empty() => {
                        pmi_annotations.push(StepPmiAnnotation::DatumFeature {
                            label: unquote(&parts[0]),
                            target_face_ids: vec![],
                        });
                    }
                    "GEOMETRIC_TOLERANCE" if parts.len() >= 3 => {
                        let kind = unquote(&parts[0]);
                        let zone = parse_ref(&parts[2])
                            .and_then(|id| self.parse_length_measure_with_unit(id))
                            .unwrap_or(0.0);
                        pmi_annotations.push(StepPmiAnnotation::GeometricTolerance {
                            kind,
                            tolerance_zone_mm: zone,
                            datum_refs: vec![],
                            target_face_ids: vec![],
                        });
                    }
                    "DIMENSIONAL_SIZE_WITH_PATH" if parts.len() >= 2 => {
                        let name = unquote(&parts[0]);
                        let desc = unquote(&parts[1]);
                        let (nom, up, lo) = if let Some(rest) = desc.strip_prefix("plus_minus_bounds:")
                        {
                            let nums: Vec<f64> = rest
                                .split('/')
                                .filter_map(|s| s.trim().parse::<f64>().ok())
                                .collect();
                            if nums.len() == 3 {
                                (nums[0], nums[1], nums[2])
                            } else {
                                (0.0, 0.0, 0.0)
                            }
                        } else {
                            (0.0, 0.0, 0.0)
                        };
                        pmi_annotations.push(StepPmiAnnotation::DimensionalSizeWithTolerance {
                            name,
                            nominal_mm: nom,
                            upper_dev_mm: up,
                            lower_dev_mm: lo,
                            target_face_ids: vec![],
                        });
                    }
                    _ => {}
                }
            }
        }

        Ok(ExactManifoldSolidBRep {
            name: brep_name,
            outer_shell: TopoShell {
                id: shell_eid,
                is_closed,
                face_ids,
            },
            void_shells: vec![],
            vertices,
            edges,
            faces,
            pmi_annotations,
        })
    }

    fn parse_length_measure_with_unit(&self, id: u32) -> Option<f64> {
        let body = self.entities.get(&id)?;
        let (_, args) = split_entity_call(body)?;
        let parts = split_top_level_args(args);
        let first = parts.first()?;
        if let Some((_, inner)) = split_entity_call(first) {
            inner.trim().parse::<f64>().ok()
        } else {
            first.trim().parse::<f64>().ok()
        }
    }

    fn parse_vertex_point(
        &self,
        vp_id: u32,
        vertices: &mut BTreeMap<u32, TopoVertex>,
    ) -> Result<u32, String> {
        if vertices.contains_key(&vp_id) {
            return Ok(vp_id);
        }
        let body = self
            .entities
            .get(&vp_id)
            .ok_or_else(|| format!("Missing VERTEX_POINT #{}", vp_id))?;
        let (_, args) = split_entity_call(body).ok_or("Invalid VERTEX_POINT")?;
        let parts = split_top_level_args(args);
        let cp_id = parse_ref(&parts[1]).ok_or("Missing CARTESIAN_POINT ref")?;
        let pt = self.parse_cartesian_point(cp_id)?;
        vertices.insert(
            vp_id,
            TopoVertex {
                id: vp_id,
                point: pt,
                tolerance: 1e-7,
            },
        );
        Ok(vp_id)
    }

    fn parse_cartesian_point(&self, id: u32) -> Result<Point3<f64>, String> {
        let body = self
            .entities
            .get(&id)
            .ok_or_else(|| format!("Missing CARTESIAN_POINT #{}", id))?;
        let (_, args) = split_entity_call(body).ok_or("Invalid CARTESIAN_POINT")?;
        let parts = split_top_level_args(args);
        let coords = parse_float_tuple(&parts[1])?;
        Ok(Point3::new(coords[0], coords[1], coords[2]))
    }

    fn parse_direction(&self, id: u32) -> Result<Vector3<f64>, String> {
        let body = self
            .entities
            .get(&id)
            .ok_or_else(|| format!("Missing DIRECTION #{}", id))?;
        let (_, args) = split_entity_call(body).ok_or("Invalid DIRECTION")?;
        let parts = split_top_level_args(args);
        let coords = parse_float_tuple(&parts[1])?;
        Ok(Vector3::new(coords[0], coords[1], coords[2]).normalize())
    }

    fn parse_vector(&self, id: u32) -> Result<Vector3<f64>, String> {
        let body = self
            .entities
            .get(&id)
            .ok_or_else(|| format!("Missing VECTOR #{}", id))?;
        let (_, args) = split_entity_call(body).ok_or("Invalid VECTOR")?;
        let parts = split_top_level_args(args);
        let dir_id = parse_ref(&parts[1]).ok_or("Missing VECTOR dir ref")?;
        let dir = self.parse_direction(dir_id)?;
        let mag = parts[2].trim().parse::<f64>().unwrap_or(1.0);
        Ok(dir * mag)
    }

    fn parse_axis2_placement_3d(&self, id: u32) -> Result<Axis2Placement3D, String> {
        let body = self
            .entities
            .get(&id)
            .ok_or_else(|| format!("Missing AXIS2_PLACEMENT_3D #{}", id))?;
        let (_, args) = split_entity_call(body).ok_or("Invalid AXIS2_PLACEMENT_3D")?;
        let parts = split_top_level_args(args);
        let loc_id = parse_ref(&parts[1]).ok_or("Missing placement loc")?;
        let z_id = parse_ref(&parts[2]).ok_or("Missing placement z")?;
        let x_id = parse_ref(&parts[3]).ok_or("Missing placement x")?;
        let loc = self.parse_cartesian_point(loc_id)?;
        let z = self.parse_direction(z_id)?;
        let x = self.parse_direction(x_id)?;
        Ok(Axis2Placement3D::new(loc, z, x))
    }

    fn parse_edge_curve(
        &self,
        ec_id: u32,
        vertices: &mut BTreeMap<u32, TopoVertex>,
    ) -> Result<TopoEdge, String> {
        let body = self
            .entities
            .get(&ec_id)
            .ok_or_else(|| format!("Missing EDGE_CURVE #{}", ec_id))?;
        let (_, args) = split_entity_call(body).ok_or("Invalid EDGE_CURVE")?;
        let parts = split_top_level_args(args);
        let prov = unquote(&parts[0]);
        let v_start = parse_ref(&parts[1]).ok_or("Missing start vertex")?;
        let v_end = parse_ref(&parts[2]).ok_or("Missing end vertex")?;
        let c_ref = parse_ref(&parts[3]).ok_or("Missing curve ref")?;
        let sense = parse_bool(&parts[4]);

        self.parse_vertex_point(v_start, vertices)?;
        self.parse_vertex_point(v_end, vertices)?;
        let curve_3d = self.parse_curve(c_ref)?;
        let p_s = vertices[&v_start].point;
        let p_e = vertices[&v_end].point;
        let t_end = match &curve_3d {
            ExactCurve3D::Line { .. } => (p_e - p_s).norm(),
            ExactCurve3D::Circle { .. } | ExactCurve3D::Ellipse { .. } => std::f64::consts::TAU,
            ExactCurve3D::BSplineWithKnots { unique_knots, .. } => {
                *unique_knots.last().unwrap_or(&1.0)
            }
        };

        Ok(TopoEdge {
            id: ec_id,
            start_vertex_id: v_start,
            end_vertex_id: v_end,
            curve_3d,
            t_start: 0.0,
            t_end,
            same_sense: sense,
            tolerance: 1e-7,
            provenance_feature: prov,
        })
    }

    fn parse_curve(&self, id: u32) -> Result<ExactCurve3D, String> {
        let body = self
            .entities
            .get(&id)
            .ok_or_else(|| format!("Missing curve #{}", id))?;
        if body.starts_with('(') {
            // Complex entity (e.g. RATIONAL_B_SPLINE_CURVE)
            let bsc_args = extract_complex_subcall(body, "B_SPLINE_CURVE")
                .ok_or("Missing B_SPLINE_CURVE in complex curve")?;
            let bsc_parts = split_top_level_args(bsc_args);
            let degree: usize = bsc_parts[0].trim().parse().unwrap_or(3);
            let cp_refs = parse_ref_list(&bsc_parts[1]);
            let control_points: Vec<Point3<f64>> = cp_refs
                .into_iter()
                .map(|r| self.parse_cartesian_point(r))
                .collect::<Result<_, _>>()?;
            let is_closed = parse_bool(&bsc_parts[3]);

            let knots_args = extract_complex_subcall(body, "B_SPLINE_CURVE_WITH_KNOTS")
                .ok_or("Missing B_SPLINE_CURVE_WITH_KNOTS")?;
            let kp = split_top_level_args(knots_args);
            let mults: Vec<usize> = parse_float_tuple(&kp[0])?
                .into_iter()
                .map(|v| v.round() as usize)
                .collect();
            let knots = parse_float_tuple(&kp[1])?;
            let weights = extract_complex_subcall(body, "RATIONAL_B_SPLINE_CURVE")
                .and_then(|w_args| {
                    let wp = split_top_level_args(w_args);
                    wp.first().and_then(|s| parse_float_tuple(s).ok())
                });
            return Ok(ExactCurve3D::BSplineWithKnots {
                degree,
                control_points,
                weights,
                unique_knots: knots,
                knot_multiplicities: mults,
                is_closed,
            });
        }

        let (etype, args) = split_entity_call(body).ok_or("Invalid curve entity")?;
        let parts = split_top_level_args(args);
        match etype.as_str() {
            "LINE" => {
                let p_id = parse_ref(&parts[1]).ok_or("Missing LINE point")?;
                let v_id = parse_ref(&parts[2]).ok_or("Missing LINE vector")?;
                Ok(ExactCurve3D::Line {
                    origin: self.parse_cartesian_point(p_id)?,
                    dir: self.parse_vector(v_id)?,
                })
            }
            "CIRCLE" => {
                let ax_id = parse_ref(&parts[1]).ok_or("Missing CIRCLE axis")?;
                let radius = parts[2].trim().parse::<f64>().map_err(|e| e.to_string())?;
                Ok(ExactCurve3D::Circle {
                    placement: self.parse_axis2_placement_3d(ax_id)?,
                    radius,
                })
            }
            "ELLIPSE" => {
                let ax_id = parse_ref(&parts[1]).ok_or("Missing ELLIPSE axis")?;
                let r1 = parts[2].trim().parse::<f64>().map_err(|e| e.to_string())?;
                let r2 = parts[3].trim().parse::<f64>().map_err(|e| e.to_string())?;
                Ok(ExactCurve3D::Ellipse {
                    placement: self.parse_axis2_placement_3d(ax_id)?,
                    semi_axis_1: r1,
                    semi_axis_2: r2,
                })
            }
            "B_SPLINE_CURVE_WITH_KNOTS" => {
                let degree: usize = parts[1].trim().parse().unwrap_or(3);
                let cp_refs = parse_ref_list(&parts[2]);
                let control_points: Vec<Point3<f64>> = cp_refs
                    .into_iter()
                    .map(|r| self.parse_cartesian_point(r))
                    .collect::<Result<_, _>>()?;
                let is_closed = parse_bool(&parts[4]);
                let mults: Vec<usize> = parse_float_tuple(&parts[6])?
                    .into_iter()
                    .map(|v| v.round() as usize)
                    .collect();
                let knots = parse_float_tuple(&parts[7])?;
                Ok(ExactCurve3D::BSplineWithKnots {
                    degree,
                    control_points,
                    weights: None,
                    unique_knots: knots,
                    knot_multiplicities: mults,
                    is_closed,
                })
            }
            other => Err(format!("Unsupported curve type {}", other)),
        }
    }

    fn parse_surface(&self, id: u32) -> Result<ExactSurface3D, String> {
        let body = self
            .entities
            .get(&id)
            .ok_or_else(|| format!("Missing surface #{}", id))?;
        if body.starts_with('(') {
            let bss_args = extract_complex_subcall(body, "B_SPLINE_SURFACE")
                .ok_or("Missing B_SPLINE_SURFACE")?;
            let bp = split_top_level_args(bss_args);
            let u_deg: usize = bp[0].trim().parse().unwrap_or(3);
            let v_deg: usize = bp[1].trim().parse().unwrap_or(3);
            let rows = parse_nested_ref_grid(&bp[2]);
            let mut control_points = Vec::with_capacity(rows.len());
            for row in rows {
                let pts = row
                    .into_iter()
                    .map(|r| self.parse_cartesian_point(r))
                    .collect::<Result<Vec<_>, _>>()?;
                control_points.push(pts);
            }
            let u_closed = parse_bool(&bp[4]);
            let v_closed = parse_bool(&bp[5]);

            let k_args = extract_complex_subcall(body, "B_SPLINE_SURFACE_WITH_KNOTS")
                .ok_or("Missing B_SPLINE_SURFACE_WITH_KNOTS")?;
            let kp = split_top_level_args(k_args);
            let u_mults = parse_float_tuple(&kp[0])?
                .into_iter()
                .map(|v| v.round() as usize)
                .collect();
            let v_mults = parse_float_tuple(&kp[1])?
                .into_iter()
                .map(|v| v.round() as usize)
                .collect();
            let u_knots = parse_float_tuple(&kp[2])?;
            let v_knots = parse_float_tuple(&kp[3])?;
            let weights = extract_complex_subcall(body, "RATIONAL_B_SPLINE_SURFACE")
                .map(|w_args| {
                    let wp = split_top_level_args(w_args);
                    parse_nested_float_grid(&wp[0])
                })
                .transpose()?;

            return Ok(ExactSurface3D::BSplineSurfaceWithKnots {
                u_degree: u_deg,
                v_degree: v_deg,
                control_points,
                weights,
                u_unique_knots: u_knots,
                v_unique_knots: v_knots,
                u_multiplicities: u_mults,
                v_multiplicities: v_mults,
                u_closed,
                v_closed,
            });
        }

        let (etype, args) = split_entity_call(body).ok_or("Invalid surface entity")?;
        let parts = split_top_level_args(args);
        match etype.as_str() {
            "PLANE" => {
                let ax = parse_ref(&parts[1]).ok_or("Missing PLANE axis")?;
                Ok(ExactSurface3D::Plane {
                    placement: self.parse_axis2_placement_3d(ax)?,
                })
            }
            "CYLINDRICAL_SURFACE" => {
                let ax = parse_ref(&parts[1]).ok_or("Missing CYLINDER axis")?;
                let r = parts[2].trim().parse::<f64>().map_err(|e| e.to_string())?;
                Ok(ExactSurface3D::Cylindrical {
                    placement: self.parse_axis2_placement_3d(ax)?,
                    radius: r,
                })
            }
            "CONICAL_SURFACE" => {
                let ax = parse_ref(&parts[1]).ok_or("Missing CONE axis")?;
                let r = parts[2].trim().parse::<f64>().map_err(|e| e.to_string())?;
                let a = parts[3].trim().parse::<f64>().map_err(|e| e.to_string())?;
                Ok(ExactSurface3D::Conical {
                    placement: self.parse_axis2_placement_3d(ax)?,
                    radius: r,
                    semi_angle_rad: a,
                })
            }
            "SPHERICAL_SURFACE" => {
                let ax = parse_ref(&parts[1]).ok_or("Missing SPHERE axis")?;
                let r = parts[2].trim().parse::<f64>().map_err(|e| e.to_string())?;
                Ok(ExactSurface3D::Spherical {
                    placement: self.parse_axis2_placement_3d(ax)?,
                    radius: r,
                })
            }
            "TOROIDAL_SURFACE" => {
                let ax = parse_ref(&parts[1]).ok_or("Missing TORUS axis")?;
                let r_maj = parts[2].trim().parse::<f64>().map_err(|e| e.to_string())?;
                let r_min = parts[3].trim().parse::<f64>().map_err(|e| e.to_string())?;
                Ok(ExactSurface3D::Toroidal {
                    placement: self.parse_axis2_placement_3d(ax)?,
                    major_radius: r_maj,
                    minor_radius: r_min,
                })
            }
            "B_SPLINE_SURFACE_WITH_KNOTS" => {
                let u_deg: usize = parts[1].trim().parse().unwrap_or(3);
                let v_deg: usize = parts[2].trim().parse().unwrap_or(3);
                let rows = parse_nested_ref_grid(&parts[3]);
                let mut control_points = Vec::with_capacity(rows.len());
                for row in rows {
                    let pts = row
                        .into_iter()
                        .map(|r| self.parse_cartesian_point(r))
                        .collect::<Result<Vec<_>, _>>()?;
                    control_points.push(pts);
                }
                let u_closed = parse_bool(&parts[5]);
                let v_closed = parse_bool(&parts[6]);
                let u_mults = parse_float_tuple(&parts[8])?
                    .into_iter()
                    .map(|v| v.round() as usize)
                    .collect();
                let v_mults = parse_float_tuple(&parts[9])?
                    .into_iter()
                    .map(|v| v.round() as usize)
                    .collect();
                let u_knots = parse_float_tuple(&parts[10])?;
                let v_knots = parse_float_tuple(&parts[11])?;
                Ok(ExactSurface3D::BSplineSurfaceWithKnots {
                    u_degree: u_deg,
                    v_degree: v_deg,
                    control_points,
                    weights: None,
                    u_unique_knots: u_knots,
                    v_unique_knots: v_knots,
                    u_multiplicities: u_mults,
                    v_multiplicities: v_mults,
                    u_closed,
                    v_closed,
                })
            }
            other => Err(format!("Unsupported surface type {}", other)),
        }
    }
}

fn split_entity_call(s: &str) -> Option<(String, &str)> {
    let open = s.find('(')?;
    let close = s.rfind(')')?;
    if close <= open {
        return None;
    }
    let name = s[..open].trim().to_string();
    let args = &s[open + 1..close];
    Some((name, args))
}

fn split_top_level_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut in_quote = false;
    let mut start = 0usize;
    let bytes = s.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\'' {
            in_quote = !in_quote;
        } else if !in_quote {
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth -= 1;
            } else if b == b',' && depth == 0 {
                out.push(s[start..i].trim().to_string());
                start = i + 1;
            }
        }
    }
    if start <= s.len() {
        let tail = s[start..].trim();
        if !tail.is_empty() {
            out.push(tail.to_string());
        }
    }
    out
}

fn extract_complex_subcall<'a>(body: &'a str, key: &str) -> Option<&'a str> {
    let pattern = format!("{}(", key);
    let idx = body.find(&pattern)?;
    let open = idx + key.len();
    let mut depth = 0i32;
    let mut in_quote = false;
    for (offset, b) in body[open..].bytes().enumerate() {
        if b == b'\'' {
            in_quote = !in_quote;
        } else if !in_quote {
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth -= 1;
                if depth == 0 {
                    return Some(&body[open + 1..open + offset]);
                }
            }
        }
    }
    None
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2 {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

fn parse_ref(s: &str) -> Option<u32> {
    s.trim().strip_prefix('#')?.parse::<u32>().ok()
}

fn parse_bool(s: &str) -> bool {
    s.trim() == ".T."
}

fn parse_ref_list(s: &str) -> Vec<u32> {
    let trimmed = s.trim().trim_start_matches('(').trim_end_matches(')');
    trimmed
        .split(',')
        .filter_map(|p| parse_ref(p.trim()))
        .collect()
}

fn parse_float_tuple(s: &str) -> Result<Vec<f64>, String> {
    let trimmed = s.trim().trim_start_matches('(').trim_end_matches(')');
    if trimmed.is_empty() {
        return Ok(vec![]);
    }
    trimmed
        .split(',')
        .map(|p| p.trim().parse::<f64>().map_err(|e| e.to_string()))
        .collect()
}

fn strip_outer_parens(s: &str) -> &str {
    let t = s.trim();
    t.strip_prefix('(')
        .and_then(|inner| inner.strip_suffix(')'))
        .unwrap_or(t)
}

fn parse_nested_ref_grid(s: &str) -> Vec<Vec<u32>> {
    let trimmed = strip_outer_parens(s);
    split_top_level_args(trimmed)
        .into_iter()
        .map(|row| parse_ref_list(&row))
        .collect()
}

fn parse_nested_float_grid(s: &str) -> Result<Vec<Vec<f64>>, String> {
    let trimmed = strip_outer_parens(s);
    split_top_level_args(trimmed)
        .into_iter()
        .map(|row| parse_float_tuple(&row))
        .collect()
}
