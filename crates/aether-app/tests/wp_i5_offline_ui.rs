//! WP-I5 — the packaged application must run the Workbench UI **offline**.
//!
//! Product criterion `packaged_app_runs_offline`: start `aether-app --serve <port>` on a machine
//! where Node/Vite/npm are unavailable and no network is reachable, then `GET /` and receive the
//! real Workbench `index.html` (title + React root) and its content-hashed JS/CSS assets.
//!
//! These tests never invoke `node`, `npm`, `pnpm`, `vite` or any package manager, and the spawned
//! server runs with a cleared environment (`PATH` empty) from a temporary working directory that
//! holds no `apps/workbench-ui/dist` — so the UI bytes can only come from the binary itself.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use aether_app::{sha256, ui};

/// Host markers that would make the packaged UI depend on a remote CDN (forbidden by WP-I5).
const FORBIDDEN_CDN_MARKERS: &[&str] = &[
    "cdn.jsdelivr.net",
    "unpkg.com",
    "cdnjs.cloudflare.com",
    "cdn.skypack.dev",
    "esm.sh",
    "fonts.googleapis.com",
    "fonts.gstatic.com",
    "ajax.googleapis.com",
    "code.jquery.com",
    "stackpath.bootstrapcdn.com",
    "use.typekit.net",
    "cdn.tailwindcss.com",
];

struct RawHttpResponse {
    status: u16,
    content_type: String,
    content_length: usize,
    body: Vec<u8>,
}

impl RawHttpResponse {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

fn http_request(method: &str, port: u16, target: &str) -> RawHttpResponse {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .unwrap_or_else(|error| panic!("connect to 127.0.0.1:{port} failed: {error}"));
    stream.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    write!(
        stream,
        "{method} {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .expect("write HTTP request");
    stream.flush().unwrap();

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).expect("read HTTP response");
    let header_end = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap_or_else(|| panic!("no header terminator in response for {method} {target}"));
    let header = String::from_utf8_lossy(&raw[..header_end]).into_owned();
    let body = raw[header_end + 4..].to_vec();

    let mut lines = header.split("\r\n");
    let status_line = lines.next().unwrap_or_default();
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .unwrap_or_else(|| panic!("malformed status line for {target}: {status_line:?}"));
    let mut content_type = String::new();
    let mut content_length = None;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.eq_ignore_ascii_case("content-type") {
            content_type = value.trim().to_string();
        } else if name.eq_ignore_ascii_case("content-length") {
            content_length = value.trim().parse::<usize>().ok();
        }
    }
    RawHttpResponse {
        status,
        content_type,
        content_length: content_length
            .unwrap_or_else(|| panic!("missing/invalid Content-Length for {method} {target}")),
        body,
    }
}

fn http_get(port: u16, target: &str) -> RawHttpResponse {
    http_request("GET", port, target)
}

/// On-disk location of the committed prebuilt UI bundle.
fn dist_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/workbench-ui/dist")
}

/// Read one committed `apps/workbench-ui/dist` file (test-only; the packaged server never does).
fn read_committed_dist_file(asset_path: &str) -> Vec<u8> {
    let path = dist_dir().join(asset_path);
    std::fs::read(&path).unwrap_or_else(|error| panic!("read committed asset {} failed: {error}", path.display()))
}

/// Path of the committed prebuilt-bundle integrity manifest (independent oracle, not regenerated
/// by the build; see `apps/workbench-ui/prebuilt.integrity.sha256`).
fn prebuilt_manifest_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/workbench-ui/prebuilt.integrity.sha256")
}

/// Parse the committed `sha256sum`-style manifest into `(bundle-relative path, sha256)` pairs.
fn read_prebuilt_manifest() -> Vec<(String, String)> {
    let path = prebuilt_manifest_path();
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read committed integrity manifest {} failed: {error}", path.display()));
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(digest), Some(file)) = (parts.next(), parts.next()) else {
            continue;
        };
        let file = file.strip_prefix('*').unwrap_or(file);
        let Some(relative) = file.strip_prefix("dist/") else {
            continue;
        };
        entries.push((relative.to_string(), digest.to_ascii_lowercase()));
    }
    entries
}

/// Every disagreement between the committed manifest and the embedded asset table.
fn manifest_problems(entries: &[(String, String)], assets: &[ui::EmbeddedUiAsset]) -> Vec<String> {
    let mut problems = Vec::new();
    for asset in assets {
        match entries.iter().find(|(path, _)| path == asset.path) {
            None => problems.push(format!("asset '{}' missing from the manifest", asset.path)),
            Some((_, expected)) if expected.as_str() != asset.sha256_hex => problems.push(format!(
                "asset '{}': manifest sha256 {} != embedded sha256 {}",
                asset.path, expected, asset.sha256_hex
            )),
            Some(_) => {}
        }
    }
    for (path, _) in entries {
        if !assets.iter().any(|asset| asset.path == path.as_str()) {
            problems.push(format!("manifest lists '{}' which is not embedded", path));
        }
    }
    problems
}

/// The single definition of "these bytes are exactly the packaged/committed asset", shared by the
/// acceptance test and its negative control (`asset_integrity_check_goes_red_on_a_corrupted_byte`).
///
/// Three independent facts must hold:
/// 1. `served` length == build-time `len` and `served` SHA-256 == build-time `sha256_hex`;
/// 2. `served` bytes == the bytes the compiler embedded (`asset.bytes`);
/// 3. the committed `apps/workbench-ui/dist/<path>` file has the same length, the same SHA-256 and
///    the same bytes — i.e. the binary really carries the committed bundle, not a look-alike.
fn assert_served_asset_is_byte_exact(asset: &ui::EmbeddedUiAsset, served: &[u8]) {
    assert_eq!(
        served.len(),
        asset.len,
        "{}: served length {} != build-time length {}",
        asset.path,
        served.len(),
        asset.len
    );
    assert_eq!(
        sha256::hex(served),
        asset.sha256_hex,
        "{}: served sha256 != build-time sha256",
        asset.path
    );
    assert!(
        served == asset.bytes,
        "{}: served bytes differ from the embedded bytes",
        asset.path
    );

    let committed = read_committed_dist_file(asset.path);
    assert_eq!(
        committed.len(),
        asset.len,
        "{}: committed dist length {} != build-time length {}",
        asset.path,
        committed.len(),
        asset.len
    );
    assert_eq!(
        sha256::hex(&committed),
        asset.sha256_hex,
        "{}: committed dist sha256 != build-time sha256",
        asset.path
    );
    assert!(
        served == committed.as_slice(),
        "{}: HTTP/embedded bytes differ from the committed dist file",
        asset.path
    );
}

/// A free loopback port: bind ephemeral, read the assigned port, release it, hand it to the server.
fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().expect("local_addr").port();
    drop(listener);
    port
}

/// A spawned `aether-app --serve` child that is always killed and reaped when the test ends.
struct OfflineServer {
    child: Child,
    port: u16,
}

impl Drop for OfflineServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl OfflineServer {
    /// Start the real packaged binary with **no Node on `PATH`**, an otherwise cleared environment,
    /// and a working directory that contains no UI bundle.
    fn start() -> Self {
        let exe = env!("CARGO_BIN_EXE_aether-app");
        let port = free_port();
        // A directory that certainly has no `apps/workbench-ui/dist` beneath it: if the server
        // reads the UI from disk instead of from the binary, this test fails.
        let cwd = std::env::temp_dir().join("aether-wp-i5-offline-cwd");
        std::fs::create_dir_all(&cwd).expect("create isolated working directory");

        let mut command = Command::new(exe);
        command
            .arg("--serve")
            .arg(port.to_string())
            .current_dir(&cwd)
            .env_clear()
            // The whole point: no node/npm/pnpm/vite anywhere on PATH.
            .env("PATH", "")
            .env("RUST_BACKTRACE", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if cfg!(windows) {
            // Winsock itself is fine without it, but keep the Windows root for std's OS helpers.
            command.env("SystemRoot", "C:\\Windows");
        }
        let child = command
            .spawn()
            .unwrap_or_else(|error| panic!("spawn {exe} --serve {port} failed: {error}"));

        let server = Self { child, port };
        server.wait_until_listening();
        server
    }

    fn wait_until_listening(&self) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            if TcpStream::connect(("127.0.0.1", self.port)).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!(
            "aether-app --serve {} never started listening (offline spawn, PATH empty)",
            self.port
        );
    }
}

/// `packaged_app_runs_offline` — the WP-I5 acceptance test.
///
/// Spawns the packaged binary with an empty `PATH` (no Node/Vite/npm) and a bundle-free working
/// directory, then fetches the UI over a real TCP socket exactly like a browser would.
#[test]
fn packaged_app_runs_offline() {
    assert!(
        ui::bundle_present(),
        "the binary was built without apps/workbench-ui/dist — the real Workbench UI is not embedded"
    );

    let server = OfflineServer::start();
    let index = http_get(server.port, "/");
    assert_eq!(index.status, 200, "GET / must return 200");
    assert!(
        index.content_type.starts_with("text/html"),
        "GET / must be served as HTML, got {:?}",
        index.content_type
    );
    let html = index.text();
    assert!(
        html.contains("AETHER-CAD Industrial Workbench"),
        "GET / must return the real Workbench title; body starts with: {:?}",
        &html[..html.len().min(400)]
    );
    assert!(html.contains(r#"id="root""#), "GET / must return the React root node");
    assert!(
        !html.contains("bundle not embedded"),
        "the placeholder page was served instead of the real packaged UI"
    );
    // The entry document itself must be byte-for-byte the committed dist/index.html.
    let index_asset = ui::asset(ui::UI_INDEX).expect("index.html must be embedded");
    assert_served_asset_is_byte_exact(index_asset, &index.body);
    // `HEAD` must describe the GET resource: real length, no body.
    let head = http_request("HEAD", server.port, "/");
    assert_eq!(head.status, 200, "HEAD / must be 200");
    assert_eq!(head.content_type, "text/html; charset=utf-8");
    assert_eq!(
        head.content_length, index_asset.len,
        "HEAD Content-Length must equal the GET body length"
    );
    assert!(head.body.is_empty(), "HEAD must not carry a body");
    // The entry document must be self-contained: no absolute external script/link origin.
    assert!(
        !html.contains("http://") && !html.contains("https://"),
        "index.html must not reference any absolute (network) URL:\n{html}"
    );

    // Every asset the entry document references must be served by the binary too.
    let mut referenced = Vec::new();
    for attribute in ["src=\"", "href=\""] {
        let mut rest = html.as_str();
        while let Some(start) = rest.find(attribute) {
            let value_start = start + attribute.len();
            let Some(end) = rest[value_start..].find('"') else {
                break;
            };
            let value = &rest[value_start..value_start + end];
            if value.starts_with('/') {
                referenced.push(value.to_string());
            }
            rest = &rest[value_start + end..];
        }
    }
    assert!(
        referenced.iter().any(|path| path.ends_with(".js")),
        "the packaged index.html must reference its JS bundle, found {referenced:?}"
    );
    for path in &referenced {
        let response = http_get(server.port, path);
        assert_eq!(response.status, 200, "asset {path} must be served offline");
        let embedded = ui::asset(path.trim_start_matches('/'))
            .unwrap_or_else(|| panic!("asset {path} is not embedded in the binary"));
        // Real byte-for-byte check: served length AND sha256 AND bytes must equal both the
        // build-time fingerprint and the committed apps/workbench-ui/dist file.
        assert_served_asset_is_byte_exact(embedded, &response.body);
        assert_eq!(
            response.content_length,
            response.body.len(),
            "asset {path}: Content-Length must equal the served body length"
        );
        if path.ends_with(".js") {
            assert!(
                response.content_type.starts_with("text/javascript"),
                "JS asset {path} must be served as JavaScript, got {:?}",
                response.content_type
            );
        }
    }

    // The HTTP API still works alongside the UI (no regression of the existing routes).
    let health = http_get(server.port, "/api/health");
    assert_eq!(health.status, 200, "GET /api/health must keep working");
    assert!(
        health.text().contains("\"status\":\"ok\""),
        "GET /api/health payload regressed: {}",
        health.text()
    );

    // Unknown routes stay honest JSON 404s (the UI handler must not swallow the API namespace).
    let missing = http_get(server.port, "/definitely-not-a-route");
    assert_eq!(missing.status, 404, "unknown route must stay 404");
}

/// The UI is embedded bytes, not a filesystem or dev-server dependency: no process is needed at all
/// to resolve the entry document and its assets.
#[test]
fn ui_is_served_from_embedded_bytes_only() {
    assert!(ui::bundle_present(), "real Workbench bundle must be embedded");
    assert!(
        ui::embedded_asset_count() >= 3,
        "index.html + hashed JS + hashed CSS expected"
    );
    assert!(ui::embedded_paths().any(|path| path == "index.html"));
    assert!(ui::embedded_paths().any(|path| path.ends_with(".js")));
    assert!(ui::embedded_paths().any(|path| path.ends_with(".css")));
    // The compiled-in bytes must equal the build-time fingerprints computed by build.rs.
    ui::verify_embedded_assets().expect("compiled-in assets must match the build-time (len, sha256) table");
    assert_eq!(
        ui::bundle_sha256().len(),
        64,
        "aggregate bundle fingerprint must be a sha256 hex"
    );
}

/// The build-time `(len, sha256)` fingerprints must equal the **committed** `apps/workbench-ui/dist`
/// bytes on disk — this binds the packaged binary to the repository artifact (P2, review D3a).
#[test]
fn committed_dist_assets_match_the_build_time_fingerprints() {
    assert!(ui::bundle_present(), "real Workbench bundle must be embedded");
    for asset in ui::UI_ASSETS {
        let committed = read_committed_dist_file(asset.path);
        assert_eq!(
            committed.len(),
            asset.len,
            "{}: committed length {} != build-time length {}",
            asset.path,
            committed.len(),
            asset.len
        );
        assert_eq!(
            sha256::hex(&committed),
            asset.sha256_hex,
            "{}: committed sha256 != build-time sha256",
            asset.path
        );
        assert_eq!(
            committed.as_slice(),
            asset.bytes,
            "{}: committed bytes != embedded bytes",
            asset.path
        );
        ui::verify_asset_integrity(asset, &committed).unwrap_or_else(|error| panic!("{}: {}", asset.path, error));
    }
}

/// The committed integrity manifest is the independent oracle: it is not regenerated by the build,
/// so a byte-level change to the prebuilt bundle that does not deliberately update the manifest is
/// detected. It must currently agree exactly with the embedded `(path, len, sha256)` table.
#[test]
fn committed_prebuilt_integrity_manifest_binds_the_embedded_bundle() {
    assert!(ui::bundle_present(), "real Workbench bundle must be embedded");
    let entries = read_prebuilt_manifest();
    let problems = manifest_problems(&entries, ui::UI_ASSETS);
    assert!(
        problems.is_empty(),
        "prebuilt integrity manifest disagrees with the embedded bundle:\n  {}",
        problems.join("\n  ")
    );
    assert_eq!(
        entries.len(),
        ui::UI_ASSETS.len(),
        "the manifest must cover exactly the embedded bundle files"
    );

    // The aggregate fingerprint must be re-derivable from the embedded table alone.
    let rows: Vec<String> = ui::UI_ASSETS
        .iter()
        .map(|asset| format!("{}\0{}\0{}", asset.path, asset.len, asset.sha256_hex))
        .collect();
    assert_eq!(
        sha256::hex(rows.join("\n").as_bytes()),
        ui::bundle_sha256(),
        "aggregate bundle fingerprint must match the ordered asset table"
    );
    // And each manifest digest must be the SHA-256 of the committed dist file (length included).
    for (asset_path, digest) in &entries {
        let committed = read_committed_dist_file(asset_path);
        assert_eq!(
            &sha256::hex(&committed),
            digest,
            "committed dist file {asset_path} must hash to its manifest entry"
        );
        assert!(!committed.is_empty(), "{asset_path} must not be empty");
    }
}

/// Negative control for the manifest oracle: a tampered entry (same length) or a missing entry must
/// be reported as a problem, so the build-time check cannot silently accept a corrupted bundle.
#[test]
fn integrity_manifest_check_goes_red_on_tampered_entries() {
    let entries = read_prebuilt_manifest();
    assert!(
        manifest_problems(&entries, ui::UI_ASSETS).is_empty(),
        "the committed manifest must start out consistent"
    );

    // (1) one digest changed while keeping the string length.
    let mut tampered = entries.clone();
    let (tampered_path, original_digest) = tampered[0].clone();
    let mut flipped = original_digest.into_bytes();
    assert_eq!(flipped.len(), 64, "manifest digests are 64 hex chars");
    flipped[0] = if flipped[0] == b'a' { b'b' } else { b'a' };
    tampered[0] = (tampered_path.clone(), String::from_utf8(flipped).expect("hex is ASCII"));
    let problems = manifest_problems(&tampered, ui::UI_ASSETS);
    assert!(
        problems.iter().any(|problem| problem.contains(&tampered_path)),
        "a tampered manifest entry for {tampered_path} must be reported, got {problems:?}"
    );

    // (2) one entry silently dropped.
    let mut dropped = entries.clone();
    dropped.remove(0);
    let problems = manifest_problems(&dropped, ui::UI_ASSETS);
    assert!(
        problems
            .iter()
            .any(|problem| problem.contains("missing from the manifest")),
        "a dropped manifest entry must be reported, got {problems:?}"
    );
}

/// Negative control for the acceptance check: a **same-length** byte corruption must turn the
/// integrity check red. This is exactly the defect the review's destructive test D3a found — the
/// previous assertion only compared lengths against a same-source constant and stayed green.
#[test]
fn asset_integrity_check_goes_red_on_a_corrupted_byte() {
    assert!(ui::bundle_present(), "real Workbench bundle must be embedded");
    let mut checked = 0usize;
    for asset in ui::UI_ASSETS {
        let mut corrupted = asset.bytes.to_vec();
        let middle = corrupted.len() / 2;
        corrupted[middle] ^= 0x01;
        assert_eq!(
            corrupted.len(),
            asset.len,
            "{}: the corruption must keep the length (that was the old blind spot)",
            asset.path
        );
        assert_ne!(
            corrupted, asset.bytes,
            "{}: the corruption must change bytes",
            asset.path
        );

        // (1) the public integrity helper rejects the same-length corruption on the sha256 alone.
        let error =
            ui::verify_asset_integrity(asset, &corrupted).expect_err("a same-length byte corruption must be rejected");
        assert!(
            error.contains("sha256"),
            "{}: the failure must name the hash mismatch, got: {error}",
            asset.path
        );

        // (2) the exact helper used by `packaged_app_runs_offline` panics on the corrupted body, so
        //     a corrupted JS byte would fail the acceptance test instead of passing silently.
        let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
            assert_served_asset_is_byte_exact(asset, &corrupted);
        }));
        assert!(
            outcome.is_err(),
            "{}: the acceptance byte-exact helper must reject a same-length corruption",
            asset.path
        );

        // (3) every asset is individually covered (index.html alone was already guarded by the
        //     title/root assertions; the JS/CSS assets had no content guard before this change).
        checked += 1;
    }
    assert!(
        checked >= 3,
        "expected index.html + hashed JS + hashed CSS, checked {checked}"
    );

    // Sanity: the uncorrupted bundle passes the very same helper.
    for asset in ui::UI_ASSETS {
        assert_served_asset_is_byte_exact(asset, asset.bytes);
    }
}

/// Every embedded byte must be free of remote-CDN references: the packaged UI may not fetch anything
/// from the network (offline requirement).
#[test]
fn packaged_ui_has_no_external_cdn_dependency() {
    assert!(ui::bundle_present(), "real Workbench bundle must be embedded");
    for asset in ui::UI_ASSETS {
        let text = String::from_utf8_lossy(asset.bytes);
        for marker in FORBIDDEN_CDN_MARKERS {
            assert!(
                !text.contains(marker),
                "embedded asset {} references the external CDN host {marker}; the packaged UI must be offline",
                asset.path
            );
        }
    }
}

/// Only `GET`/`HEAD` and only the `/` namespace serve UI bytes; `/api/...` is never intercepted.
#[test]
fn ui_handler_stays_out_of_the_api_namespace() {
    assert!(ui::serve("GET", "/api/health").is_none());
    assert!(ui::serve("GET", "/api/snapshot/0/binary").is_none());
    assert!(ui::serve("POST", "/").is_none());
    assert!(ui::serve("GET", "/../crates/aether-app/Cargo.toml").is_none());
    let (status, content_type, _) = ui::serve("HEAD", "/").expect("HEAD / must describe the UI");
    assert_eq!(status, 200);
    assert_eq!(content_type, "text/html; charset=utf-8");
}
