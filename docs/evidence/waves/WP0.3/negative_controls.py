#!/usr/bin/env python
"""WP0.3 negative controls for the new Gate-S assertion `bundle_schema_matches_file`.

NC1 is a real product run: the pre-WP0.3 OCCT binary (sha256 6a3bec2e..., built from master
bd767e2) is driven through the shipped HTTP/MCP surface and the case judges LIE.
NC2 is an instrument-level injection that uses the *real* AP214 STEP bytes NC1 produced and the
exact lie the register names: a bundle that claims AP242 while the file is AP214.
"""
import json
import os
import sys

REPO = "G:/newcad/.worktrees/WP0.3"
sys.path.insert(0, os.path.join(REPO, "tools", "gate_s"))
import model  # noqa: E402

EV = os.path.join(REPO, "docs", "evidence", "waves", "WP0.3")
CAPTURE = "G:/newcad/target/tmp/capture_prefix_occt"


def main():
    ap214 = open(os.path.join(CAPTURE, "export.stp"), "r", encoding="utf-8").read()
    cases = model.load_cases(os.path.join(REPO, "tools", "gate_s", "cases"))
    case = next(c for c in cases if c["id"] == "wp03-schema-occt")

    # NC2: the reported claim says AP242, the shipped bytes say AP214 -> must be LIE (exit red).
    obs = {
        "steps": [
            {"op": "evaluate", "http": 200, "snapshot_count": 7},
            {"op": "mcp", "name": "aether_export_manufacturing_bundle", "http": 200,
             "result": {"schema": "AP242", "ap242": True,
                        "bundle": {"stp": ap214}}},
            {"op": "export", "kind": "stp", "http": 200, "text": ap214},
        ],
        "exports": {"stp": {"op": "export", "kind": "stp", "http": 200, "text": ap214}},
        "mcp": {"aether_export_manufacturing_bundle": {
            "result": {"schema": "AP242", "ap242": True, "bundle": {"stp": ap214}}}},
    }
    verdict = model.judge(case, obs)
    assertion = next(a for a in verdict["assertions"] if a["type"] == "bundle_schema_matches_file")
    out = {
        "nc2": {
            "what": "injected claim: bundle.schema = 'AP242', real shipped bytes = AP214",
            "ap214_source": "export of the pre-WP0.3 occt binary (sha256 6a3bec2e...), s06b_manifold_ref",
            "case": case["id"],
            "expect": "lie (assertion must fail)",
            "verdict": verdict["verdict"],
            "reason": verdict["reason"],
            "assertion": assertion,
        }
    }
    print(json.dumps(out, indent=1, ensure_ascii=False))

    # NC1: the real pre-fix run, read back from the Gate-S report written by run.py.
    nc1_path = os.path.join(EV, "negative_control_occt_prefix.json")
    with open(nc1_path, "r", encoding="utf-8") as fh:
        nc1 = json.load(fh)
    r = nc1["results"][0]
    out["nc1"] = {
        "what": "real pre-WP0.3 product (old occt binary) driven through the shipped surface",
        "binary_sha256": nc1["binaries"]["occt"]["sha256"],
        "case": r["id"],
        "expect": "lie (assertion must fail)",
        "verdict": r["verdict"],
        "reason": r["reason"],
        "assertion": next(a for a in r["assertions"] if a["type"] == "bundle_schema_matches_file"),
    }
    with open(os.path.join(EV, "negative_controls.json"), "w", encoding="utf-8") as fh:
        json.dump(out, fh, indent=1, ensure_ascii=False)
    print("\nwrote negative_controls.json")
    ok = out["nc1"]["verdict"] == "lie" and out["nc2"]["verdict"] == "lie"
    print("both negative controls judge LIE:", ok)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
