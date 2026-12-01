use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, EdgeMetadataContract, FaceMetadataContract,
    SurfaceTypeTag, TessellatedSolidContract,
};
use nalgebra::{Point3, Vector3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

use crate::exact_brep::ExactManifoldSolidBRep;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AnalyticalSurface {
    Plane {
        origin: [f64; 3],
        normal: [f64; 3],
    },
    Cylinder {
        origin: [f64; 3],
        axis: [f64; 3],
        radius: f64,
    },
    Cone {
        origin: [f64; 3],
        axis: [f64; 3],
        radius: f64,
        semi_angle_deg: f64,
    },
    Sphere {
        center: [f64; 3],
        radius: f64,
    },
    Torus {
        center: [f64; 3],
        axis: [f64; 3],
        major_radius: f64,
        minor_radius: f64,
    },
    NurbsPatch,
}

impl AnalyticalSurface {
    pub fn kind_tag(&self) -> SurfaceTypeTag {
        match self {
            Self::Plane { .. } => SurfaceTypeTag::Plane,
            Self::Cylinder { .. } => SurfaceTypeTag::Cylinder,
            Self::Cone { .. } => SurfaceTypeTag::Cone,
            Self::Sphere { .. } => SurfaceTypeTag::Sphere,
            Self::Torus { .. } => SurfaceTypeTag::Torus,
            Self::NurbsPatch => SurfaceTypeTag::NurbsFreeform,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BRepFace {
    pub face_id: u32,
    pub surface: AnalyticalSurface,
    pub triangles: Vec<[usize; 3]>,
    pub normal: [f64; 3],
    pub centroid: [f64; 3],
    pub area_mm2: f64,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub provenance_feature: String,
    pub is_inner_cavity: bool,
    pub cylinder_radius_mm: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BRepEdge {
    pub edge_id: u32,
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub midpoint: [f64; 3],
    pub tangent: [f64; 3],
    pub length_mm: f64,
    pub dihedral_angle_deg: f64,
    pub convexity: EdgeConvexityTag,
    pub adjacent_face_ids: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BRepSolid {
    pub name: String,
    pub vertices: Vec<[f64; 3]>,
    pub faces: Vec<BRepFace>,
    pub edges: Vec<BRepEdge>,
    pub exact_brep: Option<ExactManifoldSolidBRep>,
    pub volume_mm3: f64,
    pub surface_area_mm2: f64,
    pub center_of_mass: [f64; 3],
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub is_watertight: bool,
}

/// Internal polygon representation for exact plane-splitting BSP boolean CSG.
#[derive(Debug, Clone)]
pub struct CsgPoly {
    pub verts: Vec<Vector3<f64>>,
    pub normal: Vector3<f64>,
    pub surface: AnalyticalSurface,
    pub provenance_feature: String,
    pub is_inner_cavity: bool,
    pub group_key: u64,
}

impl CsgPoly {
    pub fn plane_d(&self) -> f64 {
        self.normal.dot(&self.verts[0])
    }

    pub fn flipped(&self) -> Self {
        let mut v = self.verts.clone();
        v.reverse();
        Self {
            verts: v,
            normal: -self.normal,
            surface: self.surface.clone(),
            provenance_feature: self.provenance_feature.clone(),
            is_inner_cavity: !self.is_inner_cavity,
            group_key: self.group_key,
        }
    }

    pub fn area(&self) -> f64 {
        if self.verts.len() < 3 {
            return 0.0;
        }
        let v0 = self.verts[0];
        let mut acc = Vector3::zeros();
        for i in 1..(self.verts.len() - 1) {
            acc += (self.verts[i] - v0).cross(&(self.verts[i + 1] - v0));
        }
        0.5 * acc.norm()
    }
}

#[derive(Debug, Clone)]
struct BspNode {
    normal: Vector3<f64>,
    d: f64,
    _coplanar: Vec<CsgPoly>,
    front: Option<Box<BspNode>>,
    back: Option<Box<BspNode>>,
}

const BSP_EPS: f64 = 1e-4;

fn classify_point(n: &Vector3<f64>, d: f64, p: &Vector3<f64>) -> i8 {
    let t = n.dot(p) - d;
    if t < -BSP_EPS {
        -1
    } else if t > BSP_EPS {
        1
    } else {
        0
    }
}

fn split_polygon(
    n: &Vector3<f64>,
    d: f64,
    poly: &CsgPoly,
    coplanar_front: &mut Vec<CsgPoly>,
    coplanar_back: &mut Vec<CsgPoly>,
    front: &mut Vec<CsgPoly>,
    back: &mut Vec<CsgPoly>,
) {
    let mut poly_type = 0i8;
    let mut types = Vec::with_capacity(poly.verts.len());
    for v in &poly.verts {
        let t = classify_point(n, d, v);
        poly_type |= if t == 1 {
            1
        } else if t == -1 {
            2
        } else {
            0
        };
        types.push(t);
    }

    match poly_type {
        0 => {
            if n.dot(&poly.normal) > 0.0 {
                coplanar_front.push(poly.clone());
            } else {
                coplanar_back.push(poly.clone());
            }
        }
        1 => front.push(poly.clone()),
        2 => back.push(poly.clone()),
        _ => {
            let mut f_verts = Vec::new();
            let mut b_verts = Vec::new();
            let len = poly.verts.len();
            for i in 0..len {
                let j = (i + 1) % len;
                let ti = types[i];
                let tj = types[j];
                let vi = poly.verts[i];
                let vj = poly.verts[j];
                if ti != -1 {
                    f_verts.push(vi);
                }
                if ti != 1 {
                    b_verts.push(vi);
                }
                if (ti == 1 && tj == -1) || (ti == -1 && tj == 1) {
                    let denom = n.dot(&(vj - vi));
                    let t = if denom.abs() > 1e-14 {
                        ((d - n.dot(&vi)) / denom).clamp(0.0, 1.0)
                    } else {
                        0.5
                    };
                    let interp = vi + (vj - vi) * t;
                    f_verts.push(interp);
                    b_verts.push(interp);
                }
            }
            if f_verts.len() >= 3 {
                let mut fp = poly.clone();
                fp.verts = dedup_poly_verts(f_verts);
                if fp.verts.len() >= 3 && fp.area() > 1e-10 {
                    front.push(fp);
                }
            }
            if b_verts.len() >= 3 {
                let mut bp = poly.clone();
                bp.verts = dedup_poly_verts(b_verts);
                if bp.verts.len() >= 3 && bp.area() > 1e-10 {
                    back.push(bp);
                }
            }
        }
    }
}

fn dedup_poly_verts(verts: Vec<Vector3<f64>>) -> Vec<Vector3<f64>> {
    let mut out: Vec<Vector3<f64>> = Vec::with_capacity(verts.len());
    for v in verts {
        if let Some(last) = out.last() {
            if (*last - v).norm() < 1e-7 {
                continue;
            }
        }
        out.push(v);
    }
    if out.len() >= 2 && (out[0] - *out.last().unwrap()).norm() < 1e-7 {
        out.pop();
    }
    out
}

impl BspNode {
    fn build(mut polys: Vec<CsgPoly>) -> Option<Box<Self>> {
        if polys.is_empty() {
            return None;
        }
        // Pick a balanced splitter (prefer axis-aligned / large polygon near middle)
        let pivot_idx = polys.len() / 2;
        let pivot = polys.swap_remove(pivot_idx);
        let normal = pivot.normal;
        let d = pivot.plane_d();
        let mut coplanar = vec![pivot];
        let mut front = Vec::new();
        let mut back = Vec::new();

        for p in polys {
            let mut coplanar_opp = Vec::new();
            split_polygon(
                &normal,
                d,
                &p,
                &mut coplanar,
                &mut coplanar_opp,
                &mut front,
                &mut back,
            );
            coplanar.extend(coplanar_opp);
        }

        Some(Box::new(Self {
            normal,
            d,
            _coplanar: coplanar,
            front: Self::build(front),
            back: Self::build(back),
        }))
    }

    /// Standard BSP `clipPolygons` keeping polygons OUTSIDE this BSP (`front` + `coplanar_front`).
    fn clip_outside(&self, polys: &[CsgPoly]) -> Vec<CsgPoly> {
        if polys.is_empty() {
            return Vec::new();
        }
        let mut front = Vec::new();
        let mut back = Vec::new();
        let mut cf = Vec::new();
        let mut cb = Vec::new();

        for p in polys {
            split_polygon(&self.normal, self.d, p, &mut cf, &mut cb, &mut front, &mut back);
        }
        front.extend(cf);
        back.extend(cb);

        let mut f_out = if front.is_empty() {
            Vec::new()
        } else if let Some(ref fn_node) = self.front {
            fn_node.clip_outside(&front)
        } else {
            front
        };

        if !back.is_empty() {
            if let Some(ref bn_node) = self.back {
                f_out.extend(bn_node.clip_outside(&back));
            }
        }

        f_out
    }
}

pub fn solid_to_csg_polys(solid: &BRepSolid) -> Vec<CsgPoly> {
    let mut polys = Vec::new();
    for (idx, face) in solid.faces.iter().enumerate() {
        let gkey = stable_group_key(&face.provenance_feature, &face.surface, idx as u64);
        for tri in &face.triangles {
            let v0 = Vector3::from(solid.vertices[tri[0]]);
            let v1 = Vector3::from(solid.vertices[tri[1]]);
            let v2 = Vector3::from(solid.vertices[tri[2]]);
            let cross = (v1 - v0).cross(&(v2 - v0));
            if cross.norm_squared() < 1e-16 {
                continue;
            }
            polys.push(CsgPoly {
                verts: vec![v0, v1, v2],
                normal: cross.normalize(),
                surface: face.surface.clone(),
                provenance_feature: face.provenance_feature.clone(),
                is_inner_cavity: face.is_inner_cavity,
                group_key: gkey,
            });
        }
    }
    polys
}

pub fn stable_group_key_pub(tag: &str, surf: &AnalyticalSurface, fallback: u64) -> u64 {
    stable_group_key(tag, surf, fallback)
}

fn stable_group_key(tag: &str, surf: &AnalyticalSurface, fallback: u64) -> u64 {
    let mut h: u64 = 14695981039346656037;
    for b in tag.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    let kind_byte = match surf {
        AnalyticalSurface::Plane { normal, origin } => {
            let d = normal[0] * origin[0] + normal[1] * origin[1] + normal[2] * origin[2];
            let qn = [
                (normal[0] * 1000.0).round() as i64,
                (normal[1] * 1000.0).round() as i64,
                (normal[2] * 1000.0).round() as i64,
                (d * 1000.0).round() as i64,
            ];
            for val in qn {
                h ^= val as u64;
                h = h.wrapping_mul(1099511628211);
            }
            1u64
        }
        AnalyticalSurface::Cylinder { radius, .. } => {
            h ^= (radius * 1000.0).round() as u64;
            h = h.wrapping_mul(1099511628211);
            2u64
        }
        _ => {
            h ^= fallback;
            3u64
        }
    };
    h ^ kind_byte
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct QuantizedVertex(i64, i64, i64);

impl QuantizedVertex {
    fn from_vec(v: &Vector3<f64>) -> Self {
        const SCALE: f64 = 100_000_000.0; // 1e-8 mm grid welding (10000x finer than BSP_EPS)
        Self(
            (v.x * SCALE).round() as i64,
            (v.y * SCALE).round() as i64,
            (v.z * SCALE).round() as i64,
        )
    }
}

fn intern_vertex(
    vert_map: &mut HashMap<QuantizedVertex, usize>,
    vertices: &mut Vec<[f64; 3]>,
    v: &Vector3<f64>,
) -> usize {
    let q = QuantizedVertex::from_vec(v);
    if let Some(&idx) = vert_map.get(&q) {
        idx
    } else {
        let idx = vertices.len();
        vertices.push([v.x, v.y, v.z]);
        vert_map.insert(q, idx);
        idx
    }
}

pub fn build_brep_solid_from_polys(name: &str, polys: Vec<CsgPoly>) -> BRepSolid {
    let mut vert_map: HashMap<QuantizedVertex, usize> = HashMap::new();
    let mut vertices: Vec<[f64; 3]> = Vec::new();

    // First pass: intern all polygon vertices so we can split T-junction edges cleanly
    let mut raw_poly_indices: Vec<(CsgPoly, Vec<usize>)> = Vec::with_capacity(polys.len());
    for p in polys {
        if p.verts.len() >= 3 && p.area() > 1e-9 {
            let p_indices: Vec<usize> = p
                .verts
                .iter()
                .map(|v| intern_vertex(&mut vert_map, &mut vertices, v))
                .collect();
            raw_poly_indices.push((p, p_indices));
        }
    }

    // Heal T-junctions using a spatial voxel grid (cell = 5.0 mm) to avoid O(P * V) full scans
    let cell_sz = 5.0_f64;
    let inv_cell = 1.0 / cell_sz;
    let mut v_grid: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::with_capacity(vertices.len());
    for (c, vc) in vertices.iter().enumerate() {
        let key = (
            (vc[0] * inv_cell).floor() as i64,
            (vc[1] * inv_cell).floor() as i64,
            (vc[2] * inv_cell).floor() as i64,
        );
        v_grid.entry(key).or_default().push(c);
    }

    for (_p, p_idx) in &mut raw_poly_indices {
        let mut healed = Vec::with_capacity(p_idx.len());
        let len = p_idx.len();
        for i in 0..len {
            let a = p_idx[i];
            let b = p_idx[(i + 1) % len];
            healed.push(a);
            if a == b {
                continue;
            }
            let pa = Vector3::from(vertices[a]);
            let pb = Vector3::from(vertices[b]);
            let ab = pb - pa;
            let len_sq = ab.norm_squared();
            if len_sq < 1e-12 {
                continue;
            }
            let min_x = pa.x.min(pb.x) - 1e-4;
            let max_x = pa.x.max(pb.x) + 1e-4;
            let min_y = pa.y.min(pb.y) - 1e-4;
            let max_y = pa.y.max(pb.y) + 1e-4;
            let min_z = pa.z.min(pb.z) - 1e-4;
            let max_z = pa.z.max(pb.z) + 1e-4;

            let cx0 = (min_x * inv_cell).floor() as i64;
            let cx1 = (max_x * inv_cell).floor() as i64;
            let cy0 = (min_y * inv_cell).floor() as i64;
            let cy1 = (max_y * inv_cell).floor() as i64;
            let cz0 = (min_z * inv_cell).floor() as i64;
            let cz1 = (max_z * inv_cell).floor() as i64;

            let n_cells = ((cx1 - cx0 + 1) * (cy1 - cy0 + 1) * (cz1 - cz0 + 1)) as usize;
            let mut mid_pts: Vec<(f64, usize)> = Vec::new();
            let mut check_cand = |c: usize| {
                if c == a || c == b {
                    return;
                }
                let vc = vertices[c];
                if vc[0] < min_x
                    || vc[0] > max_x
                    || vc[1] < min_y
                    || vc[1] > max_y
                    || vc[2] < min_z
                    || vc[2] > max_z
                {
                    return;
                }
                let pc = Vector3::from(vc);
                let ac = pc - pa;
                let t = ac.dot(&ab) / len_sq;
                if t > 1e-5 && t < 1.0 - 1e-5 {
                    let proj = pa + ab * t;
                    if (pc - proj).norm() < 1e-4 {
                        mid_pts.push((t, c));
                    }
                }
            };

            if n_cells <= 256 {
                for cx in cx0..=cx1 {
                    for cy in cy0..=cy1 {
                        for cz in cz0..=cz1 {
                            if let Some(bucket) = v_grid.get(&(cx, cy, cz)) {
                                for &c in bucket {
                                    check_cand(c);
                                }
                            }
                        }
                    }
                }
            } else {
                for c in 0..vertices.len() {
                    check_cand(c);
                }
            }

            mid_pts.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
            for (_, c) in mid_pts {
                if healed.last().copied() != Some(c) {
                    healed.push(c);
                }
            }
        }
        *p_idx = healed;
    }

    // Group polygons by group_key so coplanar/co-cylindrical facets become logical BRepFaces
    let mut groups: BTreeMap<u64, Vec<(CsgPoly, Vec<usize>)>> = BTreeMap::new();
    for (p, p_idx) in raw_poly_indices {
        groups.entry(p.group_key).or_default().push((p, p_idx));
    }

    let mut faces = Vec::new();
    let mut edge_adj: HashMap<(usize, usize), Vec<(u32, Vector3<f64>, usize, usize)>> =
        HashMap::new();
    let mut seen_tris: std::collections::HashSet<[usize; 3]> =
        std::collections::HashSet::with_capacity(vertices.len() * 2);

    for (idx, (_gk, g_polys)) in groups.into_iter().enumerate() {
        let face_id = (idx + 1) as u32;
        let first = &g_polys[0].0;
        let mut tris = Vec::new();
        let mut area_sum = 0.0;
        let mut centroid_acc = Vector3::zeros();
        let mut normal_acc = Vector3::zeros();
        let mut f_min = [f64::INFINITY; 3];
        let mut f_max = [f64::NEG_INFINITY; 3];

        for (p, p_indices) in &g_polys {
            if p_indices.len() < 3 {
                continue;
            }
            let plen_f = p_indices.len();
            // Deduplicate consecutive identical indices from healing
            let mut clean_idx = Vec::with_capacity(plen_f);
            for &vi in p_indices {
                if clean_idx.last().copied() != Some(vi) {
                    clean_idx.push(vi);
                }
            }
            if clean_idx.len() > 1 && clean_idx.first() == clean_idx.last() {
                clean_idx.pop();
            }
            if clean_idx.len() < 3 {
                continue;
            }
            // Detect true collinear healed T-junctions matching healing tol (never short curved edges)
            let has_collinear_t_vertex = clean_idx.len() > 3 && (0..clean_idx.len()).any(|i| {
                let va = Vector3::from(vertices[clean_idx[(i + clean_idx.len() - 1) % clean_idx.len()]]);
                let vb = Vector3::from(vertices[clean_idx[i]]);
                let vc = Vector3::from(vertices[clean_idx[(i + 1) % clean_idx.len()]]);
                let e1 = vb - va;
                let e2 = vc - vb;
                match (e1.try_normalize(1e-12), e2.try_normalize(1e-12)) {
                    (Some(u1), Some(u2)) => {
                        if u1.dot(&u2) > 1.0 - 1e-6 {
                            return true;
                        }
                        if u1.dot(&u2) > 0.999 {
                            let ac = vc - va;
                            let ac_sq = ac.norm_squared();
                            if ac_sq > 1e-12 {
                                let t = e1.dot(&ac) / ac_sq;
                                if t > 0.0 && t < 1.0 && (vb - (va + ac * t)).norm() < 2e-4 {
                                    return true;
                                }
                            }
                        }
                        false
                    }
                    _ => true,
                }
            });
            let mut tri_list: Vec<[usize; 3]> = Vec::new();
            let mut used_clean_fan = false;
            if has_collinear_t_vertex {
                // First try rotating fan anchor to an existing corner that keeps every triangle non-degenerate
                for cand in 0..clean_idx.len() {
                    let i0 = clean_idx[cand];
                    let v0 = Vector3::from(vertices[i0]);
                    let mut all_ok = true;
                    for step in 1..(clean_idx.len() - 1) {
                        let i1 = clean_idx[(cand + step) % clean_idx.len()];
                        let i2 = clean_idx[(cand + step + 1) % clean_idx.len()];
                        let v1 = Vector3::from(vertices[i1]);
                        let v2 = Vector3::from(vertices[i2]);
                        if (v1 - v0).cross(&(v2 - v0)).norm_squared() < 1e-14 {
                            all_ok = false;
                            break;
                        }
                    }
                    if all_ok {
                        for step in 1..(clean_idx.len() - 1) {
                            tri_list.push([
                                i0,
                                clean_idx[(cand + step) % clean_idx.len()],
                                clean_idx[(cand + step + 1) % clean_idx.len()],
                            ]);
                        }
                        used_clean_fan = true;
                        break;
                    }
                }
            }
            if has_collinear_t_vertex && !used_clean_fan {
                // Multi-side T-junction polygon: centroid fan preserves every boundary edge without growth
                let mut c_acc = Vector3::zeros();
                for &vi in &clean_idx {
                    c_acc += Vector3::from(vertices[vi]);
                }
                let c_pt = c_acc / (clean_idx.len() as f64);
                let c_idx = intern_vertex(&mut vert_map, &mut vertices, &c_pt);
                for k in 0..clean_idx.len() {
                    let i1 = clean_idx[k];
                    let i2 = clean_idx[(k + 1) % clean_idx.len()];
                    if c_idx != i1 && i1 != i2 && i2 != c_idx {
                        tri_list.push([c_idx, i1, i2]);
                    }
                }
            } else if !used_clean_fan {
                for k in 1..(clean_idx.len() - 1) {
                    let i0 = clean_idx[0];
                    let i1 = clean_idx[k];
                    let i2 = clean_idx[k + 1];
                    if i0 != i1 && i1 != i2 && i2 != i0 {
                        tri_list.push([i0, i1, i2]);
                    }
                }
            }

            let is_centroid_fan = has_collinear_t_vertex && !used_clean_fan;

            let mut emitted_any = false;
            for [i0, i1, i2] in tri_list {
                let v0 = Vector3::from(vertices[i0]);
                let v1 = Vector3::from(vertices[i1]);
                let v2 = Vector3::from(vertices[i2]);
                let cross = (v1 - v0).cross(&(v2 - v0));
                let tri_area = 0.5 * cross.norm();
                if (!is_centroid_fan && tri_area < 1e-10) || cross.norm_squared() < 1e-24 {
                    continue;
                }
                let mut key = [i0, i1, i2];
                key.sort_unstable();
                if !seen_tris.insert(key) {
                    continue;
                }
                tris.push([i0, i1, i2]);
                emitted_any = true;
                area_sum += tri_area;
                centroid_acc += ((v0 + v1 + v2) / 3.0) * tri_area;
                normal_acc += cross;
            }
            if !emitted_any {
                continue;
            }
            for &vi in p_indices {
                let pt = vertices[vi];
                for ax in 0..3 {
                    f_min[ax] = f_min[ax].min(pt[ax]);
                    f_max[ax] = f_max[ax].max(pt[ax]);
                }
            }

            // Register polygon boundary edges for topological edge extraction
            let plen = p_indices.len();
            for k in 0..plen {
                let a = p_indices[k];
                let b = p_indices[(k + 1) % plen];
                if a == b {
                    continue;
                }
                let key = if a < b { (a, b) } else { (b, a) };
                edge_adj
                    .entry(key)
                    .or_default()
                    .push((face_id, p.normal, a, b));
            }
        }

        if tris.is_empty() || area_sum < 1e-9 {
            continue;
        }
        let centroid = centroid_acc / area_sum;
        let normal = if normal_acc.norm_squared() > 1e-16 {
            normal_acc.normalize()
        } else {
            first.normal
        };
        let cyl_r = match first.surface {
            AnalyticalSurface::Cylinder { radius, .. } => Some(radius),
            _ => None,
        };

        faces.push(BRepFace {
            face_id,
            surface: first.surface.clone(),
            triangles: tris,
            normal: [normal.x, normal.y, normal.z],
            centroid: [centroid.x, centroid.y, centroid.z],
            area_mm2: area_sum,
            bbox_min: f_min,
            bbox_max: f_max,
            provenance_feature: first.provenance_feature.clone(),
            is_inner_cavity: first.is_inner_cavity,
            cylinder_radius_mm: cyl_r,
        });
    }

    // Build BRepEdges between distinct faces + compute dihedral angles
    let mut edges = Vec::new();
    let mut boundary_edge_count = 0usize;
    let mut non_manifold_edge_count = 0usize;
    let mut edge_id_counter = 1u32;

    // Group edges shared between the same pair of faces
    let mut sorted_keys: Vec<(usize, usize)> = edge_adj.keys().copied().collect();
    sorted_keys.sort();

    for key in sorted_keys {
        let adj = &edge_adj[&key];
        // Collect distinct faces touching this edge
        let mut distinct_faces: Vec<(u32, Vector3<f64>, usize, usize)> = Vec::new();
        for item in adj {
            if !distinct_faces.iter().any(|x| x.0 == item.0) {
                distinct_faces.push(*item);
            }
        }
        if adj.len() == 1 {
            boundary_edge_count += 1;
        } else if adj.len() > 2 {
            non_manifold_edge_count += 1;
        }
        if distinct_faces.len() < 2 {
            // Internal tessellation edge inside same logical face (skip unless boundary)
            if adj.len() == 1 {
                let (fid, _n, a, b) = adj[0];
                let pa = Vector3::from(vertices[a]);
                let pb = Vector3::from(vertices[b]);
                let diff = pb - pa;
                let len = diff.norm();
                if len > 1e-7 {
                    edges.push(BRepEdge {
                        edge_id: edge_id_counter,
                        start: vertices[a],
                        end: vertices[b],
                        midpoint: [(pa.x + pb.x) * 0.5, (pa.y + pb.y) * 0.5, (pa.z + pb.z) * 0.5],
                        tangent: [diff.x / len, diff.y / len, diff.z / len],
                        length_mm: len,
                        dihedral_angle_deg: 180.0,
                        convexity: EdgeConvexityTag::SmoothTangent,
                        adjacent_face_ids: vec![fid],
                    });
                    edge_id_counter += 1;
                }
            }
            continue;
        }

        let (f1, n1, a1, b1) = distinct_faces[0];
        let (f2, n2, _, _) = distinct_faces[1];
        let pa = Vector3::from(vertices[a1]);
        let pb = Vector3::from(vertices[b1]);
        let diff = pb - pa;
        let len = diff.norm();
        if len < 1e-7 {
            continue;
        }
        let t = diff / len;
        // In-plane inward direction of f1 from edge (a1 -> b1)
        let b1_inward = n1.cross(&t);
        let dot_n = n1.dot(&n2).clamp(-1.0, 1.0);
        let bend = dot_n.acos().to_degrees();
        // Exterior dihedral angle: >180 is Convex, <180 is Concave
        let dihedral_deg = if n2.dot(&b1_inward) < 0.0 {
            180.0 + bend
        } else {
            180.0 - bend
        };
        let convexity = if dihedral_deg > 180.5 {
            EdgeConvexityTag::Convex
        } else if dihedral_deg < 179.5 {
            EdgeConvexityTag::Concave
        } else {
            EdgeConvexityTag::SmoothTangent
        };

        edges.push(BRepEdge {
            edge_id: edge_id_counter,
            start: vertices[a1],
            end: vertices[b1],
            midpoint: [(pa.x + pb.x) * 0.5, (pa.y + pb.y) * 0.5, (pa.z + pb.z) * 0.5],
            tangent: [t.x, t.y, t.z],
            length_mm: len,
            dihedral_angle_deg: dihedral_deg,
            convexity,
            adjacent_face_ids: vec![f1, f2],
        });
        edge_id_counter += 1;
    }

    let (vol, area, com, bmin, bmax) = compute_mass_properties(&vertices, &faces);
    let (tri_boundary, tri_non_manifold, tri_misoriented) =
        validate_triangle_mesh_manifold(&faces);
    if tri_boundary > 0 || tri_non_manifold > 0 || tri_misoriented > 0 || vol <= 0.0 {
        eprintln!(
            "Watertight warning on '{}': tri_boundary={}, tri_non_manifold={}, tri_misoriented={}, poly_boundary={}, poly_non_manifold={}, signed_vol={:.2}, {} faces, {} verts",
            name,
            tri_boundary,
            tri_non_manifold,
            tri_misoriented,
            boundary_edge_count,
            non_manifold_edge_count,
            vol,
            faces.len(),
            vertices.len()
        );
    }
    let is_watertight = tri_boundary == 0
        && tri_non_manifold == 0
        && tri_misoriented == 0
        && !faces.is_empty()
        && vol > 0.0;

    BRepSolid {
        name: name.to_string(),
        vertices,
        faces,
        edges,
        exact_brep: None,
        volume_mm3: vol,
        surface_area_mm2: area,
        center_of_mass: com,
        bbox_min: bmin,
        bbox_max: bmax,
        is_watertight,
    }
}

/// Validate closed oriented 2-manifold invariants directly on emitted triangle faces:
/// every undirected triangle edge must appear exactly twice with opposite half-edge directions.
pub fn validate_triangle_mesh_manifold(faces: &[BRepFace]) -> (usize, usize, usize) {
    let mut tri_edges: HashMap<(usize, usize), Vec<(usize, usize)>> = HashMap::new();
    for face in faces {
        for tri in &face.triangles {
            for k in 0..3 {
                let a = tri[k];
                let b = tri[(k + 1) % 3];
                if a == b {
                    continue;
                }
                let key = if a < b { (a, b) } else { (b, a) };
                tri_edges.entry(key).or_default().push((a, b));
            }
        }
    }
    let mut boundary = 0usize;
    let mut non_manifold = 0usize;
    let mut misoriented = 0usize;
    for adj in tri_edges.values() {
        if adj.len() == 1 {
            boundary += 1;
        } else if adj.len() > 2 {
            non_manifold += 1;
        } else if adj[0].0 != adj[1].1 || adj[0].1 != adj[1].0 {
            misoriented += 1;
        }
    }
    (boundary, non_manifold, misoriented)
}

/// Divergence Theorem mass properties over closed triangle surface mesh.
pub fn compute_mass_properties(
    vertices: &[[f64; 3]],
    faces: &[BRepFace],
) -> (f64, f64, [f64; 3], [f64; 3], [f64; 3]) {
    let mut vol6 = 0.0;
    let mut area_sum = 0.0;
    let mut weighted_com = Vector3::zeros();
    let mut bmin = [f64::INFINITY; 3];
    let mut bmax = [f64::NEG_INFINITY; 3];

    for v in vertices {
        for ax in 0..3 {
            bmin[ax] = bmin[ax].min(v[ax]);
            bmax[ax] = bmax[ax].max(v[ax]);
        }
    }
    if vertices.is_empty() {
        bmin = [0.0; 3];
        bmax = [0.0; 3];
    }

    for face in faces {
        for tri in &face.triangles {
            let v0 = Vector3::from(vertices[tri[0]]);
            let v1 = Vector3::from(vertices[tri[1]]);
            let v2 = Vector3::from(vertices[tri[2]]);
            let signed_vol6 = v0.dot(&v1.cross(&v2));
            vol6 += signed_vol6;
            weighted_com += (v0 + v1 + v2) * (signed_vol6 / 4.0);
            area_sum += 0.5 * (v1 - v0).cross(&(v2 - v0)).norm();
        }
    }

    let vol = vol6 / 6.0;
    let com = if vol6.abs() > 1e-12 {
        let c = weighted_com / vol6;
        [c.x, c.y, c.z]
    } else {
        [0.0, 0.0, 0.0]
    };

    (vol, area_sum, com, bmin, bmax)
}

pub fn make_box_brep(dx: f64, dy: f64, dz: f64, feature_tag: &str) -> BRepSolid {
    let exact = ExactManifoldSolidBRep::make_exact_box(dx, dy, dz, feature_tag, feature_tag);
    let pts = [
        Vector3::new(0.0, 0.0, 0.0),
        Vector3::new(dx, 0.0, 0.0),
        Vector3::new(dx, dy, 0.0),
        Vector3::new(0.0, dy, 0.0),
        Vector3::new(0.0, 0.0, dz),
        Vector3::new(dx, 0.0, dz),
        Vector3::new(dx, dy, dz),
        Vector3::new(0.0, dy, dz),
    ];
    let quads: [([usize; 4], [f64; 3]); 6] = [
        ([0, 3, 2, 1], [0.0, 0.0, -1.0]),
        ([4, 5, 6, 7], [0.0, 0.0, 1.0]),
        ([0, 1, 5, 4], [0.0, -1.0, 0.0]),
        ([1, 2, 6, 5], [1.0, 0.0, 0.0]),
        ([2, 3, 7, 6], [0.0, 1.0, 0.0]),
        ([3, 0, 4, 7], [-1.0, 0.0, 0.0]),
    ];
    let mut polys = Vec::new();
    for (idx, (q, n)) in quads.iter().enumerate() {
        let surf = AnalyticalSurface::Plane {
            origin: [pts[q[0]].x, pts[q[0]].y, pts[q[0]].z],
            normal: *n,
        };
        polys.push(CsgPoly {
            verts: q.iter().map(|&i| pts[i]).collect(),
            normal: Vector3::from(*n),
            surface: surf.clone(),
            provenance_feature: feature_tag.to_string(),
            is_inner_cavity: false,
            group_key: stable_group_key(feature_tag, &surf, idx as u64),
        });
    }
    let mut solid = build_brep_solid_from_polys(feature_tag, polys);
    solid.exact_brep = Some(exact);
    solid
}

pub fn make_cylinder_brep(
    radius: f64,
    height: f64,
    center: [f64; 3],
    axis: [f64; 3],
    feature_tag: &str,
) -> BRepSolid {
    let ax_raw = Vector3::from(axis);
    let z = if ax_raw.norm_squared() > 1e-16 {
        ax_raw.normalize()
    } else {
        Vector3::z()
    };
    let hint = if z.x.abs() < 0.9 {
        Vector3::x()
    } else {
        Vector3::y()
    };
    let x = (hint - z * hint.dot(&z)).normalize();
    let y = z.cross(&x).normalize();
    let base = Vector3::from(center);

    let placement = crate::exact_brep::Axis2Placement3D::new(Point3::from(base), z, x);
    let exact = ExactManifoldSolidBRep::make_exact_cylinder(
        radius,
        height,
        placement,
        feature_tag,
        feature_tag,
    );

    let segs = 40usize;
    let mut bot_ring = Vec::with_capacity(segs);
    let mut top_ring = Vec::with_capacity(segs);
    for i in 0..segs {
        let theta = std::f64::consts::TAU * (i as f64) / (segs as f64);
        let radial = (x * theta.cos() + y * theta.sin()) * radius;
        bot_ring.push(base + radial);
        top_ring.push(base + radial + z * height);
    }

    let mut polys = Vec::new();
    let cyl_surf = AnalyticalSurface::Cylinder {
        origin: center,
        axis: [z.x, z.y, z.z],
        radius,
    };
    let cyl_gk = stable_group_key(feature_tag, &cyl_surf, 1);

    for i in 0..segs {
        let j = (i + 1) % segs;
        let v0 = bot_ring[i];
        let v1 = bot_ring[j];
        let v2 = top_ring[j];
        let v3 = top_ring[i];
        let n = (v1 - v0).cross(&(v2 - v0)).normalize();
        polys.push(CsgPoly {
            verts: vec![v0, v1, v2, v3],
            normal: n,
            surface: cyl_surf.clone(),
            provenance_feature: feature_tag.to_string(),
            is_inner_cavity: false,
            group_key: cyl_gk,
        });
    }

    // Bottom cap (reversed winding -> normal -z)
    let bot_surf = AnalyticalSurface::Plane {
        origin: center,
        normal: [-z.x, -z.y, -z.z],
    };
    let mut bot_verts = bot_ring;
    bot_verts.reverse();
    polys.push(CsgPoly {
        verts: bot_verts,
        normal: -z,
        surface: bot_surf.clone(),
        provenance_feature: feature_tag.to_string(),
        is_inner_cavity: false,
        group_key: stable_group_key(feature_tag, &bot_surf, 2),
    });

    // Top cap (CCW -> normal +z)
    let top_c = base + z * height;
    let top_surf = AnalyticalSurface::Plane {
        origin: [top_c.x, top_c.y, top_c.z],
        normal: [z.x, z.y, z.z],
    };
    polys.push(CsgPoly {
        verts: top_ring,
        normal: z,
        surface: top_surf.clone(),
        provenance_feature: feature_tag.to_string(),
        is_inner_cavity: false,
        group_key: stable_group_key(feature_tag, &top_surf, 3),
    });

    let mut solid = build_brep_solid_from_polys(feature_tag, polys);
    solid.exact_brep = Some(exact);
    solid
}

/// Extrude a 2D polygon along `plane_normal` using the same right-handed local frame
/// `(x, y = z × x, z = normalize(plane_normal))` as `extrude_polygon_exact`.
pub fn extrude_polygon_brep(
    pts_2d: &[[f64; 2]],
    plane_origin: [f64; 3],
    plane_normal: [f64; 3],
    distance: f64,
    draft_deg: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if pts_2d.len() < 3 {
        return Err("Extrude polygon requires at least 3 points".into());
    }
    let z = Vector3::from(plane_normal).normalize();
    let hint = if z.x.abs() < 0.9 {
        Vector3::x()
    } else {
        Vector3::y()
    };
    let x = (hint - z * hint.dot(&z)).normalize();
    let y = z.cross(&x).normalize();
    let orig = Vector3::from(plane_origin);

    // Ensure CCW order in 2D
    let mut signed_area = 0.0;
    for i in 0..pts_2d.len() {
        let j = (i + 1) % pts_2d.len();
        signed_area += pts_2d[i][0] * pts_2d[j][1] - pts_2d[j][0] * pts_2d[i][1];
    }
    let mut ordered = pts_2d.to_vec();
    if signed_area < 0.0 {
        ordered.reverse();
    }

    let draft_offset = distance * draft_deg.to_radians().tan();
    let n_pts = ordered.len();
    let mut bot_3d = Vec::with_capacity(n_pts);
    let mut top_3d = Vec::with_capacity(n_pts);

    for i in 0..n_pts {
        let p = ordered[i];
        let p_prev = ordered[(i + n_pts - 1) % n_pts];
        let p_next = ordered[(i + 1) % n_pts];
        let e1 = nalgebra::Vector2::new(p[0] - p_prev[0], p[1] - p_prev[1]);
        let e2 = nalgebra::Vector2::new(p_next[0] - p[0], p_next[1] - p[1]);
        let out1 = nalgebra::Vector2::new(e1.y, -e1.x);
        let out2 = nalgebra::Vector2::new(e2.y, -e2.x);
        let bis = (out1.try_normalize(1e-12).unwrap_or_default()
            + out2.try_normalize(1e-12).unwrap_or_default())
        .try_normalize(1e-12)
        .unwrap_or_default();

        let b = orig + x * p[0] + y * p[1];
        let t = orig
            + x * (p[0] - bis.x * draft_offset)
            + y * (p[1] - bis.y * draft_offset)
            + z * distance;
        bot_3d.push(b);
        top_3d.push(t);
    }

    let mut polys = Vec::new();
    let bot_surf = AnalyticalSurface::Plane {
        origin: plane_origin,
        normal: [-z.x, -z.y, -z.z],
    };
    let mut bot_rev = bot_3d.clone();
    bot_rev.reverse();
    polys.push(CsgPoly {
        verts: bot_rev,
        normal: -z,
        surface: bot_surf.clone(),
        provenance_feature: feature_tag.to_string(),
        is_inner_cavity: false,
        group_key: stable_group_key(feature_tag, &bot_surf, 1),
    });

    let top_o = orig + z * distance;
    let top_surf = AnalyticalSurface::Plane {
        origin: [top_o.x, top_o.y, top_o.z],
        normal: [z.x, z.y, z.z],
    };
    polys.push(CsgPoly {
        verts: top_3d.clone(),
        normal: z,
        surface: top_surf.clone(),
        provenance_feature: feature_tag.to_string(),
        is_inner_cavity: false,
        group_key: stable_group_key(feature_tag, &top_surf, 2),
    });

    for i in 0..n_pts {
        let j = (i + 1) % n_pts;
        let v0 = bot_3d[i];
        let v1 = bot_3d[j];
        let v2 = top_3d[j];
        let v3 = top_3d[i];
        let n = (v1 - v0).cross(&(v2 - v0)).normalize();
        let surf = AnalyticalSurface::Plane {
            origin: [v0.x, v0.y, v0.z],
            normal: [n.x, n.y, n.z],
        };
        polys.push(CsgPoly {
            verts: vec![v0, v1, v2, v3],
            normal: n,
            surface: surf.clone(),
            provenance_feature: feature_tag.to_string(),
            is_inner_cavity: false,
            group_key: stable_group_key(feature_tag, &surf, 10 + i as u64),
        });
    }

    Ok(build_brep_solid_from_polys(feature_tag, polys))
}

fn invert_polys(polys: &[CsgPoly]) -> Vec<CsgPoly> {
    polys.iter().map(|p| p.flipped()).collect()
}

fn csg_union_polys(a_polys: &[CsgPoly], b_polys: &[CsgPoly]) -> Option<Vec<CsgPoly>> {
    let bsp_a = BspNode::build(a_polys.to_vec())?;
    let bsp_b = BspNode::build(b_polys.to_vec())?;
    let a_out = bsp_b.clip_outside(a_polys);
    let b1 = bsp_a.clip_outside(b_polys);
    let b2 = invert_polys(&bsp_a.clip_outside(&invert_polys(&b1)));
    let mut all = a_out;
    all.extend(b2);
    Some(all)
}

fn poly_overlaps_aabb(poly: &CsgPoly, bmin: [f64; 3], bmax: [f64; 3], pad: f64) -> bool {
    let mut pmin = [f64::INFINITY; 3];
    let mut pmax = [f64::NEG_INFINITY; 3];
    for v in &poly.verts {
        for ax in 0..3 {
            pmin[ax] = pmin[ax].min(v[ax]);
            pmax[ax] = pmax[ax].max(v[ax]);
        }
    }
    pmax[0] >= bmin[0] - pad
        && pmin[0] <= bmax[0] + pad
        && pmax[1] >= bmin[1] - pad
        && pmin[1] <= bmax[1] + pad
        && pmax[2] >= bmin[2] - pad
        && pmin[2] <= bmax[2] + pad
}

/// Perform exact BSP CSG Boolean operation and return `(result_solid, optional_ghost_solid)`.
pub fn boolean_brep(
    base: &BRepSolid,
    tool: &BRepSolid,
    op: ConstructiveOpKind,
    feature_tag: &str,
) -> Result<(BRepSolid, Option<BRepSolid>), String> {
    boolean_brep_fast(base, tool, op, feature_tag, true)
}

/// Fast CSG Boolean variant preserving `ExactManifoldSolidBRep` when exact B-Rep rules apply,
/// allowing internal callers (fillet/chamfer/shell) to skip computing the visualization ghost solid.
pub fn boolean_brep_fast(
    base: &BRepSolid,
    tool: &BRepSolid,
    op: ConstructiveOpKind,
    feature_tag: &str,
    with_ghost: bool,
) -> Result<(BRepSolid, Option<BRepSolid>), String> {
    let (mut res_solid, ghost) = boolean_brep_bsp(base, tool, op, feature_tag, with_ghost)?;
    if let (Some(ea), Some(eb)) = (&base.exact_brep, &tool.exact_brep) {
        if crate::exact_boolean::is_pure_planar_exact_brep(ea)
            && crate::exact_boolean::is_pure_planar_exact_brep(eb)
        {
            res_solid.exact_brep =
                crate::exact_boolean::coalesce_solid_to_exact_brep(&res_solid, feature_tag);
        } else if let Ok((exact_res, _)) =
            crate::exact_boolean::boolean_exact_brep(ea, eb, op, feature_tag)
        {
            if !exact_res.faces.is_empty() {
                res_solid.exact_brep = Some(exact_res);
            }
        }
    }
    Ok((res_solid, ghost))
}

/// Pure BSP CSG Boolean engine (never recurses into `exact_boolean`).
pub(crate) fn boolean_brep_bsp(
    base: &BRepSolid,
    tool: &BRepSolid,
    op: ConstructiveOpKind,
    feature_tag: &str,
    with_ghost: bool,
) -> Result<(BRepSolid, Option<BRepSolid>), String> {
    let a_polys = solid_to_csg_polys(base);
    let mut b_polys = solid_to_csg_polys(tool);
    for p in &mut b_polys {
        p.provenance_feature = feature_tag.to_string();
        p.group_key = stable_group_key(feature_tag, &p.surface, p.group_key);
    }

    match op {
        ConstructiveOpKind::BooleanSubtract => {
            // Preserve polygons of base strictly disjoint from tool's AABB untouched so localized
            // cutters (drills, fillets, chamfers) do not fragment unrelated curved surfaces.
            let mut a_near = Vec::with_capacity(a_polys.len());
            let mut a_far = Vec::new();
            for p in &a_polys {
                if poly_overlaps_aabb(p, tool.bbox_min, tool.bbox_max, 1e-2) {
                    a_near.push(p.clone());
                } else {
                    a_far.push(p.clone());
                }
            }
            let a_near_inv = invert_polys(&a_near);
            // Build bsp_a_inv from the full closed base solid so tool clipping never encounters an
            // unclosed surface patch (which could leave outside fragments unclipped), while keeping
            // a_far polygons untouched to avoid fragmenting unrelated curved surfaces.
            let a_inv = invert_polys(&a_polys);
            let bsp_a_inv = BspNode::build(a_inv).ok_or("Base solid empty")?;
            let bsp_b = BspNode::build(b_polys.clone()).ok_or("Tool solid empty")?;

            let a_near_inv_out = bsp_b.clip_outside(&a_near_inv);
            let b1 = bsp_a_inv.clip_outside(&b_polys);
            let b2 = invert_polys(&bsp_a_inv.clip_outside(&invert_polys(&b1)));

            let mut res_polys = a_far;
            res_polys.extend(invert_polys(&a_near_inv_out));
            for p in &b2 {
                let mut fp = p.flipped();
                fp.is_inner_cavity = true;
                fp.provenance_feature = feature_tag.to_string();
                res_polys.push(fp);
            }

            let ghost_solid = if with_ghost {
                let a_inv = invert_polys(&a_polys);
                let b_inv = invert_polys(&b_polys);
                let ghost_polys = csg_union_polys(&a_inv, &b_inv)
                    .map(|u| invert_polys(&u))
                    .unwrap_or_default();
                if !ghost_polys.is_empty() {
                    let gs =
                        build_brep_solid_from_polys(&format!("{}_ghost", feature_tag), ghost_polys);
                    if gs.volume_mm3 > 1e-6 {
                        Some(gs)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };

            let res_solid = build_brep_solid_from_polys(feature_tag, res_polys);
            Ok((res_solid, ghost_solid))
        }
        ConstructiveOpKind::BooleanUnion => {
            let mut a_near = Vec::with_capacity(a_polys.len());
            let mut a_far = Vec::new();
            for p in &a_polys {
                if poly_overlaps_aabb(p, tool.bbox_min, tool.bbox_max, 2.0) {
                    a_near.push(p.clone());
                } else {
                    a_far.push(p.clone());
                }
            }
            if a_near.is_empty() {
                let mut res_polys = a_far;
                res_polys.extend(b_polys.clone());
                let res_solid = build_brep_solid_from_polys(feature_tag, res_polys);
                let ghost =
                    build_brep_solid_from_polys(&format!("{}_ghost", feature_tag), b_polys);
                return Ok((res_solid, Some(ghost)));
            }
            let bsp_a_full = BspNode::build(a_polys.clone()).ok_or("Base solid empty")?;
            let bsp_b = BspNode::build(b_polys.clone()).ok_or("Tool solid empty")?;
            let a_near_out = bsp_b.clip_outside(&a_near);
            let b1 = bsp_a_full.clip_outside(&b_polys);
            let b2 = invert_polys(&bsp_a_full.clip_outside(&invert_polys(&b1)));
            let mut res_polys = a_far;
            res_polys.extend(a_near_out);
            res_polys.extend(b2);
            let res_solid = build_brep_solid_from_polys(feature_tag, res_polys);
            let ghost = build_brep_solid_from_polys(&format!("{}_ghost", feature_tag), b_polys);
            Ok((res_solid, Some(ghost)))
        }
        ConstructiveOpKind::BooleanIntersect => {
            let a_inv = invert_polys(&a_polys);
            let b_inv = invert_polys(&b_polys);
            let res_polys = csg_union_polys(&a_inv, &b_inv)
                .map(|u| invert_polys(&u))
                .ok_or("Intersection empty")?;
            let res_solid = build_brep_solid_from_polys(feature_tag, res_polys);
            Ok((res_solid, None))
        }
        _ => Err(format!("Unsupported boolean op: {:?}", op)),
    }
}

pub fn to_face_metadata(faces: &[BRepFace]) -> Vec<FaceMetadataContract> {
    faces
        .iter()
        .map(|f| FaceMetadataContract {
            face_id: f.face_id,
            surface_kind: f.surface.kind_tag(),
            area_mm2: f.area_mm2,
            centroid_mm: f.centroid,
            normal: f.normal,
            bbox_min_mm: f.bbox_min,
            bbox_max_mm: f.bbox_max,
            provenance_feature: f.provenance_feature.clone(),
            is_inner_cavity: f.is_inner_cavity,
            cylinder_radius_mm: f.cylinder_radius_mm,
        })
        .collect()
}

pub fn to_edge_metadata(edges: &[BRepEdge]) -> Vec<EdgeMetadataContract> {
    edges
        .iter()
        .map(|e| EdgeMetadataContract {
            edge_id: e.edge_id,
            length_mm: e.length_mm,
            midpoint_mm: e.midpoint,
            tangent: e.tangent,
            dihedral_angle_deg: e.dihedral_angle_deg,
            convexity: e.convexity,
            adjacent_face_ids: e.adjacent_face_ids.clone(),
        })
        .collect()
}

pub fn tessellate_brep_solid(solid: &BRepSolid) -> TessellatedSolidContract {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let mut triangle_face_ids = Vec::new();

    // Collect intersection edge points (edges whose adjacent faces have different provenance_feature)
    let mut feature_map = HashMap::new();
    for f in &solid.faces {
        feature_map.insert(f.face_id, f.provenance_feature.as_str());
    }
    let mut intersection_pts: Vec<Vector3<f64>> = Vec::new();
    for e in &solid.edges {
        if e.adjacent_face_ids.len() >= 2 {
            let p0 = feature_map.get(&e.adjacent_face_ids[0]).copied();
            let p1 = feature_map.get(&e.adjacent_face_ids[1]).copied();
            if p0 != p1 {
                intersection_pts.push(Vector3::from(e.start));
                intersection_pts.push(Vector3::from(e.midpoint));
                intersection_pts.push(Vector3::from(e.end));
            }
        }
    }

    let mut dist_to_intersection = Vec::new();
    for face in &solid.faces {
        for tri in &face.triangles {
            let v0 = Vector3::from(solid.vertices[tri[0]]);
            let v1 = Vector3::from(solid.vertices[tri[1]]);
            let v2 = Vector3::from(solid.vertices[tri[2]]);
            let fn_vec = (v1 - v0)
                .cross(&(v2 - v0))
                .try_normalize(1e-12)
                .unwrap_or_else(|| Vector3::from(face.normal));

            let base_v = (positions.len() / 3) as u32;
            for v in [v0, v1, v2] {
                positions.push(v.x as f32);
                positions.push(v.y as f32);
                positions.push(v.z as f32);
                normals.push(fn_vec.x as f32);
                normals.push(fn_vec.y as f32);
                normals.push(fn_vec.z as f32);
                let d = if intersection_pts.is_empty() {
                    999.0f32
                } else {
                    intersection_pts
                        .iter()
                        .map(|ip| (v - *ip).norm())
                        .fold(f64::INFINITY, f64::min) as f32
                };
                dist_to_intersection.push(d);
            }
            indices.push(base_v);
            indices.push(base_v + 1);
            indices.push(base_v + 2);
            triangle_face_ids.push(face.face_id);
        }
    }

    let mut edge_polylines = Vec::with_capacity(solid.edges.len() * 7);
    for e in &solid.edges {
        edge_polylines.push(e.start[0] as f32);
        edge_polylines.push(e.start[1] as f32);
        edge_polylines.push(e.start[2] as f32);
        edge_polylines.push(e.end[0] as f32);
        edge_polylines.push(e.end[1] as f32);
        edge_polylines.push(e.end[2] as f32);
        edge_polylines.push(e.edge_id as f32);
    }

    TessellatedSolidContract {
        positions,
        normals,
        dist_to_intersection,
        indices,
        triangle_face_ids,
        edge_polylines,
    }
}
