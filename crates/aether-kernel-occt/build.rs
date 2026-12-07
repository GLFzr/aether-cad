//! Build script for the `aether-kernel-occt` crate.
//!
//! # Why this exists (WP-K8, contract v3.6 D19)
//!
//! `cadrum` 0.9.2 has no constructor that accepts a NURBS control net with explicit degrees,
//! knots and weights; its `Solid::bspline` takes sample points and interpolates them, which would
//! build a *different* surface from the one the user asked for. WP-K8 therefore compiles one small
//! translation unit (`src/nurbs_ffi.cpp`) against the same OCCT that `cadrum` links, exposing a
//! plain C ABI that builds the exact `Geom_BSplineSurface` and hands the resulting true B-Rep back
//! as STEP bytes.
//!
//! # Deliberate constraints
//!
//! * No new crate dependency: `cc`/`cxx-build` would change `Cargo.lock`, and this task's write
//!   scope does not include it. The MSVC toolchain is discovered here with `std` only and the
//!   static library is assembled with the toolchain's own `lib.exe`.
//! * The bridge is optional: if the `occt` feature is off, the target is not MSVC, or the
//!   compiler/OCCT headers cannot be found, this script only warns and does **not** emit the
//!   `has_nurbs_ffi` cfg. The Rust side then refuses every NURBS call with an explicit
//!   `Err`, never a silent fallback (contract D17 honesty rule).
//! * `cargo:rustc-link-lib=static=aether_nurbs_ffi` is propagated to every downstream test/binary
//!   by Cargo; the OCCT library search paths and `-l` flags themselves come from `cadrum`'s build
//!   script, so the OCCT symbols referenced by our object resolve at final link time.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Returns the value of the first non-empty environment variable in `names`.
fn env_first(names: &[&str]) -> Option<String> {
    for name in names {
        if let Ok(value) = env::var(name) {
            if !value.trim().is_empty() {
                return Some(value);
            }
        }
    }
    None
}

/// Locates the MSVC toolset directory (the one containing `bin/`, `include/`, `lib/`).
///
/// Tries, in order: `AETHER_MSVC_TOOLS_DIR`, `cl.exe` on `PATH`, then the Visual Studio
/// installation reported by `vswhere.exe`. Returns the newest toolset when several are installed.
fn find_msvc_tools_dir() -> Option<PathBuf> {
    if let Some(dir) = env_first(&["AETHER_MSVC_TOOLS_DIR"]) {
        let path = PathBuf::from(dir);
        if path.join("bin").is_dir() {
            return Some(path);
        }
    }
    if let Some(cl) = find_on_path("cl.exe") {
        // <tools>/bin/Hostx64/x64/cl.exe
        if let Some(tools) = cl
            .parent()
            .and_then(Path::parent)
            .and_then(Path::parent)
            .and_then(Path::parent)
        {
            if tools.join("include").is_dir() {
                return Some(tools.to_path_buf());
            }
        }
    }
    let vswhere = PathBuf::from(env::var("ProgramFiles(x86)").ok()?)
        .join("Microsoft Visual Studio")
        .join("Installer")
        .join("vswhere.exe");
    if !vswhere.is_file() {
        return None;
    }
    let output = Command::new(&vswhere)
        .args([
            "-latest",
            "-products",
            "*",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
            "-property",
            "installationPath",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let install = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if install.is_empty() {
        return None;
    }
    let tools_root = PathBuf::from(install).join("VC").join("Tools").join("MSVC");
    let mut candidates: Vec<PathBuf> = std::fs::read_dir(&tools_root)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("include").is_dir())
        .collect();
    candidates.sort();
    candidates.pop()
}

/// Locates the Windows 10 SDK include/lib roots, preferring `AETHER_WINDOWS_SDK_DIR`, then the
/// `WindowsSdkDir`/`WindowsSDKVersion` environment variables (set by a Developer Command Prompt),
/// then the newest version under `%ProgramFiles(x86)%/Windows Kits/10`.
fn find_windows_sdk() -> Option<(PathBuf, PathBuf, String)> {
    if let Some(root) = env_first(&["AETHER_WINDOWS_SDK_DIR"]) {
        let root = PathBuf::from(root);
        let version = newest_dir(&root.join("Include"))?;
        return Some((
            root.join("Include").join(&version),
            root.join("Lib").join(&version),
            version,
        ));
    }
    if let (Ok(root), Ok(version)) = (env::var("WindowsSdkDir"), env::var("WindowsSDKVersion")) {
        let version = version.trim_end_matches('\\').to_string();
        let root = PathBuf::from(root);
        if root.join("Include").join(&version).is_dir() {
            return Some((
                root.join("Include").join(&version),
                root.join("Lib").join(&version),
                version,
            ));
        }
    }
    let kits = PathBuf::from(env::var("ProgramFiles(x86)").ok()?)
        .join("Windows Kits")
        .join("10");
    let version = newest_dir(&kits.join("Include"))?;
    Some((
        kits.join("Include").join(&version),
        kits.join("Lib").join(&version),
        version,
    ))
}

/// Newest lexicographic entry of `dir` that is a directory (SDK/toolset versions sort that way).
fn newest_dir(dir: &Path) -> Option<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names.pop()
}

/// Resolves a program name against `PATH` (Windows appends `.exe`).
fn find_on_path(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    for dir in env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        let with_exe = dir.join(format!("{name}.exe"));
        if with_exe.is_file() {
            return Some(with_exe);
        }
    }
    None
}

/// OCCT include/lib roots for the build. Mirrors `cadrum`'s own layout: `$OCCT_ROOT/inc` and
/// `$OCCT_ROOT/win64/<vc>/lib` (or `$OCCT_ROOT/lib`).
fn find_occt() -> Option<(PathBuf, PathBuf)> {
    let root = PathBuf::from(env::var("OCCT_ROOT").ok()?);
    let include = root.join("inc");
    if !include.is_dir() {
        return None;
    }
    let mut lib_candidates = vec![root.join("lib")];
    let win64 = root.join("win64");
    if let Ok(entries) = std::fs::read_dir(&win64) {
        for entry in entries.flatten() {
            lib_candidates.push(entry.path().join("lib"));
        }
    }
    let lib = lib_candidates.into_iter().find(|candidate| candidate.is_dir())?;
    Some((include, lib))
}

/// Records a hash of the inputs so that touching the C++ source or changing the toolchain reruns
/// this script (the C++ file is also listed with `rerun-if-changed`, this only covers env inputs).
fn main() {
    println!("cargo:rerun-if-changed=src/nurbs_ffi.cpp");
    println!("cargo:rerun-if-changed=src/gear_ffi.cpp");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=OCCT_ROOT");
    println!("cargo:rerun-if-env-changed=AETHER_MSVC_TOOLS_DIR");
    println!("cargo:rerun-if-env-changed=AETHER_WINDOWS_SDK_DIR");
    println!("cargo:rustc-check-cfg=cfg(has_nurbs_ffi)");

    // The bridge is only meaningful together with the OCCT backend.
    if env::var_os("CARGO_FEATURE_OCCT").is_none() {
        return;
    }
    println!("cargo:rustc-check-cfg=cfg(has_nurbs_ffi)");
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        println!(
            "cargo:warning=aether-kernel-occt: NURBS bridge not built for target OS '{target_os}' (only MSVC/Windows is wired); nurbs_patch/nurbs_surface_solid will return an explicit Err"
        );
        return;
    }
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env != "msvc" {
        println!(
            "cargo:warning=aether-kernel-occt: NURBS bridge not built for target env '{target_env}' (only MSVC is wired); nurbs_patch/nurbs_surface_solid will return an explicit Err"
        );
        return;
    }
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if target_arch != "x86_64" {
        println!(
            "cargo:warning=aether-kernel-occt: NURBS bridge not built for arch '{target_arch}'; nurbs_patch/nurbs_surface_solid will return an explicit Err"
        );
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("cargo always sets OUT_DIR"));
    let Some(tools) = find_msvc_tools_dir() else {
        println!(
            "cargo:warning=aether-kernel-occt: MSVC toolset not found (looked at AETHER_MSVC_TOOLS_DIR, PATH and vswhere); the NURBS bridge is not built and nurbs_patch/nurbs_surface_solid return an explicit Err"
        );
        return;
    };
    let Some((sdk_include, sdk_lib, sdk_version)) = find_windows_sdk() else {
        println!(
            "cargo:warning=aether-kernel-occt: Windows SDK not found; the NURBS bridge is not built and nurbs_patch/nurbs_surface_solid return an explicit Err"
        );
        return;
    };
    let Some((occt_include, occt_lib)) = find_occt() else {
        println!(
            "cargo:warning=aether-kernel-occt: OCCT_ROOT with an 'inc' directory was not found; the NURBS bridge is not built and nurbs_patch/nurbs_surface_solid return an explicit Err"
        );
        return;
    };

    let host_bin = tools.join("bin").join("Hostx64").join("x64");
    let cl = host_bin.join("cl.exe");
    let lib_tool = host_bin.join("lib.exe");
    if !cl.is_file() || !lib_tool.is_file() {
        println!(
            "cargo:warning=aether-kernel-occt: cl.exe/lib.exe missing under {}; the NURBS bridge is not built",
            host_bin.display()
        );
        return;
    }

    let include = [
        tools.join("include"),
        sdk_include.join("ucrt"),
        sdk_include.join("um"),
        sdk_include.join("shared"),
        sdk_include.join("winrt"),
        occt_include.clone(),
    ];
    let include = env::join_paths(include.iter()).expect("no ';' inside the include paths");

    let lib_path = [
        tools.join("lib").join("x64"),
        sdk_lib.join("ucrt").join("x64"),
        sdk_lib.join("um").join("x64"),
        occt_lib,
    ];
    let lib_path_env = env::join_paths(lib_path.iter()).expect("no ';' inside the lib paths");

    let archive = out_dir.join("aether_nurbs_ffi.lib");
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo always sets the manifest dir"));

    // The bridge ships two translation units: the NURBS control-net builder (WP-K8) and the
    // gear/helix/thread builder (WP-I8). They are archived into one static library so both reach
    // the OCCT symbols through cadrum's own link flags.
    let sources = [
        ("nurbs_ffi.cpp", out_dir.join("nurbs_ffi.obj")),
        ("gear_ffi.cpp", out_dir.join("gear_ffi.obj")),
    ];
    let mut objects: Vec<PathBuf> = Vec::with_capacity(sources.len());
    for (name, object) in &sources {
        let source = manifest_dir.join("src").join(name);
        let compile = Command::new(&cl)
            .current_dir(&out_dir)
            .env("INCLUDE", &include)
            .env("LIB", &lib_path_env)
            .args(["-nologo", "-c", "-EHsc", "-MD", "-GR", "-O2", "-std:c++17", "-utf-8"])
            .args(["-D_USE_MATH_DEFINES", "-DNDEBUG", "-D_USE_STD_VECTOR_ALGORITHMS=0"])
            .arg(format!("-Fo{}", object.display()))
            .arg(&source)
            .output();
        match compile {
            Ok(output) if output.status.success() => {}
            Ok(output) => {
                // Keep the full compiler log next to the objects: `cargo:warning` is displayed on
                // one line for this build script, which hides the actual MSVC diagnostics.
                let log = out_dir.join(format!("{name}.compile.log"));
                let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
                text.push_str(&String::from_utf8_lossy(&output.stderr));
                let _ = std::fs::write(&log, &text);
                println!(
                    "cargo:warning=aether-kernel-occt: compiling {name} failed ({}); see {}; the native bridge is not built",
                    output.status,
                    log.display()
                );
                return;
            }
            Err(error) => {
                println!(
                    "cargo:warning=aether-kernel-occt: could not run {} for {name}: {error}",
                    cl.display()
                );
                return;
            }
        }
        objects.push(object.clone());
    }
    let archive_result = {
        let mut command = Command::new(&lib_tool);
        command
            .current_dir(&out_dir)
            .env("LIB", &lib_path_env)
            .arg("-nologo")
            .arg(format!("-OUT:{}", archive.display()));
        for object in &objects {
            command.arg(object);
        }
        command.output()
    };
    match archive_result {
        Ok(output) if output.status.success() => {}
        Ok(output) => {
            println!(
                "cargo:warning=aether-kernel-occt: archiving aether_nurbs_ffi.lib failed ({}); the NURBS bridge is not built:\n{}{}",
                output.status,
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        Err(error) => {
            println!(
                "cargo:warning=aether-kernel-occt: could not run {}: {error}",
                lib_tool.display()
            );
            return;
        }
    }

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=aether_nurbs_ffi");
    println!("cargo:rustc-cfg=has_nurbs_ffi");
    // Toolchain provenance for the logs: OCCT comes from `OCCT_ROOT` (its own version), MSVC and
    // the Windows SDK are separate inputs — do not print the Windows SDK version as "OCCT".
    println!(
        "cargo:warning=aether-kernel-occt: NURBS bridge built: OCCT_ROOT={} (headers {}), MSVC toolset {}, Windows SDK {}",
        env::var("OCCT_ROOT").unwrap_or_else(|_| "<unset>".into()),
        occt_include.display(),
        tools.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
        sdk_version
    );
}
