#!/usr/bin/env python
"""Gate-S driver: talks to the shipped product entries only.

  * HTTP: GET /api/health, POST /api/evaluate, POST /api/export/<kind>,
    GET /api/snapshot/<i>/binary, POST /api/mcp, GET /
  * CLI: the aether-app binary itself (--build-chassis / --build-turbofan /
    --build-porsche911 / --mcp-stdio)

No crate/module is imported; no kernel function is called.  The driver only
knows byte streams and JSON documents that a customer could also obtain.
"""
import ctypes
import hashlib
import json
import os
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
# Build semantics after WP-K5 / D-032 (2026-12-06):
#   * `default`  = the SHIPPED product build.  Since WP-K5 `cargo build -p aether-app`
#                  has `default = ["occt"]`, so this is the OCCT product build
#                  (`target/debug/aether-app.exe`).
#   * `occt`     = legacy label for the same product build (kept so historical case
#                  build labels and `--builds occt` keep working).  Same path/sha.
#   * `analytic` = pure-Rust parser build: `--no-default-features`, compiled into its
#                  own CARGO_TARGET_DIR (`target/analytic`) so the two feature sets do
#                  not force cargo to rebuild the workspace back and forth.
DEFAULT_BINARIES = {
    "default": os.path.join(REPO, "target", "debug", "aether-app.exe"),
    "occt": os.path.join(REPO, "target", "debug", "aether-app.exe"),
    "analytic": os.path.join(REPO, "target", "analytic", "debug", "aether-app.exe"),
}
BUILD_HINTS = {
    "default": "cargo build -j 1 -p aether-app",
    "occt": "cargo build -j 1 -p aether-app",
    "analytic": "CARGO_TARGET_DIR=G:/newcad/target/analytic cargo build -j 1 -p aether-app "
                "--no-default-features",
}
BUILD_SEMANTICS = {
    "default": {
        "meaning": "shipped product default (WP-K5: aether-app default features include occt)",
        "command": "cargo build -j 1 -p aether-app",
        "path": "target/debug/aether-app.exe",
    },
    "occt": {
        "meaning": "legacy alias of the product default build (same binary as `default`)",
        "command": "cargo build -j 1 -p aether-app",
        "path": "target/debug/aether-app.exe",
    },
    "analytic": {
        "meaning": "pure-Rust parser kernel, the pre-WP-K5 product default",
        "command": "CARGO_TARGET_DIR=G:/newcad/target/analytic cargo build -j 1 -p aether-app "
                   "--no-default-features",
        "path": "target/analytic/debug/aether-app.exe",
    },
    "both": {
        "meaning": "cross-build comparison: analytic (parser) + default (OCCT product)",
        "expands_to": ["analytic", "default"],
    },
}


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def port_free(port):
    try:
        s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        s.bind(("127.0.0.1", port))
        s.close()
        return True
    except OSError:
        return False


def wait_port(port, timeout=120):
    t0 = time.time()
    while time.time() - t0 < timeout:
        try:
            s = socket.create_connection(("127.0.0.1", port), 0.25)
            s.close()
            return True
        except OSError:
            time.sleep(0.05)
    return False


def _request(url, method, body, timeout):
    req = urllib.request.Request(url, data=body if body else None, method=method)
    if body:
        req.add_header("Content-Type", "application/json")
    t0 = time.time()
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return {"status": resp.status, "bytes": resp.read(),
                    "secs": time.time() - t0, "http": resp.status}
    except urllib.error.HTTPError as exc:
        return {"status": -exc.code, "bytes": exc.read(),
                "secs": time.time() - t0, "http": -exc.code}
    except Exception as exc:  # socket timeout / reset / decode
        return {"status": None, "bytes": b"", "secs": time.time() - t0,
                "http": None, "transport_error": repr(exc)}


def _handle_count(pid):
    """OS handle count of the server process (Windows); None when unavailable."""
    if os.name != "nt":
        return None
    try:
        kernel32 = ctypes.windll.kernel32
        PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
        handle = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, int(pid))
        if not handle:
            return None
        count = ctypes.c_uint32(0)
        ok = kernel32.GetProcessHandleCount(handle, ctypes.byref(count))
        kernel32.CloseHandle(handle)
        return int(count.value) if ok else None
    except Exception:
        return None


class Server:
    """Owned `aether-app --serve <port>` process."""

    def __init__(self, build, binary, port, log_dir, timeout_scale=1.0):
        self.build = build
        self.binary = binary
        self.port = int(port)
        self.timeout_scale = timeout_scale
        self.log_dir = log_dir
        self.proc = None
        self.log_file = None
        self.started_at = None
        self.tools_cache = None
        self._env = self._make_env()

    def _make_env(self):
        env = dict(os.environ)
        tmp = os.path.join(REPO, "target", "gate_s_tmp")
        os.makedirs(tmp, exist_ok=True)
        env["TMP"] = tmp
        env["TEMP"] = tmp
        env["RUST_MIN_STACK"] = "33554432"
        env["RUST_BACKTRACE"] = "0"
        occt = os.path.join(REPO, "target", "occt-prebuilt",
                            "occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD")
        if os.path.isdir(occt):
            env.setdefault("OCCT_ROOT", occt)
        return env

    def start(self):
        if self.proc is not None and self.proc.poll() is None:
            return
        if not port_free(self.port):
            raise RuntimeError("port %d is occupied; refusing to attach to a foreign process"
                               % self.port)
        os.makedirs(self.log_dir, exist_ok=True)
        log_path = os.path.join(self.log_dir, "srv_%s_%d.log" % (self.build, self.port))
        self.log_file = open(log_path, "ab")
        self.proc = subprocess.Popen(
            [self.binary, "--serve", str(self.port)],
            stdout=self.log_file, stderr=subprocess.STDOUT,
            cwd=REPO, env=self._env,
        )
        self.started_at = time.time()
        if not wait_port(self.port, 180):
            if self.proc.poll() is not None:
                raise RuntimeError("server exited early rc=%s (see %s)"
                                   % (self.proc.returncode, log_path))
            self.stop()
            raise RuntimeError("server never listened on port %d (see %s)" % (self.port, log_path))
        # /api/health is the documented readiness probe
        for _ in range(600):
            resp = _request("http://127.0.0.1:%d/api/health" % self.port, "GET", b"", 5)
            if resp["http"] == 200:
                return
            if self.proc.poll() is not None:
                raise RuntimeError("server died before health became 200")
            time.sleep(0.05)
        raise RuntimeError("health endpoint never returned 200")

    def stop(self):
        if self.proc is not None:
            try:
                self.proc.terminate()
                self.proc.wait(timeout=15)
            except Exception:
                try:
                    self.proc.kill()
                    self.proc.wait(timeout=10)
                except Exception:
                    pass
            self.proc = None
        if self.log_file is not None:
            try:
                self.log_file.close()
            except Exception:
                pass
            self.log_file = None
        # wait for the port to be released so the next start cannot race
        for _ in range(100):
            if port_free(self.port):
                break
            time.sleep(0.05)

    @property
    def pid(self):
        return self.proc.pid if self.proc is not None else None

    def url(self, path):
        return "http://127.0.0.1:%d%s" % (self.port, path)

    def request(self, method, path, body=b"", timeout=600):
        return _request(self.url(path), method, body, timeout * self.timeout_scale)

    def evaluate(self, source, include_mesh=False, timeout=600):
        body = json.dumps({"source_code": source, "include_mesh": bool(include_mesh)}).encode("utf-8")
        return self.request("POST", "/api/evaluate", body, timeout)

    def export(self, kind, timeout=600):
        return self.request("POST", "/api/export/" + kind, b"{}", timeout)

    def mcp(self, name, arguments, timeout=600):
        payload = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                   "params": {"name": name, "arguments": arguments or {}}}
        return self.request("POST", "/api/mcp", json.dumps(payload).encode("utf-8"), timeout)

    def tools_list(self, timeout=120):
        return self.request("POST", "/api/mcp",
                            json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/list",
                                        "params": {}}).encode("utf-8"), timeout)

    def tool_names(self):
        if self.tools_cache is None:
            try:
                resp = self.tools_list()
                payload = json.loads(resp["bytes"])
                tools = (payload.get("result") or {}).get("tools") or []
                self.tools_cache = sorted(t.get("name") for t in tools if t.get("name"))
            except Exception:  # noqa: BLE001 - a missing surface is itself an observation
                self.tools_cache = []
        return list(self.tools_cache)


def _read_text(raw_bytes, limit=64 << 20):
    """Decode an export payload; keep the first `limit` bytes when huge."""
    truncated = len(raw_bytes) > limit
    chunk = raw_bytes[:limit]
    try:
        text = chunk.decode("utf-8")
    except UnicodeDecodeError:
        text = chunk.decode("utf-8", "replace")
    return text, truncated


class CaseRunner:
    """Executes one case (all steps) against one build."""

    def __init__(self, server, repo, build, log_dir, timeout_scale=1.0, binary=None):
        self.server = server
        self.repo = repo
        self.build = build
        self.log_dir = log_dir
        self.timeout_scale = timeout_scale
        self.binary = binary or (server.binary if server is not None else None)

    # -- helpers ---------------------------------------------------------
    def _source_for(self, step):
        if step.get("source") is not None:
            return step["source"]
        model = step.get("model") or step.get("file")
        if not model:
            raise RuntimeError("step has neither source nor model")
        path = model if os.path.isabs(model) else os.path.join(self.repo, model)
        with open(path, "r", encoding="utf-8") as fh:
            return fh.read()

    def _exec_evaluate(self, step):
        if step.get("source_pad"):
            pad = step["source_pad"]
            source = "//" + ("x" * int(pad.get("bytes", 1 << 20))) + str(pad.get("suffix", ""))
        else:
            source = self._source_for(step)
        resp = self.server.evaluate(source, include_mesh=bool(step.get("include_mesh", False)),
                                    timeout=float(step.get("timeout_s", 600)))
        record = {"op": "evaluate", "http": resp["http"], "bytes": len(resp["bytes"]),
                  "secs": round(resp["secs"], 3), "model": step.get("model"),
                  "label": step.get("label")}
        try:
            record["json"] = json.loads(resp["bytes"])
        except Exception:
            record["json"] = None
            record["raw_head"] = resp["bytes"][:2000].decode("utf-8", "replace")
        err = None
        j = record.get("json") or {}
        if j.get("error") is not None:
            err = j.get("error")
        elif isinstance(j.get("evaluation"), dict) and j["evaluation"].get("error") is not None:
            err = j["evaluation"]["error"]
        record["error_text"] = json.dumps(err, ensure_ascii=False) if isinstance(err, (dict, list)) else (str(err) if err else "")
        record["snapshot_count"] = len(j.get("snapshots") or [])
        return record

    def _exec_export(self, step):
        kind = step["kind"]
        body = b"{}"
        if step.get("part_name"):
            body = json.dumps({"part_name": step["part_name"]}).encode("utf-8")
        resp = self.server.request("POST", "/api/export/" + kind, body,
                                   timeout=float(step.get("timeout_s", 600)))
        text, truncated = _read_text(resp["bytes"])
        record = {"op": "export", "kind": kind, "http": resp["http"],
                  "bytes": len(resp["bytes"]), "secs": round(resp["secs"], 3),
                  "text": text, "truncated": truncated}
        return record

    def _exec_mcp(self, step):
        resp = self.server.mcp(step["name"], step.get("arguments") or {},
                               timeout=float(step.get("timeout_s", 600)))
        record = {"op": "mcp", "name": step["name"], "http": resp["http"],
                  "bytes": len(resp["bytes"]), "secs": round(resp["secs"], 3)}
        try:
            payload = json.loads(resp["bytes"])
        except Exception:
            payload = None
        record["json"] = payload
        if payload is not None:
            record["result"] = payload.get("result")
            record["jsonrpc_error"] = payload.get("error")
        return record

    def _exec_http(self, step):
        resp = self.server.request(step.get("method", "GET"), step["path"],
                                   (step.get("body") or "").encode("utf-8") if step.get("body") else b"",
                                   timeout=float(step.get("timeout_s", 300)))
        record = {"op": "http", "path": step["path"], "http": resp["http"],
                  "bytes": len(resp["bytes"]), "secs": round(resp["secs"], 3)}
        text, _ = _read_text(resp["bytes"], 4 << 20)
        record["text"] = text
        return record

    def _exec_snapshot(self, step):
        resp = self.server.request("GET", "/api/snapshot/%d/binary" % int(step.get("index", 0)),
                                   b"", timeout=300)
        record = {"op": "snapshot", "http": resp["http"], "bytes": len(resp["bytes"]),
                  "secs": round(resp["secs"], 3)}
        return record

    def _exec_cli(self, step):
        binary = self.binary
        args = [binary] + [str(a) for a in step.get("args") or []]
        env = dict(os.environ)
        env["TMP"] = os.path.join(self.repo, "target", "gate_s_tmp")
        env["TEMP"] = env["TMP"]
        env["RUST_BACKTRACE"] = "0"
        occt = os.path.join(self.repo, "target", "occt-prebuilt",
                            "occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD")
        if os.path.isdir(occt):
            env.setdefault("OCCT_ROOT", occt)
        t0 = time.time()
        try:
            proc = subprocess.run(args, cwd=self.repo, env=env, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, timeout=float(step.get("timeout_s", 900)))
            record = {"op": "cli", "argv": args[1:], "http": None, "secs": round(time.time() - t0, 3),
                      "exit_code": proc.returncode,
                      "stdout": proc.stdout.decode("utf-8", "replace")[:20000],
                      "stderr": proc.stderr.decode("utf-8", "replace")[:20000]}
            record["http"] = 200 if proc.returncode == 0 else 500
        except subprocess.TimeoutExpired:
            record = {"op": "cli", "argv": args[1:], "http": None, "exit_code": None,
                      "secs": round(time.time() - t0, 3), "stdout": "", "stderr": "timeout"}
        return record

    # -- measurement -----------------------------------------------------
    def _measure_handles(self, case, last_source):
        spec = case["expect"]["handle_count"]
        if self.server is None:
            return {"before": None, "after": None, "growth": None,
                    "error": "no server process for handle measurement"}
        cycles = int(spec.get("cycles", 30)) if isinstance(spec, dict) else 30
        pid = self.server.pid
        before = _handle_count(pid)
        if before is None:
            return {"before": None, "after": None, "growth": None,
                    "cycles": cycles, "error": "handle counter unavailable"}
        for _ in range(cycles):
            self.server.evaluate(last_source)
            self.server.export("stp")
        after = _handle_count(pid)
        if after is None:
            return {"before": before, "after": None, "growth": None,
                    "cycles": cycles, "error": "handle counter unavailable after cycles"}
        return {"before": before, "after": after, "growth": after - before, "cycles": cycles}

    # -- public ----------------------------------------------------------
    def run(self, case):
        started = time.time()
        obs = {"case_id": case["id"], "build": self.build, "steps": [],
               "repo_root": self.repo, "total_secs": 0.0}
        if case.get("kind") == "repo":
            obs["total_secs"] = time.time() - started
            return obs
        last_source = None
        for step in case.get("steps") or []:
            if step.get("source_from_mcp"):
                ref = step["source_from_mcp"]
                mcp_step = (obs.get("mcp") or {}).get(ref.get("tool"))
                result = (mcp_step or {}).get("result") or {}
                extracted = result.get(ref.get("field", "dsl"))
                if extracted:
                    step = dict(step)
                    step["source"] = extracted
                else:
                    record = {"op": "evaluate", "http": None,
                              "error_text": "no %s.%s from %s"
                                            % (ref.get("tool"), ref.get("field", "dsl"),
                                               ref.get("tool")),
                              "fatal": True}
                    obs["steps"].append(record)
                    obs["fatal"] = record["error_text"]
                    break
            op = step.get("op")
            try:
                if op == "evaluate":
                    record = self._exec_evaluate(step)
                    if step.get("source_pad"):
                        pad = step["source_pad"]
                        last_source = "//" + ("x" * int(pad.get("bytes", 1 << 20))) + str(
                            pad.get("suffix", ""))
                    else:
                        last_source = self._source_for(step)
                elif op == "export":
                    record = self._exec_export(step)
                elif op == "mcp":
                    record = self._exec_mcp(step)
                elif op == "http":
                    record = self._exec_http(step)
                elif op == "snapshot":
                    record = self._exec_snapshot(step)
                elif op == "cli":
                    record = self._exec_cli(step)
                else:
                    record = {"op": op, "error_text": "unknown step op"}
            except Exception as exc:  # noqa: BLE001 - a broken step must not kill the run
                record = {"op": op, "http": None, "error_text": "driver error: %r" % (exc,),
                          "fatal": True}
            if step.get("label"):
                record["label"] = step["label"]
            obs["steps"].append(record)
            if op == "mcp" and record.get("name"):
                obs.setdefault("mcp", {})[record["name"]] = record
            if record.get("fatal"):
                obs["fatal"] = record["error_text"]
                break
        # indexed views used by assertions
        obs["exports"] = {s["kind"]: s for s in obs["steps"] if s.get("op") == "export"}
        obs["mcp"] = {s["name"]: s for s in obs["steps"] if s.get("op") == "mcp"}
        if last_source is not None and "handle_count" in (case.get("expect") or {}):
            try:
                obs["handle"] = self._measure_handles(case, last_source)
            except Exception as exc:  # noqa: BLE001
                obs["handle"] = {"before": None, "after": None, "growth": None,
                                 "error": "driver error: %r" % (exc,)}
        if self.server is not None:
            obs["mcp_tool_surface"] = {"names": self.server.tool_names()}
        obs["total_secs"] = time.time() - started
        return obs
