#!/usr/bin/env python
"""docs_consistency_gate -- WP-S13 documentation self-report gate.

Checks, in one run:
  1. every `<!-- AUTO:<id> -->` block equals the text rendered from the
     committed measurement artifacts (no hand-written numbers);
  2. every required AUTO block is present;
  3. the doc-targeted Gate-S `repo_check` assertions
     (`tools/gate_s/cases/*.json`) hold statically;
  4. known stale/unverifiable self-report literals are gone.

Usage:
    python tools/docs_gate/check.py             # PASS/FAIL + diff detail
    python tools/docs_gate/check.py --json out.json
    python tools/docs_gate/check.py --show      # print rendered blocks
Exit code 0 = PASS, 1 = FAIL, 2 = malformed invocation.
"""

from __future__ import annotations

import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import blocks as blocks_mod          # noqa: E402
import evidence as evidence_mod      # noqa: E402


class Check:
    def __init__(self, name, ok, detail=""):
        self.name = name
        self.ok = ok
        self.detail = detail


def _evidence_summary(facts):
    lines = []
    try:
        f = facts["test-counts"]
        lines.append(
            f"测试台账：W0 冻结 {f['w0_default']}/{f['w0_occt']}（{f['w0_commit']}），"
            f"W1 {f['w1_default']}/{f['w1_occt']}（{f['w1_commit'] or '?'}），"
            f"缺失 {f['missing_default']}/{f['missing_occt']}，新增 +{f['new_default']}/+{f['new_occt']}"
        )
    except KeyError:
        pass
    for block_id, label in (
        ("gate-s-baseline", "Gate-S baseline"),
        ("gate-s-full", "Gate-S full"),
        ("gate-s-w1", "Gate-S W1"),
    ):
        f = facts.get(block_id)
        if not f:
            continue
        lines.append(
            f"{label}（{f['mode']}，{f['cases_total']} 用例，{f['commit']}）："
            f"pass={f['pass']} refused={f['refused']} lie={f['lie']}（S={f['lie_count_s']}）"
            f" unknown={f['unknown']} resolved_ratio={f['resolved_ratio']:.4f}"
        )
    return lines


def evaluate(ev=None, docs=None):
    """Run every check.  Returns (checks, rendered, warnings, errors)."""
    checks = []
    warnings = []
    errors = []
    rendered = {}

    if ev is None:
        ev = evidence_mod.collect()
    warnings.extend(ev.warnings)
    errors.extend(ev.errors)

    if docs is None:
        try:
            docs = blocks_mod.read_all_docs()
        except OSError as exc:
            errors.append(f"读取文档失败: {exc}")
            docs = {}

    # -- parse markers / required blocks ----------------------------------
    parsed = {}
    for rel, text in docs.items():
        try:
            parsed[rel] = blocks_mod.parse_blocks(text, rel)
        except blocks_mod.BlockError as exc:
            checks.append(Check("AUTO 标记结构", False, str(exc)))
            parsed[rel] = {}
    for rel, required in blocks_mod.REQUIRED_BLOCKS.items():
        found = parsed.get(rel, {})
        missing = [bid for bid in required if bid not in found]
        checks.append(
            Check(
                f"必需数字块 @ {rel}",
                not missing,
                "缺少 " + ", ".join(missing) if missing else "全部存在: " + ", ".join(required),
            )
        )

    # -- render from evidence and compare ---------------------------------
    if not ev.errors:
        for rel, found in parsed.items():
            specs = {bid: blocks_mod.BLOCKS[bid] for bid in found}
            try:
                rendered.update(blocks_mod.render_blocks(specs, ev.facts))
            except blocks_mod.BlockError as exc:
                checks.append(Check("数字块渲染", False, str(exc)))
                continue
            for block_id, block in found.items():
                diff = blocks_mod.compare_block(
                    block, specs[block_id], rendered[block_id]
                )
                checks.append(
                    Check(
                        f"AUTO:{block_id} @ {rel}",
                        diff is None,
                        "与实测渲染一致" if diff is None else "内容与实测渲染不一致:\n" + diff,
                    )
                )
    else:
        checks.append(Check("证据加载", False, "证据有致命错误，数字块未渲染"))

    # -- Gate-S repo_check mirror -----------------------------------------
    try:
        repo_checks = blocks_mod.collect_repo_checks()
        if not repo_checks:
            checks.append(Check("Gate-S repo_check 镜像", False, "未找到任何文档类 repo_check 用例"))
        for case_id, _oracle, check, _path in repo_checks:
            ok, detail = blocks_mod.evaluate_repo_check(check)
            checks.append(Check(f"gate_s {case_id} [repo_check]", ok, detail))
    except (OSError, ValueError, KeyError) as exc:
        checks.append(Check("Gate-S repo_check 镜像", False, f"读取用例失败: {exc}"))

    # -- banned stale literals --------------------------------------------
    for rel in blocks_mod.SELF_DESCRIPTION_FILES:
        text = docs.get(rel)
        if text is None:
            continue
        for literal in blocks_mod.BANNED_LITERALS.get(rel, ()):
            hits = text.count(literal)
            checks.append(
                Check(
                    f"禁用旧自述 {literal!r} @ {rel}",
                    hits == 0,
                    "未出现" if hits == 0 else f"仍出现 {hits} 次（应改为自动生成块或删除）",
                )
            )

    return checks, rendered, warnings, errors


def _print_report(result, facts, show_blocks=False, out=sys.stdout):
    checks, rendered, warnings, errors = result
    ok = all(check.ok for check in checks) and not errors

    print("docs_consistency_gate (WP-S13) — 文档自述数字校验", file=out)
    print("=" * 78, file=out)
    print(f"证据源：{len(facts.get('_sources', []))} 个文件（sha256 见 --json）", file=out)
    for line in _evidence_summary(facts):
        print("  实测：" + line, file=out)

    if show_blocks:
        print("-" * 78, file=out)
        for block_id in sorted(rendered):
            print(f"[render] {block_id}", file=out)
            print(rendered[block_id], file=out)

    print("-" * 78, file=out)
    for check in checks:
        mark = "PASS" if check.ok else "FAIL"
        print(f"[{mark}] {check.name}", file=out)
        if check.detail:
            for line in str(check.detail).splitlines():
                print(f"       {line}", file=out)

    if warnings:
        print("-" * 78, file=out)
        for warning in warnings:
            print(f"[WARN] {warning}", file=out)

    if errors:
        print("-" * 78, file=out)
        for error in errors:
            print(f"[ERROR] {error}", file=out)

    blocks_total = len(rendered)
    blocks_ok = sum(1 for c in checks if c.name.startswith("AUTO:") and c.ok)
    repo_total = sum(1 for c in checks if "[repo_check]" in c.name)
    repo_ok = sum(1 for c in checks if "[repo_check]" in c.name and c.ok)
    banned_total = sum(1 for c in checks if c.name.startswith("禁用旧自述"))
    banned_bad = sum(1 for c in checks if c.name.startswith("禁用旧自述") and not c.ok)
    print("=" * 78, file=out)
    if ok:
        print(
            f"RESULT: PASS — 数字块 {blocks_ok}/{blocks_total} 一致，"
            f"repo_check {repo_ok}/{repo_total} 通过，禁用旧自述 {banned_total - banned_bad}/{banned_total} 干净",
            file=out,
        )
    else:
        failed = [check.name for check in checks if not check.ok]
        print(f"RESULT: FAIL — {len(failed)} 项不通过: {', '.join(failed)}", file=out)
        for error in errors:
            print(f"        ERROR: {error}", file=out)
    return ok


def main(argv=None):
    evidence_mod.force_utf8_stdout()
    parser = argparse.ArgumentParser(description="WP-S13 docs consistency gate")
    parser.add_argument("--json", metavar="PATH", help="把事实/证据/检查结果写成 JSON")
    parser.add_argument("--show", action="store_true", help="打印由实测渲染出的每个数字块")
    args = parser.parse_args(argv)

    ev = evidence_mod.collect()
    facts = dict(ev.facts)
    facts["_sources"] = ev.sources
    result = evaluate(ev=ev)
    ok = _print_report(result, facts, show_blocks=args.show)

    if args.json:
        payload = {
            "tool": "docs_gate",
            "schema_version": 1,
            "ok": ok,
            "facts": ev.facts,
            "sources": ev.sources,
            "checks": [{"name": c.name, "ok": c.ok, "detail": c.detail} for c in result[0]],
            "warnings": result[2],
            "errors": result[3],
        }
        with open(args.json, "w", encoding="utf-8") as fh:
            json.dump(payload, fh, ensure_ascii=False, indent=2)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
