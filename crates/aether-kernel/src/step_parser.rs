use crate::exact_brep::{
    Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, ParametricCurve2D, StepPmiAnnotation,
    TopoAdvancedFace, TopoEdge, TopoLoop, TopoOrientedCoEdge, TopoShell, TopoVertex,
};
use nalgebra::{Point2, Point3, Vector2, Vector3};
use std::collections::{BTreeMap, HashMap};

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
        let data_sec = strip_step_comments(&data_body[..data_end]);

        for raw_stmt in split_step_statements(&data_sec) {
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
        // Locate MANIFOLD_SOLID_BREP or FACETED_BREP
        let mut brep_name = "ParsedSolid".to_string();
        let mut shell_id = None;
        for target_kind in ["MANIFOLD_SOLID_BREP", "FACETED_BREP"] {
            for body in self.entities.values() {
                if let Some((etype, args)) = split_entity_call(body) {
                    if etype == target_kind {
                        let parts = split_top_level_args(args);
                        if parts.len() >= 2 {
                            brep_name = unquote(&parts[0]);
                            shell_id = parse_ref(&parts[1]);
                            break;
                        }
                    }
                }
            }
            if shell_id.is_some() {
                break;
            }
        }
        let shell_eid = shell_id.ok_or_else(|| "No MANIFOLD_SOLID_BREP or FACETED_BREP found in STEP".to_string())?;
        let shell_body = self
            .entities
            .get(&shell_eid)
            .ok_or_else(|| format!("Missing shell #{}", shell_eid))?;
        let (shell_type, shell_args) =
            split_entity_call(shell_body).ok_or_else(|| "Invalid CLOSED_SHELL syntax".to_string())?;
        let is_closed = shell_type == "CLOSED_SHELL";
        let s_parts = split_top_level_args(shell_args);
        let face_refs = parse_ref_list(s_parts.get(1).map(String::as_str).unwrap_or("()"));

        let mut vertices = BTreeMap::new();
        let mut edges = BTreeMap::new();
        let mut faces = BTreeMap::new();
        let mut face_ids = Vec::with_capacity(face_refs.len());
        let mut poly_edge_map: HashMap<(u32, u32), u32> = HashMap::new();
        let mut next_synth_eid: u32 = self.entities.keys().copied().max().unwrap_or(0) + 1;

        for f_step_id in face_refs {
            let f_body = self
                .entities
                .get(&f_step_id)
                .ok_or_else(|| format!("Missing ADVANCED_FACE/FACE_SURFACE #{}", f_step_id))?;
            let (_, f_args) = split_entity_call(f_body).ok_or_else(|| format!("Invalid face entity #{}", f_step_id))?;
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
                let (b_type, b_args) = split_entity_call(b_body).ok_or_else(|| format!("Invalid bound #{}", b_ref))?;
                let bp = split_top_level_args(b_args);
                let is_outer = b_type == "FACE_OUTER_BOUND";
                let el_ref = parse_ref(&bp[1]).ok_or("Missing loop ref")?;
                let lp_ori = parse_bool(&bp[2]);

                let el_body = self
                    .entities
                    .get(&el_ref)
                    .ok_or_else(|| format!("Missing loop #{}", el_ref))?;
                let (el_type, el_args) = split_entity_call(el_body).ok_or("Invalid loop entity")?;
                let elp = split_top_level_args(el_args);

                let mut coedges = Vec::new();
                if el_type == "POLY_LOOP" {
                    let cp_refs = parse_ref_list(&elp[1]);
                    let m = cp_refs.len();
                    for cp_id in &cp_refs {
                        if let std::collections::btree_map::Entry::Vacant(v) = vertices.entry(*cp_id) {
                            let pt = self.parse_cartesian_point(*cp_id)?;
                            v.insert(TopoVertex {
                                id: *cp_id,
                                point: pt,
                                tolerance: 1e-6,
                            });
                        }
                    }
                    for i in 0..m {
                        let u = cp_refs[i];
                        let v = cp_refs[(i + 1) % m];
                        let (lo, hi, ori) = if u < v { (u, v, true) } else { (v, u, false) };
                        let eid = *poly_edge_map.entry((lo, hi)).or_insert_with(|| {
                            let id = next_synth_eid;
                            next_synth_eid += 1;
                            let pu = vertices[&lo].point;
                            let pv = vertices[&hi].point;
                            let dvec = pv - pu;
                            let len = dvec.norm().max(1e-9);
                            edges.insert(
                                id,
                                TopoEdge {
                                    id,
                                    start_vertex_id: lo,
                                    end_vertex_id: hi,
                                    curve_3d: ExactCurve3D::Line {
                                        origin: pu,
                                        dir: dvec / len,
                                    },
                                    t_start: 0.0,
                                    t_end: len,
                                    same_sense: true,
                                    tolerance: 1e-6,
                                    provenance_feature: prov.clone(),
                                },
                            );
                            id
                        });
                        coedges.push(TopoOrientedCoEdge {
                            edge_id: eid,
                            orientation: ori,
                            pcurve_uv: None,
                        });
                    }
                } else {
                    let oe_refs = parse_ref_list(&elp[1]);
                    coedges.reserve(oe_refs.len());
                    let mut edge_seen_on_loop: HashMap<u32, usize> = HashMap::new();
                    for oe_ref in oe_refs {
                        let oe_body = self
                            .entities
                            .get(&oe_ref)
                            .ok_or_else(|| format!("Missing ORIENTED_EDGE #{}", oe_ref))?;
                        let (_, oe_args) = split_entity_call(oe_body).ok_or("Invalid ORIENTED_EDGE")?;
                        let oep = split_top_level_args(oe_args);
                        let ec_ref = parse_ref(&oep[3]).ok_or("Missing EDGE_CURVE ref")?;
                        let ori = parse_bool(&oep[4]);

                        if let std::collections::btree_map::Entry::Vacant(e) = edges.entry(ec_ref) {
                            let edge = self.parse_edge_curve(ec_ref, &mut vertices)?;
                            e.insert(edge);
                        }
                        let occ_idx = *edge_seen_on_loop.entry(ec_ref).or_insert(0);
                        edge_seen_on_loop.insert(ec_ref, occ_idx + 1);
                        let pcurve_uv = self.try_parse_edge_pcurve_for_surface(ec_ref, surf_ref, occ_idx);
                        coedges.push(TopoOrientedCoEdge {
                            edge_id: ec_ref,
                            orientation: ori,
                            pcurve_uv,
                        });
                    }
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
                        let (nom, up, lo) = if let Some(rest) = desc.strip_prefix("plus_minus_bounds:") {
                            let nums: Vec<f64> = rest.split('/').filter_map(|s| s.trim().parse::<f64>().ok()).collect();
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

    fn parse_vertex_point(&self, vp_id: u32, vertices: &mut BTreeMap<u32, TopoVertex>) -> Result<u32, String> {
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
        let loc_id = parse_ref(parts.get(1).map(String::as_str).unwrap_or("")).ok_or("Missing placement loc")?;
        let loc = self.parse_cartesian_point(loc_id)?;
        let z = parts
            .get(2)
            .and_then(|s| parse_ref(s))
            .map(|zid| self.parse_direction(zid))
            .transpose()?
            .unwrap_or_else(Vector3::z);
        let x = match parts.get(3).and_then(|s| parse_ref(s)) {
            Some(xid) => self.parse_direction(xid)?,
            None => {
                // ISO 10303-42 default ref_direction: orthogonalized +X (or +Y if Z // X)
                let hint = if z.x.abs() < 0.999 { Vector3::x() } else { Vector3::y() };
                (hint - z * hint.dot(&z)).normalize()
            }
        };
        Ok(Axis2Placement3D::new(loc, z, x))
    }

    fn parse_cartesian_point_2d(&self, id: u32) -> Result<Point2<f64>, String> {
        let body = self
            .entities
            .get(&id)
            .ok_or_else(|| format!("Missing 2D CARTESIAN_POINT #{}", id))?;
        let (_, args) = split_entity_call(body).ok_or("Invalid 2D CARTESIAN_POINT")?;
        let parts = split_top_level_args(args);
        let coords = parse_float_tuple(&parts[1])?;
        if coords.len() < 2 {
            return Err(format!("2D CARTESIAN_POINT #{} has < 2 coords", id));
        }
        Ok(Point2::new(coords[0], coords[1]))
    }

    fn parse_direction_2d(&self, id: u32) -> Result<Vector2<f64>, String> {
        let body = self
            .entities
            .get(&id)
            .ok_or_else(|| format!("Missing 2D DIRECTION #{}", id))?;
        let (_, args) = split_entity_call(body).ok_or("Invalid 2D DIRECTION")?;
        let parts = split_top_level_args(args);
        let coords = parse_float_tuple(&parts[1])?;
        if coords.len() < 2 {
            return Err(format!("2D DIRECTION #{} has < 2 coords", id));
        }
        let v = Vector2::new(coords[0], coords[1]);
        Ok(if v.norm_squared() > 1e-16 {
            v.normalize()
        } else {
            Vector2::x()
        })
    }

    fn parse_vector_2d(&self, id: u32) -> Result<Vector2<f64>, String> {
        let body = self
            .entities
            .get(&id)
            .ok_or_else(|| format!("Missing 2D VECTOR #{}", id))?;
        let (_, args) = split_entity_call(body).ok_or("Invalid 2D VECTOR")?;
        let parts = split_top_level_args(args);
        let dir_id = parse_ref(&parts[1]).ok_or("Missing 2D VECTOR dir ref")?;
        let dir = self.parse_direction_2d(dir_id)?;
        let mag = parts[2].trim().parse::<f64>().unwrap_or(1.0);
        Ok(dir * mag)
    }

    fn parse_curve_2d(&self, id: u32) -> Option<ParametricCurve2D> {
        let body = self.entities.get(&id)?;
        if body.starts_with('(') {
            let bsc_args = extract_complex_subcall(body, "B_SPLINE_CURVE")?;
            let bp = split_top_level_args(bsc_args);
            let degree: usize = bp.first()?.trim().parse().unwrap_or(3);
            let cp_refs = parse_ref_list(bp.get(1)?);
            let control_points: Vec<Point2<f64>> = cp_refs
                .into_iter()
                .map(|r| self.parse_cartesian_point_2d(r))
                .collect::<Result<_, _>>()
                .ok()?;
            let k_args = extract_complex_subcall(body, "B_SPLINE_CURVE_WITH_KNOTS")?;
            let kp = split_top_level_args(k_args);
            let multiplicities: Vec<usize> = parse_float_tuple(kp.first()?)
                .ok()?
                .into_iter()
                .map(|v| v.round() as usize)
                .collect();
            let knots = parse_float_tuple(kp.get(1)?).ok()?;
            let weights = extract_complex_subcall(body, "RATIONAL_B_SPLINE_CURVE").and_then(|wa| {
                let wp = split_top_level_args(wa);
                wp.first().and_then(|s| parse_float_tuple(s).ok())
            });
            return Some(ParametricCurve2D::BSplineCurve2D {
                degree,
                control_points,
                weights,
                knots,
                multiplicities,
            });
        }
        let (etype, args) = split_entity_call(body)?;
        let parts = split_top_level_args(args);
        match etype.as_str() {
            "LINE" => {
                let pt_id = parse_ref(parts.get(1)?)?;
                let vec_id = parse_ref(parts.get(2)?)?;
                let origin = self.parse_cartesian_point_2d(pt_id).ok()?;
                let dir = self.parse_vector_2d(vec_id).ok()?;
                Some(ParametricCurve2D::Line2D { origin, dir })
            }
            "CIRCLE" | "ELLIPSE" => {
                let ax_id = parse_ref(parts.get(1)?)?;
                let ax_body = self.entities.get(&ax_id)?;
                let (_, ax_args) = split_entity_call(ax_body)?;
                let axp = split_top_level_args(ax_args);
                let c_id = parse_ref(axp.get(1)?)?;
                let center = self.parse_cartesian_point_2d(c_id).ok()?;
                let dir_u = axp
                    .get(2)
                    .and_then(|s| parse_ref(s))
                    .and_then(|d| self.parse_direction_2d(d).ok())
                    .unwrap_or_else(Vector2::x);
                let r1 = parts.get(2)?.trim().parse::<f64>().ok()?;
                if etype == "CIRCLE" && (dir_u - Vector2::x()).norm() < 1e-9 {
                    Some(ParametricCurve2D::Circle2D { center, radius: r1 })
                } else {
                    let r2 = if etype == "ELLIPSE" {
                        parts.get(3)?.trim().parse::<f64>().ok()?
                    } else {
                        r1
                    };
                    let dir_v = Vector2::new(-dir_u.y, dir_u.x);
                    Some(ParametricCurve2D::Ellipse2D {
                        center,
                        axis_u: dir_u * r1,
                        axis_v: dir_v * r2,
                    })
                }
            }
            "B_SPLINE_CURVE_WITH_KNOTS" => {
                let degree: usize = parts.get(1)?.trim().parse().unwrap_or(3);
                let cp_refs = parse_ref_list(parts.get(2)?);
                let control_points: Vec<Point2<f64>> = cp_refs
                    .into_iter()
                    .map(|r| self.parse_cartesian_point_2d(r))
                    .collect::<Result<_, _>>()
                    .ok()?;
                let multiplicities: Vec<usize> = parse_float_tuple(parts.get(6)?)
                    .ok()?
                    .into_iter()
                    .map(|v| v.round() as usize)
                    .collect();
                let knots = parse_float_tuple(parts.get(7)?).ok()?;
                Some(ParametricCurve2D::BSplineCurve2D {
                    degree,
                    control_points,
                    weights: None,
                    knots,
                    multiplicities,
                })
            }
            _ => None,
        }
    }

    fn try_parse_edge_pcurve_for_surface(
        &self,
        ec_id: u32,
        target_surf_ref: u32,
        occ_idx: usize,
    ) -> Option<ParametricCurve2D> {
        let ec_body = self.entities.get(&ec_id)?;
        let (_, ec_args) = split_entity_call(ec_body)?;
        let ec_parts = split_top_level_args(ec_args);
        let c_ref = parse_ref(ec_parts.get(3)?)?;
        let c_body = self.entities.get(&c_ref)?;
        let (ctype, cargs) = split_entity_call(c_body)?;
        if ctype != "SURFACE_CURVE" && ctype != "SEAM_CURVE" {
            return None;
        }
        let cp = split_top_level_args(cargs);
        let geom_refs = parse_ref_list(cp.get(2)?);
        let mut matched: Vec<ParametricCurve2D> = Vec::new();
        for gref in geom_refs {
            let gbody = self.entities.get(&gref)?;
            let (gtype, gargs) = split_entity_call(gbody)?;
            if gtype != "PCURVE" {
                continue;
            }
            let gp = split_top_level_args(gargs);
            let surf_id = parse_ref(gp.get(1)?)?;
            if surf_id != target_surf_ref {
                continue;
            }
            let def_rep_id = parse_ref(gp.get(2)?)?;
            let def_body = self.entities.get(&def_rep_id)?;
            let (_, def_args) = split_entity_call(def_body)?;
            let dp = split_top_level_args(def_args);
            let item_refs = parse_ref_list(dp.get(1)?);
            if let Some(&c2d_ref) = item_refs.first() {
                if let Some(pc) = self.parse_curve_2d(c2d_ref) {
                    matched.push(pc);
                }
            }
        }
        if matched.is_empty() {
            None
        } else if occ_idx < matched.len() {
            Some(matched.swap_remove(occ_idx))
        } else {
            Some(matched.swap_remove(0))
        }
    }

    fn parse_edge_curve(&self, ec_id: u32, vertices: &mut BTreeMap<u32, TopoVertex>) -> Result<TopoEdge, String> {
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
        let (t_start, t_end) = match &curve_3d {
            ExactCurve3D::Line { origin, dir } => {
                let d2 = dir.norm_squared().max(1e-18);
                let ts = (p_s - origin).dot(dir) / d2;
                let te = (p_e - origin).dot(dir) / d2;
                if (te - ts).abs() < 1e-12 {
                    (0.0, (p_e - p_s).norm())
                } else {
                    (ts, te)
                }
            }
            ExactCurve3D::Circle { placement, .. } | ExactCurve3D::Ellipse { placement, .. } => {
                // The circle/ellipse parameter is the *curve's own* angle measured from the
                // placement's reference direction; the step file (correctly) stores no trim
                // parameters, so the interval has to be recovered from the two edge vertices.
                //
                // Never normalise that angle into `[0, 2*pi)`: the angle the geometry actually
                // has is `atan2`'s natural branch `(-pi, pi]`, and the writer's PCURVEs are
                // parameterised over exactly the same interval as the 3D curve. Forcing the
                // start angle to `[0, 2*pi)` silently moves it by one full turn (an arc from
                // u = -0.985 to +0.985 came back as 5.298 -> 7.268), and every PCURVE whose
                // knot domain is the original interval then evaluates *outside* its domain and
                // clamps to a constant. That is the defect behind the unstable
                // "pocket cut into a hole wall" STEP round trip (register A08): the cylindrical
                // face's trim loops collapsed to straight chords and the re-imported volume was
                // 1.6 % high. Closed edges (start vertex == end vertex) are the same formula
                // with `a_e == a_s`: the seam parameter must stay at the vertex angle, so the
                // edge starts at its own vertex and sweeps one full turn.
                let x_ax = placement.ref_direction_x;
                let y_ax = placement.axis_y();
                let rel_s = p_s - placement.location;
                let a_s = rel_s.dot(&y_ax).atan2(rel_s.dot(&x_ax));
                let a_e = (p_e - placement.location)
                    .dot(&y_ax)
                    .atan2((p_e - placement.location).dot(&x_ax));
                let dt = if sense {
                    let d = (a_e - a_s).rem_euclid(std::f64::consts::TAU);
                    if d < 1e-9 {
                        std::f64::consts::TAU
                    } else {
                        d
                    }
                } else {
                    let d = (a_s - a_e).rem_euclid(std::f64::consts::TAU);
                    if d < 1e-9 {
                        -std::f64::consts::TAU
                    } else {
                        -d
                    }
                };
                (a_s, a_s + dt)
            }
            ExactCurve3D::BSplineWithKnots { unique_knots, .. } => (
                *unique_knots.first().unwrap_or(&0.0),
                *unique_knots.last().unwrap_or(&1.0),
            ),
        };

        Ok(TopoEdge {
            id: ec_id,
            start_vertex_id: v_start,
            end_vertex_id: v_end,
            curve_3d,
            t_start,
            t_end,
            same_sense: sense,
            tolerance: 1e-7,
            provenance_feature: prov,
        })
    }

    fn parse_curve(&self, id: u32) -> Result<ExactCurve3D, String> {
        let body = self.entities.get(&id).ok_or_else(|| format!("Missing curve #{}", id))?;
        if body.starts_with('(') {
            // Complex entity (e.g. RATIONAL_B_SPLINE_CURVE)
            let bsc_args =
                extract_complex_subcall(body, "B_SPLINE_CURVE").ok_or("Missing B_SPLINE_CURVE in complex curve")?;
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
            let weights = extract_complex_subcall(body, "RATIONAL_B_SPLINE_CURVE").and_then(|w_args| {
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
            "SURFACE_CURVE" | "SEAM_CURVE" => {
                let raw_c3d = parse_ref(&parts[1]).ok_or("Missing underlying 3D curve ref in SURFACE_CURVE")?;
                self.parse_curve(raw_c3d)
            }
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
            let bss_args = extract_complex_subcall(body, "B_SPLINE_SURFACE").ok_or("Missing B_SPLINE_SURFACE")?;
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

fn strip_step_comments(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut in_quote = false;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            in_quote = !in_quote;
            out.push('\'');
            i += 1;
        } else if !in_quote && i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            if i + 1 < bytes.len() {
                i += 2;
            }
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

fn split_step_statements(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut in_quote = false;
    let mut start = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\'' {
            in_quote = !in_quote;
        } else if !in_quote && b == b';' {
            out.push(&s[start..i]);
            start = i + 1;
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

fn split_entity_call(s: &str) -> Option<(String, &str)> {
    let open = s.find('(')?;
    let close = s.rfind(')')?;
    if close <= open {
        return None;
    }
    let name = s[..open].trim().to_ascii_uppercase();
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
    trimmed.split(',').filter_map(|p| parse_ref(p.trim())).collect()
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
