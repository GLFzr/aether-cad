#!/usr/bin/env python
"""Gate-S coverage self-check.

Denominator (written to coverage.json so nobody has to guess):
  * `register.json` holds 72 rows: 63 `status_now == "open"` + 9 `fixed_in_15A`.
  * M1 ("问题消解率") is scored on the 63 open rows: every open row must be
    referenced by >= 1 Gate-S case.  The 9 fixed rows are excluded from the
    denominator (they can no longer be "not covered"), but any row that is
    referenced is counted separately.
  * a case "references" a register row when its `register_ids` array contains
    the row id, regardless of the case's verdict.

Usage:
  python tools/gate_s/coverage.py [--json out.json]
"""
import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import model  # noqa: E402

REPO = os.path.dirname(os.path.dirname(HERE))
REGISTER = os.path.join(REPO, "docs", "evidence", "plan_audit", "register.json")
CASES_DIR = os.path.join(HERE, "cases")
DEFAULT_OUT = os.path.join(REPO, "docs", "evidence", "gate_s", "coverage.json")


def _load_register(repo):
    path = REGISTER if repo == REPO else os.path.join(
        repo, "docs", "evidence", "plan_audit", "register.json")
    with open(path, "r", encoding="utf-8") as fh:
        return json.load(fh)


def register_coverage_from_results(results):
    """Per-build register coverage measured by *executed* case results.

    WP-X1 / D-039/D-034: the product-default build must have real execution
    evidence per register, not just a static reference from a case that only
    runs on the analytic build.  Results are grouped by build family so the
    legacy `occt` label is folded into the shipped `default` build.  The union
    over all builds is reported separately so nobody adds the columns together.
    """
    register = _load_register(REPO)
    open_ids = {row["id"] for row in register if row.get("status_now") == "open"}
    per_build = {}
    for record in results:
        family = model.build_family(record.get("build"))
        block = per_build.setdefault(family, {"results": 0, "open": set(),
                                              "lie": 0, "s_lie": 0})
        block["results"] += 1
        if record.get("verdict") == "lie":
            block["lie"] += 1
            if record.get("class") == "S":
                block["s_lie"] += 1
        block["open"] |= {rid for rid in record.get("register_ids") or [] if rid in open_ids}
    union = set().union(*(block["open"] for block in per_build.values())) if per_build else set()
    out = {
        "denominator": "register.json rows with status_now == 'open'",
        "open_register_total": len(open_ids),
        "per_build": {},
        "union_covered_open": len(union),
        "union_coverage_ratio": (round(len(union) / len(open_ids), 6) if open_ids else None),
        "build_family_rule": "occt (legacy label) folds into default: same shipped binary (D-032)",
    }
    for family in sorted(per_build):
        block = per_build[family]
        out["per_build"][family] = {
            "results": block["results"],
            "covered_open": len(block["open"]),
            "coverage_ratio": (round(len(block["open"]) / len(open_ids), 6)
                               if open_ids else None),
            "covered_open_ids": sorted(block["open"]),
            "lie": block["lie"],
            "s_lie": block["s_lie"],
        }
    return out


def build_coverage(repo, cases_dir):
    register = _load_register(repo)
    cases = model.load_cases(cases_dir)
    referenced = {}
    fast_refs = {}
    full_refs = {}
    planned_refs = {}
    for case in cases:
        for rid in case.get("register_ids") or []:
            referenced.setdefault(rid, []).append(case["id"])
            if case.get("mode") == "fast":
                fast_refs.setdefault(rid, []).append(case["id"])
            else:
                full_refs.setdefault(rid, []).append(case["id"])
            for build in model.case_builds(case):
                planned_refs.setdefault(model.build_family(build), set()).add(rid)
    by_status = {"open": [], "fixed_in_15A": [], "other": []}
    for row in register:
        status = row.get("status_now", "other")
        bucket = status if status in by_status else "other"
        by_status[bucket].append(row["id"])
    open_rows = [row for row in register if row.get("status_now") == "open"]
    covered = [row for row in open_rows if row["id"] in referenced]
    uncovered = [row for row in open_rows if row["id"] not in referenced]
    fixed = [row for row in register if row.get("status_now") == "fixed_in_15A"]
    fixed_covered = [row for row in fixed if row["id"] in referenced]
    unknown_refs = sorted(set(referenced) - {row["id"] for row in register})
    by_class = {}
    for row in register:
        cls = row.get("class", "?")
        by_class.setdefault(cls, {"total": 0, "open": 0, "covered_open": 0})
        by_class[cls]["total"] += 1
        if row.get("status_now") == "open":
            by_class[cls]["open"] += 1
            if row["id"] in referenced:
                by_class[cls]["covered_open"] += 1
    case_corpus = {}
    for case in cases:
        key = case.get("corpus", "?")
        case_corpus[key] = case_corpus.get(key, 0) + 1
    assertion_types = sorted({t for case in cases for t in model.assertion_types_in(case.get("expect") or {})})
    open_ids = {row["id"] for row in open_rows}
    per_build_static = {}
    for family in sorted(planned_refs):
        covered_by_build = planned_refs[family] & open_ids
        per_build_static[family] = {
            "covered_open": len(covered_by_build),
            "covered_open_ids": sorted(covered_by_build),
            "note": "static reference: registers named by >= 1 case whose expanded build "
                    "list (build + also_builds) includes this build family; this is the "
                    "planned coverage, run.py reports the executed coverage",
        }
    result = {
        "denominator": {
            "register_total": len(register),
            "open_registers": len(open_rows),
            "fixed_in_15A_excluded": len(fixed),
            "rule": "M1 denominator = every register.json row with status_now == 'open'; "
                    "each must be referenced by >= 1 Gate-S case (fixed_in_15A excluded)",
        },
        "open_register_total": len(open_rows),
        "covered_open": len(covered),
        "uncovered_open": len(uncovered),
        "coverage_ratio_open": round(len(covered) / len(open_rows), 6) if open_rows else None,
        "covered_open_ids": [row["id"] for row in covered],
        "uncovered": [
            {"id": row["id"], "class": row.get("class"), "sev": row.get("sev"),
             "title": row.get("title"),
             "reason": "no case in tools/gate_s/cases references this id; add one before "
                       "claiming M1 coverage"}
            for row in uncovered
        ],
        "fixed_in_15A_referenced": [row["id"] for row in fixed_covered],
        "fixed_in_15A_total": len(fixed),
        "unknown_register_refs": unknown_refs,
        "mode_aware_coverage": {
            "note": "v2 (REVIEW §④-8): the aggregate 63/63 above is *reference* "
                    "coverage only. Fast mode can only execute cases whose mode is "
                    "'fast'; this block reports how many open registers are referenced "
                    "by at least one fast case, so id-only coverage of full-only cases "
                    "cannot be mistaken for fast executable coverage.",
            "covered_open_fast": len([row for row in open_rows
                                      if row["id"] in fast_refs]),
            "covered_open_full": len([row for row in open_rows
                                      if row["id"] in full_refs]),
            "open_registers_full_only": sorted(
                [row["id"] for row in open_rows
                 if row["id"] in full_refs and row["id"] not in fast_refs]),
            "fast_referencing_cases": {rid: ids for rid, ids in sorted(fast_refs.items())},
        },
        "by_class": by_class,
        "per_build_static_coverage": per_build_static,
        "cases_total": len(cases),
        "cases_by_corpus": case_corpus,
        "cases_without_register_ids": [c["id"] for c in cases if not (c.get("register_ids") or [])],
        "assertion_types_referenced_by_cases": assertion_types,
        "assertion_types_missing": [t for t in model.ALL_ASSERTION_TYPES if t not in assertion_types],
    }
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description="Gate-S register coverage self-check")
    parser.add_argument("--json", default=DEFAULT_OUT)
    parser.add_argument("--cases-dir", default=CASES_DIR)
    args = parser.parse_args(argv)
    coverage = build_coverage(REPO, args.cases_dir)
    path = args.json if os.path.isabs(args.json) else os.path.join(REPO, args.json)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(coverage, fh, indent=1, ensure_ascii=False)
    d = coverage["denominator"]
    print("register rows: %d (open %d / fixed_in_15A %d excluded)"
          % (d["register_total"], d["open_registers"], d["fixed_in_15A_excluded"]))
    print("open registers covered by >=1 case: %d / %d (%.1f%%)"
          % (coverage["covered_open"], coverage["open_register_total"],
             100.0 * coverage["coverage_ratio_open"] if coverage["coverage_ratio_open"] is not None else 0))
    if coverage["uncovered"]:
        print("UNCOVERED open registers:")
        for row in coverage["uncovered"]:
            print("  - %s %s" % (row["id"], row.get("title") or ""))
    if coverage["unknown_register_refs"]:
        print("cases reference unknown register ids: %s" % coverage["unknown_register_refs"])
    if coverage["assertion_types_missing"]:
        print("assertion types not referenced by any case: %s" % coverage["assertion_types_missing"])
    print("wrote %s" % os.path.relpath(path, REPO).replace("\\", "/"))
    return 0 if not coverage["uncovered"] else 1


if __name__ == "__main__":
    sys.exit(main())
