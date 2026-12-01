use aether_app::server::LiveAppBackend;
use aether_mcp::server::AetherMcpServer;
use serde_json::json;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--mcp-stdio") {
        let mut srv = AetherMcpServer::new();
        if let Err(e) = srv.run_stdio_loop() {
            eprintln!("MCP stdio server exited with error: {}", e);
            std::process::exit(1);
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--build-chassis") {
        let out_dir = args
            .get(pos + 1)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("exports/chassis"));
        match aether_app::chassis::build_and_export_chassis(&out_dir) {
            Ok(rep) => {
                println!(
                    "Built 992 Chassis & Suspension: {} components across {} unique STEP AP242 parts | exact_brep={}/{} | watertight={} | mate_conv={} | clashes={} | steer_clashes={} | unified={}B",
                    rep.total_components,
                    rep.unique_step_files,
                    rep.exact_brep_parts,
                    rep.unique_step_files,
                    rep.all_watertight,
                    rep.mate_report.converged,
                    rep.mate_report.clashes.len(),
                    rep.steer_kinematic_clashes,
                    rep.unified_step_bytes,
                );
            }
            Err(e) => {
                eprintln!("Failed to build Chassis & Suspension: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--build-turbofan") {
        let out_dir = args
            .get(pos + 1)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("exports/turbofan"));
        match aether_app::turbofan_engine::build_and_export_turbofan(&out_dir) {
            Ok(rep) => {
                println!(
                    "Built CFM56-7B Turbofan: {} components across {} unique STEP AP242 parts | exact_brep={}/{} | watertight={} | mate_conv={} | clashes={} | unified={}B",
                    rep.total_components,
                    rep.unique_step_files,
                    rep.exact_brep_parts,
                    rep.unique_step_files,
                    rep.all_watertight,
                    rep.mate_report.converged,
                    rep.mate_report.clashes.len(),
                    rep.unified_step_bytes,
                );
            }
            Err(e) => {
                eprintln!("Failed to build CFM56-7B Turbofan: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--build-porsche911") {
        let out_dir = args
            .get(pos + 1)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("exports/porsche911"));
        match aether_app::porsche911::build_and_export_porsche_911(&out_dir) {
            Ok(rep) => {
                println!(
                    "Built Porsche 911 (992): {} components across {} unique STEP AP242 parts | watertight={} | mate_conv={} | bbox=[{:.1}..{:.1}, {:.1}..{:.1}, {:.1}..{:.1}]",
                    rep.total_components,
                    rep.unique_step_files,
                    rep.all_watertight,
                    rep.mate_report.converged,
                    rep.overall_bbox_min_mm[0], rep.overall_bbox_max_mm[0],
                    rep.overall_bbox_min_mm[1], rep.overall_bbox_max_mm[1],
                    rep.overall_bbox_min_mm[2], rep.overall_bbox_max_mm[2],
                );
            }
            Err(e) => {
                eprintln!("Failed to build Porsche 911: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--serve") {
        let port = args
            .get(pos + 1)
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(7878);
        let backend = LiveAppBackend::new();
        if let Err(e) = backend.serve_blocking(&format!("127.0.0.1:{}", port)) {
            eprintln!("HTTP server error: {}", e);
            std::process::exit(1);
        }
        return;
    }

    // Default: run a quick industrial export smoke demonstration
    let mut srv = AetherMcpServer::new();
    let sample_code = r#"
@param(group = "Body", min = 40mm, max = 250mm)
param length = 100.0mm;
@param(group = "Bore", min = 5mm, max = 40mm)
param bore_diam = 24.0mm +-0.02mm;
let valve = box(dx = length, dy = 80.0mm, dz = 50.0mm)
    |> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = bore_diam, depth = 50.0mm);
"#;
    let _ = srv.handle_jsonrpc_request(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": "aether_apply_code_patch", "arguments": { "source_code": sample_code } }
    }));
    let bundle = srv.handle_jsonrpc_request(&json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": { "name": "aether_export_manufacturing_bundle", "arguments": { "part_name": "AerospaceServoValve", "use_ap242": true } }
    }));
    println!(
        "AETHER-CAD Industrial Kernel Ready. Sample bundle status: {}",
        bundle
            .as_ref()
            .and_then(|v| v["result"]["content"][0]["text"].as_str())
            .unwrap_or("ok")
    );
}
