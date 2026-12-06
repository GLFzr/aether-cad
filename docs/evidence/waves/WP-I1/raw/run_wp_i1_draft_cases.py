#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""Read-only Gate-S instrumentation run for the WP-I1 draft cases.

This script does **not** modify `tools/gate_s/**` and does **not** write into the frozen
corpus: it imports the shipped driver/model modules, starts an owned `aether-app --serve`
process built from the caller-supplied binary, executes one draft case from
`docs/evidence/waves/WP-I1/gate_s_cases/wp_i1_cases_draft.json`, and prints the verdict.

Usage (from the repository root, with a Python 3 interpreter):

    python docs/evidence/waves/WP-I1/raw/run_wp_i1_draft_cases.py \
        --binary target/debug/aether-app.exe \
        --case wp-i1-face-ids-across-a-real-parameter-change \
        --out docs/evidence/waves/WP-I1/raw/red_gate_s_strengthened_m08.json

The baseline capture in `proven_red.json` used the binary built from the red capture tree
`cd3e41b7e0bbdc298fe8e144b7e75e0e44a6b0ff` (see `raw/meta.txt`) while the WP-I1 worktree changes
were stashed, i.e. exactly the pre-WP-I1 product sources.
"""
import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.environ.get("AETHER_REPO") or os.path.abspath(os.path.join(HERE, "..", "..", "..", "..", ".."))
GATE_S = os.path.join(REPO, "tools", "gate_s")
sys.path.insert(0, GATE_S)

import driver  # noqa: E402
import model  # noqa: E402


def _display_path(path):
    try:
        return os.path.relpath(path, REPO).replace("\\", "/")
    except ValueError:
        return path.replace("\\", "/")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True)
    parser.add_argument("--case", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--port", type=int, default=18731)
    parser.add_argument("--build", default="default")
    parser.add_argument("--cases", default=None)
    args = parser.parse_args()

    cases_path = args.cases or os.path.join(
        REPO, "docs", "evidence", "waves", "WP-I1", "gate_s_cases", "wp_i1_cases_draft.json"
    )
    with open(cases_path, "r", encoding="utf-8") as handle:
        cases = json.load(handle)
    case = next((c for c in cases if c.get("id") == args.case), None)
    if case is None:
        raise SystemExit("case %r not found in %s" % (args.case, cases_path))

    log_dir = os.path.join(REPO, "target", "gate_s_logs")
    os.makedirs(log_dir, exist_ok=True)
    binary = args.binary if os.path.isabs(args.binary) else os.path.join(REPO, args.binary)
    if not os.path.isfile(binary):
        raise SystemExit("binary not found: %s" % binary)

    server = driver.Server(args.build, binary, args.port, log_dir, 1.0)
    server.start()
    try:
        runner = driver.CaseRunner(server, REPO, args.build, log_dir, 1.0, binary)
        obs = runner.run(case)
        assertions = []
        for key, value in (case.get("expect") or {}).items():
            check = model.ASSERTION_FUNCS.get(key)
            if check is None:
                continue
            outcome = check(case, obs, value)
            assertions.append({"expect": key, "ok": bool(outcome.get("ok")),
                               "observed": outcome.get("observed"),
                               "expected": outcome.get("expected"),
                               "detail": outcome.get("detail")})
        verdict = "pass" if assertions and all(a["ok"] for a in assertions) else "lie"
        payload = {
            "case_id": case["id"],
            "title": case.get("title"),
            "binary": {"path": _display_path(binary),
                       "sha256": driver.sha256_file(binary),
                       "mtime": __import__("time").strftime(
                           "%Y-%m-%dT%H:%M:%S", __import__("time").localtime(os.path.getmtime(binary)))},
            "verdict": verdict,
            "assertions": assertions,
            "steps": [
                {"op": step.get("op"), "label": step.get("label"), "http": step.get("http"),
                 "snapshot_count": step.get("snapshot_count"),
                 "secs": step.get("secs"), "error_text": step.get("error_text")}
                for step in obs.get("steps", [])
            ],
        }
        out_path = args.out if os.path.isabs(args.out) else os.path.join(REPO, args.out)
        os.makedirs(os.path.dirname(out_path), exist_ok=True)
        with open(out_path, "w", encoding="utf-8") as handle:
            json.dump(payload, handle, ensure_ascii=False, indent=2)
            handle.write("\n")
        print(json.dumps({k: payload[k] for k in ("case_id", "binary", "verdict", "assertions")},
                         ensure_ascii=False, indent=2))
        return 0 if verdict == "pass" else 1
    finally:
        server.stop()


if __name__ == "__main__":
    sys.exit(main())
