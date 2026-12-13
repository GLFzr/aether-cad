use aether_contracts::{ConstructiveStepSnapshot, TessellatedSolidContract};
use nalgebra::{Matrix4, Point3, Vector3};
use rayon::prelude::*;

/// Headless 4-Quadrant VLM Inspection Sheet Renderer using a Pure-Rust Rayon Software Z-Buffer Rasterizer.
pub struct HeadlessVlmSheetRenderer;

#[derive(Clone, Copy)]
enum QuadMode {
    TopGrid,
    Front,
    RightXray,
    IsometricNormalAndGhost,
}

impl HeadlessVlmSheetRenderer {
    /// Render a 4-quadrant PNG (Top, Front, Right X-Ray, Isometric World-Normal + Ghost + Warning Boxes).
    pub fn render_4quad_png(snapshot: &ConstructiveStepSnapshot, width: u32, height: u32) -> Result<Vec<u8>, String> {
        let w = width.max(64) as usize;
        let h = height.max(64) as usize;
        let qw = w / 2;
        let qh = h / 2;

        let bmin = Vector3::new(
            snapshot.bbox_min_mm[0] as f32,
            snapshot.bbox_min_mm[1] as f32,
            snapshot.bbox_min_mm[2] as f32,
        );
        let bmax = Vector3::new(
            snapshot.bbox_max_mm[0] as f32,
            snapshot.bbox_max_mm[1] as f32,
            snapshot.bbox_max_mm[2] as f32,
        );
        let center = (bmin + bmax) * 0.5;
        let diag = (bmax - bmin).norm().max(10.0);

        let quads = [
            (0usize, 0usize, QuadMode::TopGrid),
            (0, qh, QuadMode::Front),
            (qw, qh, QuadMode::RightXray),
            (qw, 0, QuadMode::IsometricNormalAndGhost),
        ];

        // Render each quadrant in parallel
        let rendered_quads: Vec<(usize, usize, Vec<[u8; 4]>)> = quads
            .par_iter()
            .map(|&(ox, oy, mode)| {
                let buf = render_quadrant(snapshot, qw, qh, center, diag, mode);
                (ox, oy, buf)
            })
            .collect();

        let mut img = vec![18u8; w * h * 4];
        for (ox, oy, qbuf) in rendered_quads {
            for y in 0..qh {
                for x in 0..qw {
                    let px = qbuf[y * qw + x];
                    let dst = ((oy + y) * w + (ox + x)) * 4;
                    img[dst] = px[0];
                    img[dst + 1] = px[1];
                    img[dst + 2] = px[2];
                    img[dst + 3] = px[3];
                }
            }
        }

        // Draw crisp quadrant divider crosshairs
        for x in 0..w {
            let idx = (qh * w + x) * 4;
            img[idx..idx + 4].copy_from_slice(&[70, 82, 102, 255]);
        }
        for y in 0..h {
            let idx = (y * w + qw) * 4;
            img[idx..idx + 4].copy_from_slice(&[70, 82, 102, 255]);
        }

        let mut png_bytes = Vec::with_capacity(w * h);
        {
            let mut encoder = png::Encoder::new(&mut png_bytes, w as u32, h as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
            writer.write_image_data(&img).map_err(|e| e.to_string())?;
        }
        Ok(png_bytes)
    }
}

fn render_quadrant(
    snapshot: &ConstructiveStepSnapshot,
    qw: usize,
    qh: usize,
    center: Vector3<f32>,
    diag: f32,
    mode: QuadMode,
) -> Vec<[u8; 4]> {
    let mut color = vec![[15u8, 23, 36, 255]; qw * qh];
    let mut depth = vec![f32::INFINITY; qw * qh];

    // Subtle coordinate grid on Top view
    if matches!(mode, QuadMode::TopGrid) {
        for y in (0..qh).step_by(32) {
            for x in 0..qw {
                color[y * qw + x] = [30, 41, 59, 255];
            }
        }
        for x in (0..qw).step_by(32) {
            for y in 0..qh {
                color[y * qw + x] = [30, 41, 59, 255];
            }
        }
    }

    let (eye, up) = match mode {
        QuadMode::TopGrid => (center + Vector3::new(0.0, 0.0, diag * 1.5), Vector3::y()),
        QuadMode::Front => (center + Vector3::new(0.0, -diag * 1.5, 0.0), Vector3::z()),
        QuadMode::RightXray => (center + Vector3::new(diag * 1.5, 0.0, 0.0), Vector3::z()),
        QuadMode::IsometricNormalAndGhost => (center + Vector3::new(diag * 1.1, -diag * 1.1, diag * 0.9), Vector3::z()),
    };

    let view = Matrix4::look_at_rh(&Point3::from(eye), &Point3::from(center), &up);
    let half_ext = diag * 0.72;
    let proj = Matrix4::new_orthographic(-half_ext, half_ext, -half_ext, half_ext, 0.1, diag * 5.0);
    let vp = proj * view;

    rasterize_mesh(
        &snapshot.main_solid_mesh,
        &vp,
        qw,
        qh,
        &mut color,
        &mut depth,
        mode,
        false,
    );

    if matches!(mode, QuadMode::IsometricNormalAndGhost | QuadMode::RightXray) {
        if let Some(ref ghost) = snapshot.ghost_tool_mesh {
            rasterize_mesh(ghost, &vp, qw, qh, &mut color, &mut depth, mode, true);
        }
    }

    // Draw topological black edge polylines
    let ep = &snapshot.main_solid_mesh.edge_polylines;
    for chunk in ep.as_chunks::<7>().0 {
        let p0 = project_point(&vp, [chunk[0], chunk[1], chunk[2]], qw, qh);
        let p1 = project_point(&vp, [chunk[3], chunk[4], chunk[5]], qw, qh);
        draw_line(&mut color, qw, qh, p0, p1, [8, 12, 18, 255]);
    }

    // Highlight offending edges in bright yellow if self-healing warning present
    if matches!(mode, QuadMode::IsometricNormalAndGhost) {
        if let Some(ref warn) = snapshot.healing_warning {
            for e in &snapshot.edges {
                if warn.offending_edge_ids.contains(&e.edge_id) {
                    let p0 = project_point(
                        &vp,
                        [
                            e.midpoint_mm[0] as f32,
                            e.midpoint_mm[1] as f32,
                            e.midpoint_mm[2] as f32,
                        ],
                        qw,
                        qh,
                    );
                    draw_box(&mut color, qw, qh, p0.0, p0.1, 12, [250, 220, 20, 255]);
                }
            }
        }
    }

    color
}

fn project_point(vp: &Matrix4<f32>, p: [f32; 3], qw: usize, qh: usize) -> (i32, i32, f32) {
    let v = vp * nalgebra::Vector4::new(p[0], p[1], p[2], 1.0);
    let ndc_x = v.x / v.w.max(1e-5);
    let ndc_y = v.y / v.w.max(1e-5);
    let ndc_z = v.z / v.w.max(1e-5);
    let sx = ((ndc_x * 0.5 + 0.5) * (qw as f32)) as i32;
    let sy = ((0.5 - ndc_y * 0.5) * (qh as f32)) as i32;
    (sx, sy, ndc_z)
}

#[allow(clippy::too_many_arguments)]
fn rasterize_mesh(
    mesh: &TessellatedSolidContract,
    vp: &Matrix4<f32>,
    qw: usize,
    qh: usize,
    color: &mut [[u8; 4]],
    depth: &mut [f32],
    mode: QuadMode,
    is_ghost: bool,
) {
    for tri in mesh.indices.as_chunks::<3>().0 {
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        if i2 * 3 + 2 >= mesh.positions.len() {
            continue;
        }
        let p0 = [
            mesh.positions[i0 * 3],
            mesh.positions[i0 * 3 + 1],
            mesh.positions[i0 * 3 + 2],
        ];
        let p1 = [
            mesh.positions[i1 * 3],
            mesh.positions[i1 * 3 + 1],
            mesh.positions[i1 * 3 + 2],
        ];
        let p2 = [
            mesh.positions[i2 * 3],
            mesh.positions[i2 * 3 + 1],
            mesh.positions[i2 * 3 + 2],
        ];
        let n0 = [mesh.normals[i0 * 3], mesh.normals[i0 * 3 + 1], mesh.normals[i0 * 3 + 2]];

        let (x0, y0, z0) = project_point(vp, p0, qw, qh);
        let (x1, y1, z1) = project_point(vp, p1, qw, qh);
        let (x2, y2, z2) = project_point(vp, p2, qw, qh);

        let area = ((x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0)) as f32;
        if area.abs() < 0.5 {
            continue;
        }
        let min_x = x0.min(x1).min(x2).max(0) as usize;
        let max_x = x0.max(x1).max(x2).min(qw as i32 - 1).max(0) as usize;
        let min_y = y0.min(y1).min(y2).max(0) as usize;
        let max_y = y0.max(y1).max(y2).min(qh as i32 - 1).max(0) as usize;

        let shaded: [u8; 4] = if is_ghost {
            [235, 38, 88, 160]
        } else {
            match mode {
                QuadMode::IsometricNormalAndGhost => {
                    let r = ((0.5 * n0[0] + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
                    let g = ((0.5 * n0[1] + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
                    let b = ((0.5 * n0[2] + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
                    [r, g, b, 255]
                }
                QuadMode::RightXray => {
                    let lam = (n0[0].abs() * 0.5 + n0[2].abs() * 0.3 + 0.35).clamp(0.0, 1.0);
                    [(140.0 * lam) as u8, (185.0 * lam) as u8, (220.0 * lam) as u8, 255]
                }
                _ => {
                    let lam = ((n0[0] * 0.4 + n0[1] * 0.5 + n0[2] * 0.7).abs() * 0.65 + 0.35).clamp(0.0, 1.0);
                    [(195.0 * lam) as u8, (205.0 * lam) as u8, (220.0 * lam) as u8, 255]
                }
            }
        };

        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let w0 = ((x1 - px as i32) * (y2 - py as i32) - (y1 - py as i32) * (x2 - px as i32)) as f32 / area;
                let w1 = ((x2 - px as i32) * (y0 - py as i32) - (y2 - py as i32) * (x0 - px as i32)) as f32 / area;
                let w2 = 1.0 - w0 - w1;
                if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                    let z = w0 * z0 + w1 * z1 + w2 * z2;
                    let idx = py * qw + px;
                    if is_ghost {
                        // Alpha-blend crimson ghost volume
                        let bg = color[idx];
                        let a = 0.52_f32;
                        color[idx] = [
                            (shaded[0] as f32 * a + bg[0] as f32 * (1.0 - a)) as u8,
                            (shaded[1] as f32 * a + bg[1] as f32 * (1.0 - a)) as u8,
                            (shaded[2] as f32 * a + bg[2] as f32 * (1.0 - a)) as u8,
                            255,
                        ];
                    } else if z < depth[idx] {
                        depth[idx] = z;
                        color[idx] = shaded;
                    }
                }
            }
        }
    }
}

fn draw_line(color: &mut [[u8; 4]], qw: usize, qh: usize, p0: (i32, i32, f32), p1: (i32, i32, f32), rgba: [u8; 4]) {
    let mut x0 = p0.0;
    let mut y0 = p0.1;
    let x1 = p1.0;
    let y1 = p1.1;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    for _ in 0..4096 {
        if x0 >= 0 && x0 < qw as i32 && y0 >= 0 && y0 < qh as i32 {
            color[y0 as usize * qw + x0 as usize] = rgba;
        }
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

fn draw_box(color: &mut [[u8; 4]], qw: usize, qh: usize, cx: i32, cy: i32, half: i32, rgba: [u8; 4]) {
    let x0 = cx - half;
    let x1 = cx + half;
    let y0 = cy - half;
    let y1 = cy + half;
    draw_line(color, qw, qh, (x0, y0, 0.0), (x1, y0, 0.0), rgba);
    draw_line(color, qw, qh, (x1, y0, 0.0), (x1, y1, 0.0), rgba);
    draw_line(color, qw, qh, (x1, y1, 0.0), (x0, y1, 0.0), rgba);
    draw_line(color, qw, qh, (x0, y1, 0.0), (x0, y0, 0.0), rgba);
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_contracts::{
        ConstructiveOpKind, EdgeConvexityTag, EdgeMetadataContract, SelfHealingWarningContract, SourceSpanContract,
    };
    use std::time::Instant;

    #[test]
    fn test_headless_vlm_4quad_png_generation() {
        // Simple box + ghost cylinder mesh
        let main_mesh = TessellatedSolidContract {
            positions: vec![
                0., 0., 0., 100., 0., 0., 100., 80., 0., 0., 80., 0., 0., 0., 50., 100., 0., 50., 100., 80., 50., 0.,
                80., 50.,
            ],
            normals: vec![
                -0.5, -0.5, -0.5, 0.5, -0.5, -0.5, 0.5, 0.5, -0.5, -0.5, 0.5, -0.5, -0.5, -0.5, 0.5, 0.5, -0.5, 0.5,
                0.5, 0.5, 0.5, -0.5, 0.5, 0.5,
            ],
            dist_to_intersection: vec![1.0; 8],
            indices: vec![
                4, 5, 6, 4, 6, 7, // top
                0, 2, 1, 0, 3, 2, // bottom
                0, 1, 5, 0, 5, 4, // front
                1, 2, 6, 1, 6, 5, // right
                2, 3, 7, 2, 7, 6, // back
                3, 0, 4, 3, 4, 7, // left
            ],
            triangle_face_ids: vec![1; 12],
            edge_polylines: vec![0., 0., 50., 100., 0., 50., 1.],
        };

        let ghost_mesh = TessellatedSolidContract {
            positions: vec![
                40., 30., 0., 60., 30., 0., 60., 50., 0., 40., 50., 0., 40., 30., 55., 60., 30., 55., 60., 50., 55.,
                40., 50., 55.,
            ],
            normals: [0.0f32, 0.0, 1.0].repeat(8),
            dist_to_intersection: vec![0.2; 8],
            indices: vec![4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5],
            triangle_face_ids: vec![2; 6],
            edge_polylines: vec![],
        };

        let snap = ConstructiveStepSnapshot {
            step_index: 1,
            feature_name: "bore".into(),
            op_kind: ConstructiveOpKind::BooleanSubtract,
            source_span: SourceSpanContract::default(),
            volume_before_mm3: 400_000.0,
            volume_after_mm3: 380_000.0,
            volume_delta_mm3: -20_000.0,
            surface_area_mm2: 34_000.0,
            center_of_mass_mm: [50., 40., 25.],
            bbox_min_mm: [0., 0., 0.],
            bbox_max_mm: [100., 80., 50.],
            is_watertight: true,
            execution_time_ms: 2.0,
            main_solid_mesh: main_mesh,
            ghost_tool_mesh: Some(ghost_mesh),
            faces: vec![],
            edges: vec![EdgeMetadataContract {
                edge_id: 1,
                length_mm: 100.0,
                midpoint_mm: [50.0, 0.0, 50.0],
                tangent: [1.0, 0.0, 0.0],
                dihedral_angle_deg: 270.0,
                convexity: EdgeConvexityTag::Convex,
                adjacent_face_ids: vec![1, 2],
                persistent_id: None,
            }],
            healing_warning: Some(SelfHealingWarningContract {
                feature_name: "fillet".into(),
                requested_value_mm: 12.0,
                fallback_value_mm: 5.8,
                reason: "test".into(),
                offending_edge_ids: vec![1],
                suggested_code_patch: "".into(),
            }),
            density_kg_m3: None,
            mass_kg: None,
            inertia_world_origin_kg_m2: None,
            inertia_components_kg_m2: None,
            mass_property_accuracy: None,
            mass_property_note: None,
            density_source: None,
            representation_honesty: None,
            tolerances: None,
        };

        let t0 = Instant::now();
        let png_bytes = HeadlessVlmSheetRenderer::render_4quad_png(&snap, 1024, 1024).unwrap();
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(&png_bytes[0..4], &[0x89, 0x50, 0x4E, 0x47]);
        // A render-time smoke, not a benchmark: the product budget is 250 ms on a developer
        // machine, but a shared CI runner is slower and the number is not reproducible there.
        // `AETHER_RENDER_BUDGET_MS` lets a job declare the budget its hardware can honour instead of
        // deleting the assertion (or re-running until it passes).
        let budget_ms: f64 = std::env::var("AETHER_RENDER_BUDGET_MS")
            .ok()
            .and_then(|raw| raw.trim().parse::<f64>().ok())
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(250.0);
        assert!(
            elapsed_ms < budget_ms,
            "render time {elapsed_ms}ms exceeded the {budget_ms}ms budget (set AETHER_RENDER_BUDGET_MS to declare a budget this host can honour)"
        );
    }
}
