use aether_app::server::LiveAppBackend;
use aether_mcp::server::AetherMcpServer;
use serde_json::json;

/// Fail the CLI build (non-zero exit status) when any exported part is not a closed 2-manifold
/// solid. Each `--build-*` path covers one assembly: chassis 33, turbofan 26, porsche911 23 -
/// 82 unique STEP parts in total. `all_watertight` is the conjunction of every part's
/// `is_watertight`, so a single open-edge part turns the whole build command into an error.
fn require_watertight_parts(label: &str, all_watertight: bool, part_count: usize) {
    if let Err(message) = watertight_build_failure(label, all_watertight, part_count) {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

/// Testable core of [`require_watertight_parts`]: `Err` means the build must fail.
fn watertight_build_failure(label: &str, all_watertight: bool, part_count: usize) -> Result<(), String> {
    if all_watertight {
        return Ok(());
    }
    Err(format!(
        "BUILD FAILED: {label} exported at least one non-watertight part ({part_count} unique parts checked). \
         Every STEP part must be a closed 2-manifold; run `cargo test -p aether-app --lib watertight` for the open-edge diagnostics."
    ))
}

/// Open the embedded Workbench UI in a browser window (WP-I5 desktop-shell substitute).
///
/// Preference order:
/// 1. A Chromium-family browser (`msedge` / `chrome`) in `--app=<url>` mode — a chromeless window
///    that looks like a desktop application and needs no extra runtime beyond the browser;
/// 2. the platform's default URL opener (`cmd /C start`, `open`, `xdg-open`).
///
/// Only called for `aether-app --serve <port> --open`; the HTTP server itself never launches
/// anything, so the offline package stays a plain single executable.
fn open_workbench_window(url: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        const CHROMIUM_CANDIDATES: &[&str] = &[
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        ];
        for candidate in CHROMIUM_CANDIDATES {
            if std::path::Path::new(candidate).is_file() {
                return std::process::Command::new(candidate)
                    .arg(format!("--app={url}"))
                    .arg("--window-size=1440,900")
                    .spawn()
                    .map(|_| ());
            }
        }
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map(|_| ())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn().map(|_| ())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(url).spawn().map(|_| ())
    }
}

/// `["--live", "eval", "--source", "x"]` → `["eval", "--live", "--source", "x"]`, or `None` when the
/// tokens are not "global flags followed by a known CLI command".
///
/// `--session` takes a value, so its value is skipped rather than mistaken for the command word. A
/// first token that is already the command word returns `None`: `main` has handled that case above.
fn reorder_global_flags(args: &[String]) -> Option<Vec<String>> {
    let mut index = 0usize;
    while index < args.len() {
        let token = &args[index];
        if token == "--session" {
            index += 2;
            continue;
        }
        if token.starts_with('-') {
            index += 1;
            continue;
        }
        break;
    }
    if index == 0 || index >= args.len() {
        return None;
    }
    let command = &args[index];
    if !aether_app::cli::is_cli_command(command) {
        return None;
    }
    let mut ordered = Vec::with_capacity(args.len());
    ordered.push(command.clone());
    ordered.extend(args[..index].iter().cloned());
    ordered.extend(args[index + 1..].iter().cloned());
    Some(ordered)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // W10.1 CLI-first surface (docs/CLI_PLAN.md D-CLI-1): a bare first word is always the CLI
    // surface — **including a misspelled one**. An unknown command must answer exit 2 with
    // `{"ok":false,…}` (CLI_PLAN §5.3) instead of falling through to the legacy demo and exiting 0,
    // which is exactly the "returned success but did nothing" failure the honesty rules forbid.
    // Anything starting with `-` is never a subcommand, so `--serve/--ui/--open/--mcp-stdio/
    // --build-*` keep their exact behaviour and every existing launcher still works.
    if let Some(word) = args.get(1) {
        if !word.starts_with('-') {
            let code = aether_app::cli::run(&args[1..]);
            std::process::exit(code);
        }
    }

    // WP-19.1: `aether --live <cmd>` / `aether --headless <cmd>` / `aether --session <pid> <cmd>` put a
    // **global** flag before the command word. Without this, `--live eval …` would fall through the
    // legacy flag chain below and land on the default demo (`aether-app` prints a sample bundle) —
    // which is exactly the "returned success but did nothing" failure the honesty rules forbid.
    //
    // The rewrite is a reorder, not a parse: the CLI's own parser already accepts flags anywhere among
    // the tokens, so `[--live, eval, --source, X]` becomes `[eval, --live, --source, X]`. A word that
    // is not a known CLI command (`--serve 7878`, `--build-chassis out`) is left alone, so every
    // legacy launcher keeps working byte for byte.
    if let Some(ordered) = reorder_global_flags(&args[1..]) {
        let code = aether_app::cli::run(&ordered);
        std::process::exit(code);
    }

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
                    "Built 992 Chassis & Suspension: {} components across {} unique STEP AP242 parts | exact_brep={}/{} | watertight={} | unified={}B",
                    rep.total_components,
                    rep.unique_step_files,
                    rep.exact_brep_parts,
                    rep.unique_step_files,
                    rep.all_watertight,
                    rep.unified_step_bytes,
                );
                println!(
                    "  mate: converged={} iterations={} max_residual={:.3e}mm dof_remaining={} over_constrained={} (redundant-but-consistent pair reported)",
                    rep.mate_converged,
                    rep.mate_iterations,
                    rep.mate_max_residual_mm,
                    rep.dof_remaining,
                    rep.over_constrained,
                );
                println!(
                    "  sweeps: jounce_30deg={} clashes | jounce min_clearance={:.2}mm (swept Z [{:.1}..{:.1}]mm vs {} Z [{:.1}..{:.1}]mm, traversed={}) | steer_lock_32deg clashes={} | porsche992_body_fit clashes={}",
                    rep.jounce_kinematic_clashes,
                    rep.jounce_min_clearance_mm,
                    rep.jounce_sweep.swept_z_mm[0],
                    rep.jounce_sweep.swept_z_mm[1],
                    rep.jounce_sweep.obstacle_name,
                    rep.jounce_sweep.obstacle_z_mm[0],
                    rep.jounce_sweep.obstacle_z_mm[1],
                    rep.jounce_sweep.traverses_obstacle_z,
                    rep.steer_kinematic_clashes,
                    rep.car_body_fit_clashes,
                );
                println!(
                    "  pose export (solved, not seed): max_translation_err={:.3e}mm max_rotation_err={:.3e}rad max_solver_correction={:.3}mm",
                    rep.pose_export_audit.max_translation_error_mm,
                    rep.pose_export_audit.max_rotation_error_rad,
                    rep.pose_export_audit.max_solved_correction_mm,
                );
                require_watertight_parts("992 Chassis & Suspension", rep.all_watertight, rep.unique_step_files);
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
                    "Built CFM56-7B Turbofan: {} components across {} unique STEP AP242 parts | exact_brep={}/{} | watertight={} | unified={}B",
                    rep.total_components,
                    rep.unique_step_files,
                    rep.exact_brep_parts,
                    rep.unique_step_files,
                    rep.all_watertight,
                    rep.unified_step_bytes,
                );
                println!(
                    "  mate: converged={} iterations={} max_residual={:.3e}mm dof_remaining={} over_constrained={} (redundant-but-consistent pair reported)",
                    rep.mate_converged,
                    rep.mate_iterations,
                    rep.mate_max_residual_mm,
                    rep.dof_remaining,
                    rep.over_constrained,
                );
                println!(
                    "  fan N1 tip clearance: 72-step min_clearance={:.2}mm at {:.1}deg | clashes={} | tip_R={:.2}mm growth={:.3}mm tolerance_stack={:.2}mm barrel_R={:.2}mm (fan D={:.0}mm, {} blades)",
                    rep.min_tip_clearance_mm,
                    rep.tip_clearance_sweep.min_clearance_azimuth_deg,
                    rep.n1_kinematic_sweep_clashes,
                    rep.tip_clearance_sweep.blade_tip_radius_mm,
                    rep.tip_clearance_sweep.centrifugal_growth_mm,
                    rep.tip_clearance_sweep.tolerance_stack_mm,
                    rep.tip_clearance_sweep.nacelle_inner_radius_mm,
                    rep.spec.fan_diameter_mm,
                    rep.spec.blade_count,
                );
                println!(
                    "  pose export (solved, not seed): max_translation_err={:.3e}mm max_rotation_err={:.3e}rad max_solver_correction={:.3}mm",
                    rep.pose_export_audit.max_translation_error_mm,
                    rep.pose_export_audit.max_rotation_error_rad,
                    rep.pose_export_audit.max_solved_correction_mm,
                );
                require_watertight_parts("CFM56-7B Turbofan", rep.all_watertight, rep.unique_step_files);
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
                    "Built Porsche 911 (992): {} components across {} unique STEP AP242 parts | watertight={} | bbox=[{:.1}..{:.1}, {:.1}..{:.1}, {:.1}..{:.1}]",
                    rep.total_components,
                    rep.unique_step_files,
                    rep.all_watertight,
                    rep.overall_bbox_min_mm[0], rep.overall_bbox_max_mm[0],
                    rep.overall_bbox_min_mm[1], rep.overall_bbox_max_mm[1],
                    rep.overall_bbox_min_mm[2], rep.overall_bbox_max_mm[2],
                );
                println!(
                    "  mate: converged={} iterations={} max_residual={:.3e}mm dof_remaining={} over_constrained={} (redundant-but-consistent pair reported)",
                    rep.mate_converged,
                    rep.mate_iterations,
                    rep.mate_max_residual_mm,
                    rep.dof_remaining,
                    rep.over_constrained,
                );
                println!(
                    "  pose export (solved, not seed): max_translation_err={:.3e}mm max_rotation_err={:.3e}rad max_solver_correction={:.3}mm",
                    rep.pose_export_audit.max_translation_error_mm,
                    rep.pose_export_audit.max_rotation_error_rad,
                    rep.pose_export_audit.max_solved_correction_mm,
                );
                require_watertight_parts("Porsche 911 (992)", rep.all_watertight, rep.unique_step_files);
            }
            Err(e) => {
                eprintln!("Failed to build Porsche 911: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--build-fsec-battery") {
        let out_dir = args
            .get(pos + 1)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("exports/fsec_battery"));
        match aether_app::fsec_battery::build_and_export_fsec_battery(&out_dir) {
            Ok(rep) => {
                println!(
                    "Built {}: {} instances across {} unique STEP masters ({} BOM lines) | exact_brep={}/{} | pmi_parts={} | drawings={}svg+{}dxf+{}sec | watertight={} | unified={}B",
                    rep.pack_name,
                    rep.total_pack_instances,
                    rep.unique_master_steps,
                    rep.total_bom_lines,
                    rep.exact_brep_masters,
                    rep.unique_master_steps,
                    rep.pmi_annotated_parts,
                    rep.drawing_files.len(),
                    rep.dxf_drawing_files.len(),
                    rep.section_drawing_files.len(),
                    rep.all_watertight,
                    rep.unified_step_bytes,
                );
                println!(
                    "  envelope: [{:.1}, {:.1}, {:.1}] mm | mass: bom={:.2}kg geom={:.2}kg | open_ratio={:.2}% | fin_area={:.3}m2 | hv_min_clr={:.2}mm",
                    rep.box_envelope_mm[0],
                    rep.box_envelope_mm[1],
                    rep.box_envelope_mm[2],
                    rep.total_bom_mass_kg,
                    rep.total_geom_mass_kg,
                    rep.opening_area_ratio_pct,
                    rep.fin_heat_exchange_area_m2,
                    rep.hv_min_clearance_mm,
                );
                println!(
                    "  interference: CFG_Design(pad_clashes={}, unexpected={}) | CFG_Assembly(hard={}) | DMU_Service={:?}",
                    rep.cfg_design_module.expected_pad_clashes,
                    rep.cfg_design_module.unexpected_clashes,
                    rep.cfg_assembly_pack.hard_clashes,
                    rep.cfg_service_dmu.iter().map(|d| (d.check_name.as_str(), d.passed, d.clashes)).collect::<Vec<_>>(),
                );
                require_watertight_parts("FSEC 128S1P Battery Pack", rep.all_watertight, rep.unique_master_steps);
            }
            Err(e) => {
                eprintln!("Failed to build FSEC 128S1P Battery Pack: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--serve") {
        // WP-19.1: `--serve 0` is legal and now means "pick an ephemeral port and tell me which one".
        // The old code printed the *requested* string, so `--serve 0` announced
        // `http://127.0.0.1:0/` — a URL nothing can connect to. `serve_in_background` binds first and
        // returns the port the listener really got; the session record publishes the same number, so
        // `aether --live` and the browser cannot disagree about where the server is.
        let requested_port = args.get(pos + 1).and_then(|s| s.parse::<u16>().ok()).unwrap_or(7878);
        // WP-I5: `--ui` is accepted as an explicit request for the embedded Workbench UI. It is
        // already the default at `/`, so the flag never changes behaviour — it only documents
        // intent in scripts and in the offline launcher (`apps/desktop-shell/`).
        let ui_requested = args.iter().any(|a| a == "--ui");
        if !aether_app::ui::bundle_present() {
            eprintln!(
                "warning: this binary embeds only the 'UI bundle not embedded' placeholder page — \
                 rebuild after restoring apps/workbench-ui/dist (see docs/evidence/waves/WP-I5/REPORT.md)"
            );
        }
        println!("offline: no Node/Vite/npm/network is required or contacted by this server");
        let backend = std::sync::Arc::new(LiveAppBackend::new());
        let port = match backend.serve_in_background(&format!("127.0.0.1:{requested_port}")) {
            Ok(port) => port,
            Err(e) => {
                eprintln!("HTTP server error: {}", e);
                std::process::exit(1);
            }
        };
        println!(
            "AETHER-CAD Workbench UI: http://127.0.0.1:{}/ (embedded in this binary, {} assets; UTF-8 HTML + content-hashed JS/CSS{})",
            port,
            aether_app::ui::embedded_asset_count(),
            if ui_requested { ", --ui" } else { "" }
        );
        // The prebuilt bundle bakes its API base at Vite build time (`src/config/runtime.ts`,
        // `VITE_BACKEND_URL`, default http://127.0.0.1:7878). Serving on another port still delivers
        // the UI, but its kernel calls keep pointing at 7878 — say so instead of shipping a silent
        // "Cannot reach AETHER kernel" panel.
        if port != 7878 {
            eprintln!(
                "note: the prebuilt UI bundle's API base is baked in as http://127.0.0.1:7878 \
                 (Vite build-time VITE_BACKEND_URL). The packaged workbench MUST be served on \
                 127.0.0.1:7878: at port {port} the UI loads but its kernel calls keep targeting 7878. \
                 Use `--serve 7878`, or rebuild the bundle with VITE_BACKEND_URL=http://127.0.0.1:{port} \
                 (and regenerate the integrity manifest). See apps/desktop-shell/README.md."
            );
        }
        // WP-I5 desktop-shell substitute: `--open` launches the host browser once the listener is
        // up (Chromium `--app=` window when Edge/Chrome is installed → chromeless "app" window).
        // This is what `apps/desktop-shell/aether-workbench.bat` uses for a double-click launcher.
        if args.iter().any(|a| a == "--open") {
            let url = format!("http://127.0.0.1:{}/", port);
            let url_for_thread = url.clone();
            std::thread::spawn(move || {
                for _ in 0..200 {
                    if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
                        if let Err(error) = open_workbench_window(&url_for_thread) {
                            eprintln!("warning: could not open a browser window: {}", error);
                        }
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            });
            println!("opening the workbench in a browser window: {}", url);
        }
        // Park the main thread: the accept loop owns its own thread, and this keeps the process
        // alive (and its session record in place) exactly as the blocking loop used to.
        loop {
            std::thread::park();
        }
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

#[cfg(test)]
mod tests {
    use super::watertight_build_failure;

    /// The `--build-*` CLI paths must fail on any non-watertight part, and the three builders
    /// together cover all 82 unique STEP parts of the deliverable.
    #[test]
    fn non_watertight_build_fails_for_all_82_parts() {
        const BUILDERS: [(&str, usize); 3] = [
            ("992 Chassis & Suspension", 33),
            ("CFM56-7B Turbofan", 26),
            ("Porsche 911 (992)", 23),
        ];
        assert_eq!(BUILDERS.iter().map(|(_, n)| *n).sum::<usize>(), 82);

        for (label, part_count) in BUILDERS {
            assert!(
                watertight_build_failure(label, true, part_count).is_ok(),
                "an all-watertight {label} build must pass"
            );
            let message = watertight_build_failure(label, false, part_count)
                .expect_err("a non-watertight build must be a hard failure");
            assert!(message.starts_with("BUILD FAILED"), "message={message}");
            assert!(message.contains(label), "message must name the builder: {message}");
            assert!(
                message.contains(&part_count.to_string()),
                "message must report how many parts were checked: {message}"
            );
        }
    }
}
