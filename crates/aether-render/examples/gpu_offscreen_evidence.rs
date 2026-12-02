//! Reproducible evidence generator for the T14.1 offscreen `wgpu` render path.
//!
//! ```text
//! cargo run -p aether-render --example gpu_offscreen_evidence -- \
//!     docs/evidence/T14.1_offscreen_512.png
//! ```
//!
//! Renders two `TessellatedSolidContract` meshes on the real GPU (hardware
//! adapter first, explicit software adapter only if no hardware exists), writes
//! the PNGs, and prints the honest provenance block that is copied into
//! `docs/evidence/T14.1.log`. A blank output fails the same delivery gate the
//! unit test enforces.

use std::path::PathBuf;

use aether_contracts::TessellatedSolidContract;
use aether_render::gpu_offscreen::{render_mesh_offscreen_png_typed, RenderError, RenderReport};

/// UV sphere in contract shape: smooth unit normals, one face id per triangle.
fn uv_sphere(radius: f32, segments: u32, rings: u32) -> TessellatedSolidContract {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    for ring in 0..=rings {
        let theta = std::f32::consts::PI * ring as f32 / rings as f32;
        for segment in 0..=segments {
            let phi = std::f32::consts::TAU * segment as f32 / segments as f32;
            let normal = [theta.sin() * phi.cos(), theta.sin() * phi.sin(), theta.cos()];
            positions.extend_from_slice(&[normal[0] * radius, normal[1] * radius, normal[2] * radius]);
            normals.extend_from_slice(&normal);
        }
    }
    let mut indices = Vec::new();
    let mut face_ids = Vec::new();
    let mut face_id = 1u32;
    for ring in 0..rings {
        for segment in 0..segments {
            let top_left = ring * (segments + 1) + segment;
            let bottom_left = top_left + segments + 1;
            indices.extend_from_slice(&[top_left, bottom_left, top_left + 1]);
            face_ids.push(face_id);
            face_id += 1;
            indices.extend_from_slice(&[top_left + 1, bottom_left, bottom_left + 1]);
            face_ids.push(face_id);
            face_id += 1;
        }
    }
    let dist_to_intersection = vec![1.0f32; positions.len() / 3];
    TessellatedSolidContract {
        positions,
        normals,
        dist_to_intersection,
        indices,
        triangle_face_ids: face_ids,
        edge_polylines: Vec::new(),
    }
}

/// Axis-aligned box with correct per-face normals (4 vertices per face), the
/// shape of mesh a CAD kernel emits for a plate/bracket body.
fn box_mesh(dx: f32, dy: f32, dz: f32) -> TessellatedSolidContract {
    let half = [dx * 0.5, dy * 0.5, dz * 0.5];
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        // +X
        (
            [1.0, 0.0, 0.0],
            [
                [half[0], -half[1], -half[2]],
                [half[0], half[1], -half[2]],
                [half[0], half[1], half[2]],
                [half[0], -half[1], half[2]],
            ],
        ),
        // -X
        (
            [-1.0, 0.0, 0.0],
            [
                [-half[0], -half[1], -half[2]],
                [-half[0], -half[1], half[2]],
                [-half[0], half[1], half[2]],
                [-half[0], half[1], -half[2]],
            ],
        ),
        // +Y
        (
            [0.0, 1.0, 0.0],
            [
                [-half[0], half[1], -half[2]],
                [-half[0], half[1], half[2]],
                [half[0], half[1], half[2]],
                [half[0], half[1], -half[2]],
            ],
        ),
        // -Y
        (
            [0.0, -1.0, 0.0],
            [
                [-half[0], -half[1], -half[2]],
                [half[0], -half[1], -half[2]],
                [half[0], -half[1], half[2]],
                [-half[0], -half[1], half[2]],
            ],
        ),
        // +Z
        (
            [0.0, 0.0, 1.0],
            [
                [-half[0], -half[1], half[2]],
                [half[0], -half[1], half[2]],
                [half[0], half[1], half[2]],
                [-half[0], half[1], half[2]],
            ],
        ),
        // -Z
        (
            [0.0, 0.0, -1.0],
            [
                [-half[0], -half[1], -half[2]],
                [-half[0], half[1], -half[2]],
                [half[0], half[1], -half[2]],
                [half[0], -half[1], -half[2]],
            ],
        ),
    ];
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let mut face_ids = Vec::new();
    for (face_index, (normal, corners)) in faces.into_iter().enumerate() {
        let face_id = face_index as u32 + 1;
        let base = positions.len() / 3;
        for corner in corners {
            positions.extend_from_slice(&corner);
            normals.extend_from_slice(&normal);
        }
        for triangle in [[0u32, 1, 2], [0, 2, 3]] {
            indices.extend_from_slice(&[
                base as u32 + triangle[0],
                base as u32 + triangle[1],
                base as u32 + triangle[2],
            ]);
            face_ids.push(face_id);
        }
    }
    let dist_to_intersection = vec![1.0f32; positions.len() / 3];
    TessellatedSolidContract {
        positions,
        normals,
        dist_to_intersection,
        indices,
        triangle_face_ids: face_ids,
        edge_polylines: Vec::new(),
    }
}

fn describe(label: &str, report: &RenderReport) {
    println!("[{label}]");
    println!("  backend          : {}", report.backend);
    println!("  adapter          : {}", report.adapter_name);
    println!("  png              : {}", report.png_path);
    println!("  dimensions       : {} x {}", report.width, report.height);
    println!("  msaa samples     : {}", report.sample_count);
    println!("  triangles drawn  : {}", report.triangles_drawn);
    println!("  distinct colours : {}", report.distinct_colors);
    println!("  non-bg fraction  : {:.4}", report.non_background_pixel_fraction);
    println!("  zebra pass       : {}", report.zebra_pass);
    println!("  render           : {:.1} ms", report.render_ms);
}

fn render_or_report_error(
    out: &PathBuf,
    mesh: &TessellatedSolidContract,
    width: u32,
    height: u32,
    label: &str,
) -> bool {
    match render_mesh_offscreen_png_typed(mesh, width, height, out) {
        Ok(report) => {
            describe(label, &report);
            true
        }
        Err(RenderError::NoAdapter { hardware, fallback }) => {
            eprintln!("[SKIP] {label}: no usable wgpu adapter on this machine.");
            eprintln!("  hardware adapter request error: {hardware}");
            eprintln!("  force_fallback_adapter error  : {fallback}");
            false
        }
        Err(err) => {
            eprintln!("[ERROR] {label}: {err}");
            false
        }
    }
}

fn main() -> std::process::ExitCode {
    let target = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("docs/evidence/T14.1_offscreen_512.png"));
    let square = target;
    let wide = square.with_file_name("T14.1_offscreen_768x432.png");

    // CAD-ish dimensions: 100 mm toy sphere, 120x80x40 mm plate.
    let sphere = uv_sphere(50.0, 48, 24);
    let plate = box_mesh(120.0, 80.0, 40.0);

    let mut all_ok = true;
    all_ok &= render_or_report_error(&square, &sphere, 512, 512, "sphere 512x512");
    all_ok &= render_or_report_error(&wide, &plate, 768, 432, "plate 768x432 (non-square aspect)");

    if all_ok {
        println!("RESULT: PASS - both offscreen GPU renders written and measured.");
        std::process::ExitCode::SUCCESS
    } else {
        println!("RESULT: FAIL - see diagnostics above.");
        std::process::ExitCode::FAILURE
    }
}
