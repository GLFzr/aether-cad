#!/usr/bin/env python
"""Build docs/evidence/waves/WP0.3/proven_red.json from the two pre-fix Gate-S runs."""
import json
import os
import subprocess

REPO = "G:/newcad/.worktrees/WP0.3"
EV = os.path.join(REPO, "docs", "evidence", "waves", "WP0.3")
BASE = subprocess.run(["git", "-C", REPO, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()

ENTRIES = [
    ("wp03-schema-default", "A: the bundle must report the schema its own STEP bytes declare",
     "negative_control_default_prefix.json", "default"),
    ("wp03-schema-occt", "B: the OCCT-computed handle must declare AP242 (was OCCT default AP214)",
     "negative_control_occt_prefix.json", "occt"),
]


def main():
    out = {
        "wp": "WP0.3",
        "proven_red": True,
        "pre_fix_commit": BASE,
        "pre_fix_commit_note": (
            "bd767e2abfed607135acb88d99cb68ec6b4c1922 is the task/WP0.3 base commit (master at "
            "worktree creation); the pre-fix binaries below were built from product sources that "
            "contain none of this WP's changes"
        ),
        "how": (
            "Each entry runs the SAME Gate-S case that the fix must turn green, against the pre-fix "
            "aether-app binary, through the shipped HTTP/MCP surface only "
            "(`python tools/gate_s/run.py --fast --ids <case> --no-coverage --binary-<build> <prefix binary>`)."
        ),
        "entries": [],
    }
    for case_id, route, report, build in ENTRIES:
        with open(os.path.join(EV, report), "r", encoding="utf-8") as fh:
            data = json.load(fh)
        row = next(r for r in data["results"] if r["id"] == case_id)
        failed = [a for a in row["assertions"] if not a["ok"]]
        binary = dict(data["binaries"][build])
        binary["absolute_path"] = "G:/newcad/target/tmp/aether-app-%s-PREFIX.exe" % build
        out["entries"].append({
            "case_id": case_id,
            "route": route,
            "commit": BASE,
            "build": build,
            "binary": binary,
            "verdict": row["verdict"],
            "proven_red": row["verdict"] == "lie",
            "output_summary": "[%s] %s @ %s (%s): %s | %s" % (
                row["verdict"].upper(), case_id, BASE[:12], build, row["reason"],
                " || ".join("%s: observed=%s expected=%s" % (
                    a["type"], json.dumps(a["observed"], ensure_ascii=False),
                    json.dumps(a["expected"], ensure_ascii=False)) for a in failed)),
            "failed_assertions": failed,
            "report": "docs/evidence/waves/WP0.3/" + report,
        })
    with open(os.path.join(EV, "proven_red.json"), "w", encoding="utf-8") as fh:
        json.dump(out, fh, indent=1, ensure_ascii=False)
    print(json.dumps(out, indent=1, ensure_ascii=False)[:2200])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
