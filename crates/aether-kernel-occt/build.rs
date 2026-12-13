//! Build script for the `aether-kernel-occt` crate.
//!
//! # What it builds
//!
//! Three translation units that expose a plain C ABI over OpenCASCADE, all compiled against the
//! same OCCT that `cadrum` links:
//!
//! | file | why it exists |
//! |---|---|
//! | `src/nurbs_ffi.cpp` | WP-K8 — build the exact `Geom_BSplineSurface` from a control net |
//! | `src/gear_ffi.cpp` | WP-I8 — involute gear / helical sweep / metric thread bodies |
//! | `src/analysis_ffi.cpp` | **WP-18.1** — section / curvature / distance / validity / B-Rep report |
//!
//! They are archived into one static library (`aether_nurbs_ffi`) and reached through
//! `cargo:rustc-link-lib=static=…`, which Cargo propagates to every downstream test and binary. The
//! OCCT library search paths and the 20 `-l` flags come from `cadrum`'s own build script, so the
//! OCCT symbols our objects reference resolve at final link time — this script deliberately emits
//! **no** OCCT link flags of its own (duplicating them would reorder the static libraries).
//!
//! # Cross-platform toolchain support (WP-18.1)
//!
//! Before WP-18.1 this script shelled out to `cl.exe`/`lib.exe` directly and refused every target
//! that was not `windows` + `msvc` + `x86_64`, which is why
//! `crates/aether-kernel/tests/wp_i8_gear.rs` had to be `#![cfg(… windows)]` and could never run
//! on Linux. It now drives [`cc`] instead, which owns compiler-and-archiver discovery for
//! MSVC, MinGW/GNU and GCC/Clang:
//!
//! * Windows MSVC and Windows GNU (MinGW) are both supported; the C++ runtime flag follows the
//!   target (`/MD` for MSVC, i.e. the same dynamic CRT OCCT's `…_MD` drop was built against);
//! * Linux (and any other ELF target with a working C++ compiler) uses `gcc`/`clang`/`g++`/`clang++`;
//! * `x86_64`, `aarch64` and 32-bit targets are all accepted — the C ABI is architecture-neutral.
//!
//! # Deliberate constraints
//!
//! * **No new OCCT dependency.** Only the 20 static libraries the prebuilt drop actually ships are
//!   reachable (no `TKHLR`, no `TKDEIGES`), so the bridge may only use `TKBRep`, `TKTopAlgo`,
//!   `TKBO`, `TKGeomBase`, `TKMath`, `TKernel`-backed classes. See `docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md` §0.
//! * **The bridge is optional.** If the `occt` feature is off, or no OCCT installation can be
//!   found, or the compiler cannot be driven, this script only warns and does **not** emit
//!   `has_nurbs_ffi` / `has_analysis_ffi`. The Rust side then refuses every bridged call with an
//!   explicit `Err`, never a silent fallback (contract D17 honesty rule).
//! * **A failed compile of an *available* toolchain is still a warning, not a panic**, because
//!   `cargo build --no-default-features` and machines without a C++ compiler must keep working.
//!   The full compiler log is written next to the objects so the reason is never hidden.
//!
//! # Visual Studio discovery without `vswhere` (WP-18.1)
//!
//! In a restricted shell `vswhere.exe` can answer `[]` and the COM setup interface can refuse to
//! initialise, which makes `cc`'s own discovery return "no Visual Studio". This script therefore
//! probes the **standard installation directories** itself and, when it finds a toolset, hands
//! `cc` the absolute `cl.exe` plus the `INCLUDE` / `LIB` / `PATH` it needs. `AETHER_MSVC_TOOLS_DIR`
//! and `AETHER_WINDOWS_SDK_DIR` remain honoured as explicit overrides.

use std::env;
use std::path::{Path, PathBuf};

/// The static library Cargo links; also the name every `extern "C"` block resolves against.
const ARCHIVE: &str = "aether_nurbs_ffi";

/// The translation units shipped by this crate.
const CPP_SOURCES: [&str; 4] = [
    "src/nurbs_ffi.cpp",
    "src/gear_ffi.cpp",
    "src/analysis_ffi.cpp",
    "src/surfacing_ffi.cpp",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    for source in CPP_SOURCES {
        println!("cargo:rerun-if-changed={source}");
    }
    for variable in [
        "OCCT_ROOT",
        "AETHER_OCCT_ROOT",
        "AETHER_MSVC_TOOLS_DIR",
        "AETHER_WINDOWS_SDK_DIR",
        "CXX",
        "CC",
    ] {
        println!("cargo:rerun-if-env-changed={variable}");
    }
    println!("cargo:rustc-check-cfg=cfg(has_nurbs_ffi)");
    println!("cargo:rustc-check-cfg=cfg(has_analysis_ffi)");
    println!("cargo:rustc-check-cfg=cfg(has_surfacing_ffi)");

    // The bridge is only meaningful together with the OCCT backend.
    if env::var_os("CARGO_FEATURE_OCCT").is_none() {
        return;
    }

    let Some(occt) = find_occt() else {
        warn(
            "no OCCT installation was found (looked at OCCT_ROOT, AETHER_OCCT_ROOT and target/occt-*); \
             the native bridges are not built and the NURBS / gear / analysis entry points return an explicit Err",
        );
        return;
    };
    let Some(lib_dir) = occt.lib.clone() else {
        warn(&format!(
            "OCCT at {} has headers but no library directory (looked for lib/, win64/*/lib); the native bridges are not built",
            occt.root.display()
        ));
        return;
    };

    let mut build = cc::Build::new();
    build.cpp(true).std("c++17").warnings(false);
    build.include(&occt.include);
    for source in CPP_SOURCES {
        build.file(source);
    }
    configure_toolchain(&mut build, &occt, &lib_dir);

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("cargo always sets OUT_DIR"));
    match build.try_compile(ARCHIVE) {
        Ok(()) => {
            println!("cargo:rustc-cfg=has_nurbs_ffi");
            println!("cargo:rustc-cfg=has_analysis_ffi");
            println!("cargo:rustc-cfg=has_surfacing_ffi");
            println!(
                "cargo:warning=aether-kernel-occt: native bridges built: OCCT_ROOT={} (headers {}), target {}/{}",
                occt.root.display(),
                occt.include.display(),
                env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_else(|_| "?".into()),
                env::var("CARGO_CFG_TARGET_ENV").unwrap_or_else(|_| "?".into())
            );
        }
        Err(error) => {
            // `cc` prints the failing command; keep the whole story next to the objects too so a
            // one-line `cargo:warning` never hides the actual compiler diagnostics.
            let log = out_dir.join("native_bridge.compile.log");
            let _ = std::fs::write(&log, format!("{error}\n"));
            warn(&format!(
                "the native bridges did not compile ({error}); see {}; the NURBS / gear / analysis entry points \
                 return an explicit Err in this build",
                log.display()
            ));
        }
    }
}

/// Prints a one-line build warning (kept in one helper so every refusal reads the same way).
fn warn(message: &str) {
    println!("cargo:warning=aether-kernel-occt: {message}");
}

/// An OCCT installation: its root, the directory holding `*.hxx`, and its library directory.
struct OcctInstall {
    root: PathBuf,
    include: PathBuf,
    lib: Option<PathBuf>,
}

/// Resolves the OCCT installation.
///
/// Order: `OCCT_ROOT`, `AETHER_OCCT_ROOT`, `$CARGO_TARGET_DIR/occt-*`, then `target/occt-*` under
/// the workspace root and up to two of its ancestors (a `git worktree` lives two levels deep, so
/// the main checkout's `target/occt-prebuilt/occt-*` is still found without an environment
/// variable). The newest lexicographic candidate with a header directory wins.
fn find_occt() -> Option<OcctInstall> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for variable in ["OCCT_ROOT", "AETHER_OCCT_ROOT"] {
        if let Ok(value) = env::var(variable) {
            if !value.trim().is_empty() {
                roots.push(PathBuf::from(value.trim()));
            }
        }
    }
    if let Some(target_dir) = env::var_os("CARGO_TARGET_DIR").filter(|value| !value.is_empty()) {
        roots.extend(occt_dirs_under(&PathBuf::from(target_dir)));
    }
    if let Ok(manifest) = env::var("CARGO_MANIFEST_DIR") {
        let manifest_dir = PathBuf::from(manifest);
        let mut ancestor = manifest_dir.parent().and_then(Path::parent);
        for _ in 0..3 {
            let Some(directory) = ancestor else { break };
            roots.extend(occt_dirs_under(&directory.join("target")));
            ancestor = directory.parent();
        }
    }

    for root in roots {
        if let Some(install) = describe_occt(&root) {
            return Some(install);
        }
    }
    None
}

/// `occt-*` directories under `dir`, plus one nesting level deeper (the prebuilt drop in this
/// repository lives at `target/occt-prebuilt/occt-8_0_1_…`), newest name first.
fn occt_dirs_under(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return found;
    };
    let mut first_level: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_dir()
                && path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("occt"))
        })
        .collect();
    first_level.sort();
    for candidate in &first_level {
        found.push(candidate.clone());
        found.extend(occt_dirs_under(candidate));
    }
    found.reverse();
    found
}

/// Reads one candidate OCCT root into an [`OcctInstall`] (header directory plus library directory).
fn describe_occt(root: &Path) -> Option<OcctInstall> {
    if !root.is_dir() {
        return None;
    }
    let include = [
        root.join("include").join("opencascade"),
        root.join("inc"),
        root.join("include"),
    ]
    .into_iter()
    .find(|candidate| candidate.join("Standard_Failure.hxx").is_file() || is_header_dir(candidate))?;

    let mut lib_candidates = vec![root.join("lib")];
    if let Ok(entries) = std::fs::read_dir(root.join("win64")) {
        let mut toolchains: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        toolchains.sort();
        for toolchain in toolchains {
            lib_candidates.push(toolchain.join("lib"));
        }
    }
    let lib = lib_candidates.into_iter().find(|candidate| candidate.is_dir());
    Some(OcctInstall {
        root: root.to_path_buf(),
        include,
        lib,
    })
}

/// `true` when `dir` looks like an OCCT header directory (any `*.hxx` present).
fn is_header_dir(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries
        .flatten()
        .any(|entry| entry.file_name().to_string_lossy().ends_with(".hxx"))
}

/// Applies the target-specific compiler flags and, on Windows MSVC, an explicit toolset when the
/// standard VS install directories can be found without `vswhere`.
fn configure_toolchain(build: &mut cc::Build, occt: &OcctInstall, occt_lib: &Path) {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "msvc" {
        // Same flags the previous hand-rolled `cl.exe` invocation used, and the ones OCCT's own
        // MSVC drop was built with. `_USE_STD_VECTOR_ALGORITHMS=0` keeps `std::min`/`std::max`
        // off the STL vectorized helpers in `msvcp140`, which impose a toolset floor on consumers.
        build.flag_if_supported("/utf-8");
        build.flag_if_supported("/EHsc");
        build.flag_if_supported("/O2");
        build.define("_USE_MATH_DEFINES", None);
        build.define("NDEBUG", None);
        build.define("_USE_STD_VECTOR_ALGORITHMS", Some("0"));
        build.static_crt(false);
    } else {
        // GCC / Clang / MinGW: keep C++ exceptions (OCCT raises `Standard_Failure`) and do not
        // let a different `_GLIBCXX_USE_CXX11_ABI` silently change the string ABI.
        build.flag_if_supported("-fexceptions");
        build.flag_if_supported("-O2");
        build.define("_USE_MATH_DEFINES", None);
        build.define("NDEBUG", None);
    }

    if target_os != "windows" || env::var_os("CXX").is_some() || env::var_os("CC").is_some() {
        return;
    }
    // Only the MSVC family needs the explicit toolset; MinGW finds gcc/g++ on PATH by itself.
    if target_env != "msvc" {
        return;
    }
    let Some(msvc) = find_msvc_toolset() else { return };
    build.compiler(&msvc.cl);
    if let Some(environment) = msvc.environment(occt, occt_lib) {
        for (key, value) in environment {
            build.env(key, value);
        }
        println!(
            "cargo:warning=aether-kernel-occt: Visual Studio toolset {} taken from the standard install path ({})",
            msvc.version,
            msvc.cl.display()
        );
    }
}

/// A Visual Studio C++ toolset located without `vswhere`.
struct MsvcToolset {
    cl: PathBuf,
    /// The `…/VC/Tools/MSVC/<version>` directory (the one with `include/` and `lib/`).
    tools: PathBuf,
    host_bin: PathBuf,
    version: String,
    sdk_include: Option<PathBuf>,
    sdk_lib: Option<PathBuf>,
}

impl MsvcToolset {
    /// The `INCLUDE` / `LIB` / `PATH` a Developer Command Prompt would have set.
    ///
    /// `cc` only discovers these itself when it drives Visual Studio through COM or `vswhere`; when
    /// this script supplies the compiler path explicitly, the environment has to come with it.
    fn environment(&self, occt: &OcctInstall, occt_lib: &Path) -> Option<Vec<(&'static str, std::ffi::OsString)>> {
        let mut include: Vec<PathBuf> = vec![self.tools.join("include")];
        let mut lib: Vec<PathBuf> = vec![self.tools.join("lib").join("x64")];
        if let (Some(sdk_include), Some(sdk_lib)) = (&self.sdk_include, &self.sdk_lib) {
            include.extend(
                ["ucrt", "um", "shared", "winrt"]
                    .iter()
                    .map(|part| sdk_include.join(part)),
            );
            lib.extend(["ucrt", "um"].iter().map(|part| sdk_lib.join(part).join("x64")));
        }
        include.push(occt.include.clone());
        lib.push(occt_lib.to_path_buf());

        let mut path = vec![self.host_bin.clone()];
        path.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));

        Some(vec![
            ("INCLUDE", env::join_paths(include).ok()?),
            ("LIB", env::join_paths(lib).ok()?),
            ("PATH", env::join_paths(path).ok()?),
        ])
    }
}

/// Finds the newest MSVC toolset under the standard Visual Studio install directories.
///
/// `AETHER_MSVC_TOOLS_DIR` wins when set. Otherwise `%ProgramFiles%` and `%ProgramFiles(x86)%` are
/// probed for `Microsoft Visual Studio/<year>/<edition>/VC/Tools/MSVC/<version>`, newest first.
/// This is the fallback for a restricted shell where `vswhere.exe` answers `[]` and the COM setup
/// interface refuses to initialise — the case recorded in
/// `docs/PHASE18_25_LEAD_HANDOVER.md` §3 boundary 3.
fn find_msvc_toolset() -> Option<MsvcToolset> {
    if let Ok(dir) = env::var("AETHER_MSVC_TOOLS_DIR") {
        if let Some(toolset) = toolset_from_tools_dir(Path::new(dir.trim())) {
            return Some(toolset);
        }
    }

    let mut roots: Vec<PathBuf> = Vec::new();
    for variable in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(base) = env::var(variable) {
            roots.push(PathBuf::from(base).join("Microsoft Visual Studio"));
        }
    }
    let mut products: Vec<PathBuf> = Vec::new();
    for root in &roots {
        let Ok(entries) = std::fs::read_dir(root) else { continue };
        let mut years: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_dir()
                    && path
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().starts_with("20"))
            })
            .collect();
        // Newest Visual Studio first (2026, 2022, 2019, 2017 sort correctly as strings).
        years.sort();
        years.reverse();
        for year in years {
            let Ok(editions) = std::fs::read_dir(&year) else {
                continue;
            };
            let mut editions: Vec<PathBuf> = editions.flatten().map(|entry| entry.path()).collect();
            editions.sort();
            for edition in editions {
                products.push(edition.join("VC").join("Tools").join("MSVC"));
            }
        }
    }

    let mut toolsets: Vec<PathBuf> = Vec::new();
    for product in products {
        let Ok(entries) = std::fs::read_dir(&product) else {
            continue;
        };
        toolsets.extend(entries.flatten().map(|entry| entry.path()).filter(|path| path.is_dir()));
    }
    toolsets.sort();
    toolsets.reverse();
    toolsets.iter().find_map(|tools| toolset_from_tools_dir(tools))
}

/// Builds an [`MsvcToolset`] from a `…/VC/Tools/MSVC/<version>` directory.
fn toolset_from_tools_dir(tools: &Path) -> Option<MsvcToolset> {
    let host_bin = tools.join("bin").join("Hostx64").join("x64");
    let cl = host_bin.join("cl.exe");
    if !cl.is_file() || !tools.join("include").is_dir() {
        return None;
    }
    let version = tools
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (sdk_include, sdk_lib) = find_windows_sdk()
        .map(|(include, lib)| (Some(include), Some(lib)))
        .unwrap_or((None, None));
    Some(MsvcToolset {
        cl,
        tools: tools.to_path_buf(),
        host_bin,
        version,
        sdk_include,
        sdk_lib,
    })
}

/// The Windows 10/11 SDK `Include/<version>` and `Lib/<version>` directories.
///
/// `AETHER_WINDOWS_SDK_DIR` wins; then `WindowsSdkDir`/`WindowsSDKVersion` from a Developer Command
/// Prompt; then the newest version under `%ProgramFiles(x86)%/Windows Kits/10` (and
/// `%ProgramFiles%`, where newer kits also install).
fn find_windows_sdk() -> Option<(PathBuf, PathBuf)> {
    if let Ok(root) = env::var("AETHER_WINDOWS_SDK_DIR") {
        let root = PathBuf::from(root.trim());
        if let Some(version) = newest_dir(&root.join("Include")) {
            return Some((root.join("Include").join(&version), root.join("Lib").join(&version)));
        }
    }
    if let (Ok(root), Ok(version)) = (env::var("WindowsSdkDir"), env::var("WindowsSDKVersion")) {
        let version = version.trim_end_matches('\\').to_string();
        let root = PathBuf::from(root);
        if root.join("Include").join(&version).is_dir() {
            return Some((root.join("Include").join(&version), root.join("Lib").join(&version)));
        }
    }
    let mut kits: Vec<PathBuf> = Vec::new();
    for variable in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(base) = env::var(variable) {
            kits.push(PathBuf::from(base).join("Windows Kits").join("10"));
        }
    }
    for kit in kits {
        if let Some(version) = newest_dir(&kit.join("Include")) {
            return Some((kit.join("Include").join(&version), kit.join("Lib").join(&version)));
        }
    }
    None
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
