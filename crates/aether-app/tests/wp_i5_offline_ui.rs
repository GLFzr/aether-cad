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
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use aether_app::ui;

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
    body: Vec<u8>,
}

impl RawHttpResponse {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

fn http_get(port: u16, target: &str) -> RawHttpResponse {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .unwrap_or_else(|error| panic!("connect to 127.0.0.1:{port} failed: {error}"));
    stream.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    write!(
        stream,
        "GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .expect("write HTTP request");
    stream.flush().unwrap();

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).expect("read HTTP response");
    let header_end = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap_or_else(|| panic!("no header terminator in response for {target}"));
    let header = String::from_utf8_lossy(&raw[..header_end]).into_owned();
    let body = raw[header_end + 4..].to_vec();

    let mut lines = header.split("\r\n");
    let status_line = lines.next().unwrap_or_default();
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .unwrap_or_else(|| panic!("malformed status line for {target}: {status_line:?}"));
    let content_type = lines
        .find_map(|line| {
            line.split_once(':')
                .filter(|(name, _)| name.eq_ignore_ascii_case("content-type"))
                .map(|(_, value)| value.trim().to_string())
        })
        .unwrap_or_default();
    RawHttpResponse {
        status,
        content_type,
        body,
    }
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
        let asset = http_get(server.port, path);
        assert_eq!(asset.status, 200, "asset {path} must be served offline");
        assert!(!asset.body.is_empty(), "asset {path} must not be empty");
        let embedded = ui::asset(path.trim_start_matches('/'))
            .unwrap_or_else(|| panic!("asset {path} is not embedded in the binary"));
        assert_eq!(
            asset.body.len(),
            embedded.bytes.len(),
            "asset {path} must be served byte-for-byte from the embedded bundle"
        );
        if path.ends_with(".js") {
            assert!(
                asset.content_type.starts_with("text/javascript"),
                "JS asset {path} must be served as JavaScript, got {:?}",
                asset.content_type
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
