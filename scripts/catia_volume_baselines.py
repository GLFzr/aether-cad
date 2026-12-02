"""Build the 82-part CATIA volume baseline library from the three import reports (T10.2).

The three `scripts/catia_import_*.py` runs each write their own
`exports/<assembly>/catia_import_report.json`.  This script normalises those
three heterogeneous schemas into one flat, stable baseline file that the Rust
regression test (`crates/aether-app/tests/`) and the phase report both consume.

Baseline semantics
------------------
A baseline row records what CATIA actually measured for one part on one host at
one point in time, next to what the AETHER kernel computed.  It is a
**regression anchor**, not a quality claim: `volume_pass` only says that the two
numbers agreed within the tolerance that `catia_audit_common.evaluate_volume_gate`
selected for that part's representation type (0.5 % analytic, 1.0 % faceted /
freeform).

Usage
-----
    python scripts/catia_volume_baselines.py                     # write the fixture
    python scripts/catia_volume_baselines.py --out /tmp/base.json
    python scripts/catia_volume_baselines.py --allow-failures    # keep going, exit 0

Exit codes: 0 = every part passed its gate, 1 = at least one part failed or was
missing (the JSON is still written, with `run_complete` false), 2 = a report was
missing / unreadable.
"""

from __future__ import annotations

import argparse
import datetime as _dt
import hashlib
import json
import os
import sys
from typing import Any, Dict, Iterable, List, Optional

ASSEMBLIES = ("chassis", "turbofan", "porsche911")

# The three import scripts disagree on the list key and on how much part
# metadata they keep.  Everything downstream uses this normalised shape.
_LIST_KEYS = {
    "chassis": "parts",
    "turbofan": "parts",
    "porsche911": "catpart_imports",
}

DEFAULT_OUT = os.path.join(
    "crates", "aether-app", "tests", "fixtures", "catia_volume_baselines.json"
)

_EXPECTED_PARTS = {"chassis": 33, "turbofan": 26, "porsche911": 23}


def sha256_of_file(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _part_id(assembly: str, step_file: str) -> str:
    return f"{assembly}/{step_file}"


def normalise_part(assembly: str, raw: Dict[str, Any]) -> Dict[str, Any]:
    """Normalise one raw per-part record from any of the three scripts."""
    step_file = raw.get("step_file") or raw.get("part_file") or ""
    return {
        "part_id": _part_id(assembly, step_file),
        "assembly": assembly,
        "step_file": step_file,
        "part_number": raw.get("part_number"),
        "subsystem": raw.get("subsystem"),
        "status": raw.get("status", "UNKNOWN"),
        "step_repr_kind": raw.get("step_repr_kind", "UNKNOWN"),
        "is_freeform": bool(raw.get("is_freeform", False)),
        "catia_volume_mm3": raw.get("catia_volume_mm3"),
        "aether_volume_mm3": raw.get("aether_volume_mm3"),
        "volume_delta_pct": raw.get("volume_delta_pct"),
        "volume_tol_pct": raw.get("volume_tol_pct"),
        "volume_pass": bool(raw.get("volume_pass", False)),
        "import_ms": raw.get("import_ms", raw.get("elapsed_s")),
        "error": raw.get("error"),
    }


def load_assembly_report(repo_root: str, assembly: str) -> Dict[str, Any]:
    path = os.path.join(repo_root, "exports", assembly, "catia_import_report.json")
    if not os.path.isfile(path):
        raise FileNotFoundError(path)
    with open(path, "r", encoding="utf-8") as handle:
        report = json.load(handle)
    list_key = _LIST_KEYS[assembly]
    raw_parts = report.get(list_key)
    if not isinstance(raw_parts, list):
        raise ValueError(f"{path}: expected a '{list_key}' list")
    return {
        "path": path,
        "sha256": sha256_of_file(path),
        "report": report,
        "parts": [normalise_part(assembly, raw) for raw in raw_parts],
    }


def build_baselines(
    repo_root: str,
    generated_at: Optional[str] = None,
    catia_system_service: Optional[str] = None,
) -> Dict[str, Any]:
    """Assemble the normalised baseline document from the three reports."""
    assemblies: Dict[str, Any] = {}
    parts: List[Dict[str, Any]] = []
    for assembly in ASSEMBLIES:
        loaded = load_assembly_report(repo_root, assembly)
        report = loaded["report"]
        parts.extend(loaded["parts"])
        assemblies[assembly] = {
            "report_path": os.path.relpath(loaded["path"], repo_root).replace("\\", "/"),
            "report_sha256": loaded["sha256"],
            "part_count": len(loaded["parts"]),
            "solid_ok": report.get("unique_parts_solid_ok"),
            "volume_mismatch_count": report.get("volume_mismatch_count"),
            "max_volume_delta_pct": report.get("max_volume_delta_pct"),
            "exact_step_parts": report.get("exact_step_parts"),
            "faceted_step_parts": report.get("faceted_step_parts"),
            "catproduct_assembled": report.get("catproduct_assembled"),
            "catproduct_children": report.get("catproduct_children"),
            "unified_step_ok": report.get("unified_step_ok"),
            "unified_step_children": report.get("unified_step_children"),
            "assembled_count": report.get("assembled_count"),
            "failed_count": report.get("failed_count"),
        }

    parts.sort(key=lambda row: row["part_id"])
    failing = [row for row in parts if not row["volume_pass"]]
    missing = {a: _EXPECTED_PARTS[a] - assemblies[a]["part_count"] for a in ASSEMBLIES}
    missing = {a: n for a, n in missing.items() if n > 0}

    return {
        "schema_version": 1,
        "generated_at": generated_at or _dt.datetime.now().astimezone().isoformat(timespec="seconds"),
        "source": "CATIA V5 SPAWorkbench Volume, measured through scripts/catia_import_*.py",
        "tolerance_policy": {
            "analytic": "0.5% for MANIFOLD_SOLID_BREP without freeform (B_SPLINE) surfaces",
            "faceted_or_freeform": "1.0% for FACETED_BREP or any body carrying B_SPLINE surfaces",
            "note": "non-positive volumes never pass (see catia_audit_common.evaluate_volume_gate)",
        },
        "host": {
            "catia_system_service": catia_system_service,
            "platform": sys.platform,
        },
        "run_complete": not missing and not failing,
        "totals": {
            "part_count": len(parts),
            "expected_part_count": sum(_EXPECTED_PARTS.values()),
            "missing_by_assembly": missing,
            "volume_failures": len(failing),
            "exact_parts": sum(1 for row in parts if row["step_repr_kind"] == "MANIFOLD_SOLID_BREP"),
            "faceted_parts": sum(1 for row in parts if row["step_repr_kind"] == "FACETED_BREP"),
        },
        "assemblies": assemblies,
        "parts": parts,
    }


def main(argv: Optional[Iterable[str]] = None) -> int:
    repo_root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", default=repo_root, help="repository root (default: this repo)")
    parser.add_argument("--out", default=None, help=f"output path (default: {DEFAULT_OUT})")
    parser.add_argument(
        "--allow-failures",
        action="store_true",
        help="still exit 0 when parts fail their volume gate (the JSON records the truth either way)",
    )
    parser.add_argument("--catia-system-service", default=None, help="CATIA SystemService.Name probed by the caller")
    args = parser.parse_args(list(argv) if argv is not None else None)

    try:
        baselines = build_baselines(args.root, catia_system_service=args.catia_system_service)
    except (FileNotFoundError, ValueError) as exc:
        print(f"[baselines] ERROR: {exc}", file=sys.stderr)
        return 2

    out_path = args.out or os.path.join(args.root, DEFAULT_OUT)
    parent = os.path.dirname(out_path)
    if parent:
        os.makedirs(parent, exist_ok=True)
    tmp_path = out_path + ".tmp"
    with open(tmp_path, "w", encoding="utf-8") as handle:
        json.dump(baselines, handle, indent=2, ensure_ascii=False, sort_keys=False)
        handle.write("\n")
    os.replace(tmp_path, out_path)

    totals = baselines["totals"]
    print(
        f"[baselines] {totals['part_count']}/{totals['expected_part_count']} parts "
        f"({totals['exact_parts']} exact / {totals['faceted_parts']} faceted), "
        f"volume failures={totals['volume_failures']}, run_complete={baselines['run_complete']}"
    )
    for row in baselines["parts"]:
        if not row["volume_pass"]:
            print(
                f"  FAIL {row['part_id']}: catia={row['catia_volume_mm3']} "
                f"aether={row['aether_volume_mm3']} delta={row['volume_delta_pct']}% "
                f"(tol {row['volume_tol_pct']}%) status={row['status']}"
            )
    for assembly, missing in totals["missing_by_assembly"].items():
        print(f"  MISSING {assembly}: {missing} part(s) not present in the report")
    print(f"[baselines] written -> {out_path}")

    if not baselines["run_complete"] and not args.allow_failures:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
