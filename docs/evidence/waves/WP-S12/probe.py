#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""WP-S12 evidence probe: STEP metadata (D04) and IGES entity records (M26) on the shipped binary.

Drives the *shipped product entry points only* (`aether-app --serve` -> `/api/evaluate`,
`/api/export/stp`, `/api/export/igs`, `/api/mcp`), exactly like tools/gate_s does, so the recorded
facts are about the shipped bytes rather than about a unit-test helper.

Usage:
    python docs/evidence/waves/WP-S12/probe.py \
        --binary <aether-app.exe> --build default|occt --label baseline \
        --out docs/evidence/waves/WP-S12/probe_baseline_default.json

The probe never mutates the source tree. It records, for each part:
  * STEP  : HTTP status/bytes, the FILE_NAME name field, every PRODUCT('id','name','',(#..))
            occurrence, and the FILE_SCHEMA declaration (the file's own bytes);
  * IGES  : HTTP status/bytes, whether the body is a structurally valid IGES 5.3 file
            (80-column records, S/G/D/P/T sequence), the DE-record count and per-type census;
  * bundle: the `schema` / `schema_error` / `ap242` fields the manufacturing bundle reports,
            plus `bundle_info` and `unavailable` keys.
"""
import argparse
import hashlib
import http.client
import json
import os
import re
import socket
import subprocess
import sys
import time
import urllib.request

BOX_SRC = "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);"
BORE_SRC = (
    "let base = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n"
    "    |> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = 18.0mm, depth = 50.0mm);"
)
CYL_SRC = "let c = cylinder(radius = 20.0mm, height = 40.0mm);"
# In the OCCT build a fillet is OCCT-first (contract D2 row 11), so the active handle is
# OCCT-owned and `/api/export/stp` takes the real OpenCASCADE writer (_not_ the analytic one).
FILLET_SRC = (
    "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n"
    "    |> fillet(target = edges(convex), radius = 6.0mm);"
)

PART_NAME = "GBX-45-HOUSING"


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def free_port():
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def wait_port(port, proc, timeout=60.0):
    deadline = time.time() + timeout
    while time.time() < deadline:
        if proc.poll() is not None:
            raise RuntimeError("server exited early with code %r" % (proc.returncode,))
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.5):
                return True
        except OSError:
            time.sleep(0.2)
    raise RuntimeError("server did not open port %d within %.0fs" % (port, timeout))


def http_post(port, path, payload, timeout=600.0):
    body = json.dumps(payload).encode("utf-8")
    req = urllib.request.Request(
        "http://127.0.0.1:%d%s" % (port, path),
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.status, resp.headers.get("Content-Type", ""), resp.read()
    except urllib.error.HTTPError as exc:  # 4xx/5xx: the refusal body is evidence too
        return exc.code, exc.headers.get("Content-Type", ""), exc.read()
    except Exception as exc:  # noqa: BLE001 - the probe reports transport failures as evidence
        return None, "", str(exc).encode("utf-8")


STEP_STRING = r"'((?:[^']|'')*)'"


def parse_step_metadata(text):
    """Read FILE_NAME / PRODUCT / FILE_SCHEMA back from the shipped STEP bytes."""
    out = {"file_schema": None, "file_name": None, "products": []}
    m = re.search(r"FILE_NAME\(" + STEP_STRING, text)
    if m:
        out["file_name"] = m.group(1).replace("''", "'")
    for pm in re.finditer(r"PRODUCT\(" + STEP_STRING + r"," + STEP_STRING, text):
        out["products"].append(
            [pm.group(1).replace("''", "'"), pm.group(2).replace("''", "'")]
        )
    sm = re.search(r"FILE_SCHEMA\(\s*\(\s*'" + r"((?:[^']|'')*)" + r"'\s*\)\s*\)", text)
    if sm:
        out["file_schema"] = sm.group(1)
    return out


IGES_DE_LINE = re.compile(r"^.{72}D\d{7}$")


def parse_iges(text):
    """Structurally parse an IGES 5.3 file and census its Directory Entry records.

    A DE record is two 80-column lines whose column 73 is 'D'; the entity type number is the
    first 8-column field of each line. `entity_count` is therefore `len(de_lines) // 2`.
    """
    info = {
        "is_iges": text.startswith("AETHER-CAD Industrial IGES")
        or text.lstrip().startswith("AETHER-CAD"),
        "line_count": 0,
        "all_lines_80_cols": True,
        "sections": {},
        "de_line_count": 0,
        "entity_count": 0,
        "entity_types": {},
        "t_reached": False,
        "sample_de_type_fields": [],
    }
    lines = text.splitlines()
    info["line_count"] = len(lines)
    seq = {"S": [], "G": [], "D": [], "P": []}
    for line in lines:
        if len(line) != 80:
            info["all_lines_80_cols"] = False
        if len(line) >= 2:
            kind = line[72] if len(line) > 72 else ""
            if kind in seq:
                seq[kind].append(line)
            elif line.startswith("S") and "T" in line[32:33]:
                info["t_reached"] = True
    for kind, rows in seq.items():
        info["sections"][kind] = len(rows)
    de = seq["D"]
    info["de_line_count"] = len(de)
    info["entity_count"] = len(de) // 2
    for i in range(0, len(de) - 1, 2):
        first = de[i][0:8].strip()
        try:
            etype = int(first)
        except ValueError:
            continue
        info["entity_types"][str(etype)] = info["entity_types"].get(str(etype), 0) + 1
        if len(info["sample_de_type_fields"]) < 12:
            info["sample_de_type_fields"].append(etype)
    return info


def mcp_call(port, name, arguments):
    status, ctype, raw = http_post(
        port,
        "/api/mcp",
        {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": arguments}},
    )
    payload = None
    try:
        payload = json.loads(raw.decode("utf-8"))
    except Exception:  # noqa: BLE001
        payload = None
    return {"http": status, "content_type": ctype, "payload": payload, "bytes": len(raw)}


def probe(binary, build, label, dump_dir=None):
    port = free_port()
    log_path = os.path.join(os.environ.get("TMP", "."), "wp_s12_probe_%s_%s.log" % (label, build))
    log = open(log_path, "wb")
    proc = subprocess.Popen([binary, "--serve", str(port)], stdout=log, stderr=subprocess.STDOUT)
    if dump_dir:
        os.makedirs(dump_dir, exist_ok=True)
    result = {
        "label": label,
        "build": build,
        "binary": {"path": os.path.abspath(binary), "bytes": os.path.getsize(binary), "sha256": sha256_file(binary)},
        "part_name_requested": PART_NAME,
        "probes": {},
        "server_log": log_path,
    }
    try:
        wait_port(port, proc)

        for key, source in (("box", BOX_SRC), ("bore", BORE_SRC), ("cylinder", CYL_SRC), ("fillet", FILLET_SRC)):
            entry = {}
            st, ct, raw = http_post(port, "/api/evaluate", {"source_code": source})
            entry["evaluate"] = {"http": st, "content_type": ct, "bytes": len(raw)}
            try:
                entry["evaluate"]["json_ok"] = bool(json.loads(raw.decode("utf-8")))
            except Exception:  # noqa: BLE001
                entry["evaluate"]["json_ok"] = False

            # ---- STEP metadata (D04) -------------------------------------------------
            st, ct, raw = http_post(port, "/api/export/stp", {"part_name": PART_NAME})
            stp = raw.decode("utf-8", "replace")
            entry["stp"] = {
                "http": st,
                "content_type": ct,
                "bytes": len(raw),
                "metadata": parse_step_metadata(stp) if raw else None,
                "head": stp[:400],
            }
            if dump_dir and raw:
                with open(os.path.join(dump_dir, "%s_%s_%s.stp" % (label, build, key)), "wb") as fh:
                    fh.write(raw)
            # ---- IGES entity records (M26) -------------------------------------------
            st, ct, raw = http_post(port, "/api/export/igs", {"part_name": PART_NAME})
            igs = raw.decode("utf-8", "replace")
            entry["igs"] = {
                "http": st,
                "content_type": ct,
                "bytes": len(raw),
                "body_head": igs[:300],
                "parse": parse_iges(igs) if raw and st == 200 else None,
            }
            if st != 200:
                try:
                    entry["igs"]["error"] = json.loads(raw.decode("utf-8")).get("error")
                except Exception:  # noqa: BLE001
                    entry["igs"]["error"] = None
            if dump_dir and raw and st == 200:
                with open(os.path.join(dump_dir, "%s_%s_%s.igs" % (label, build, key)), "wb") as fh:
                    fh.write(raw)

            # ---- bundle payload (schema, D01/D17) ------------------------------------
            bundle = mcp_call(port, "aether_export_manufacturing_bundle", {"part_name": PART_NAME})
            payload = (bundle.get("payload") or {}).get("result") or {}
            stp_bundle = (payload.get("bundle") or {}).get("stp") or ""
            entry["bundle"] = {
                "http": bundle["http"],
                "schema": payload.get("schema"),
                "schema_error": payload.get("schema_error"),
                "schema_source": payload.get("schema_source"),
                "ap242_requested": payload.get("ap242"),
                "bundle_stp_metadata": parse_step_metadata(stp_bundle) if stp_bundle else None,
                "bundle_info": payload.get("bundle_info"),
                "unavailable_keys": sorted((payload.get("unavailable") or {}).keys()),
                "igs_bytes": len(((payload.get("bundle") or {}).get("igs") or "")),
                "igs_report": payload.get("bundle_info"),
            }
            result["probes"][key] = entry
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=15)
        except subprocess.TimeoutExpired:
            proc.kill()
        log.close()
    return result


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", required=True)
    ap.add_argument("--build", choices=["default", "occt"], required=True)
    ap.add_argument("--label", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--dump-dir", default=None, help="optional directory for the raw .stp/.igs bodies")
    args = ap.parse_args()

    result = probe(args.binary, args.build, args.label, args.dump_dir)
    result["dump_dir"] = args.dump_dir
    result["repo_head"] = subprocess.check_output(
        ["git", "-C", os.path.dirname(os.path.abspath(__file__)), "rev-parse", "HEAD"], text=True
    ).strip()
    # The probe lives inside the repo, but compute the head from the source root if possible.
    src_root = os.environ.get("WP_S12_SRC_ROOT")
    if src_root:
        result["repo_head"] = subprocess.check_output(["git", "-C", src_root, "rev-parse", "HEAD"], text=True).strip()
        result["repo_dirty"] = bool(
            subprocess.check_output(["git", "-C", src_root, "status", "--porcelain"], text=True).strip()
        )
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    with open(args.out, "w", encoding="utf-8") as fh:
        json.dump(result, fh, ensure_ascii=False, indent=2)
    print("wrote %s" % args.out)


if __name__ == "__main__":
    main()
