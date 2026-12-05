#!/usr/bin/env python
"""Negative controls for the docs consistency gate (WP-S13).

Every control is a *must-catch* scenario: the gate is deliberately fed a
corrupted copy of the documents and has to fail.  Nothing outside memory is
modified.

Usage:
    python tools/docs_gate/selftest.py
Exit code 0 = all negative controls caught the defect.
"""

from __future__ import annotations

import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import blocks as blocks_mod          # noqa: E402
import check as check_mod            # noqa: E402
import evidence as evidence_mod      # noqa: E402


def _synced_docs(ev):
    """Documents with every AUTO block rewritten from evidence (in memory)."""
    docs = blocks_mod.read_all_docs()
    synced = {}
    for rel, text in docs.items():
        found = blocks_mod.parse_blocks(text, rel)
        specs = {block_id: blocks_mod.BLOCKS[block_id] for block_id in found}
        rendered = blocks_mod.render_blocks(specs, ev.facts)
        synced[rel] = blocks_mod.apply_rendered(text, found, rendered)
    return synced, docs


def _first_block(docs):
    for rel, text in docs.items():
        found = blocks_mod.parse_blocks(text, rel)
        if found:
            block_id = sorted(found)[0]
            return rel, block_id, found[block_id]
    raise AssertionError("没有找到任何 AUTO 数字块")


def _mutate_digit(text):
    """Change the first ASCII digit run in `text` to a different value."""
    for match in re.finditer(r"\d+", text):
        old = match.group(0)
        new_digit = str((int(old[-1]) + 1) % 10)
        new = old[:-1] + new_digit
        return text[: match.start()] + new + text[match.end():]
    return text + "9"


def main():
    evidence_mod.force_utf8_stdout()
    ev = evidence_mod.collect()
    failures = []

    def report(name, ok, detail=""):
        tag = "PASS" if ok else "FAIL"
        print(f"[{tag}] 负向对照：{name}" + (f" — {detail}" if detail else ""))
        if not ok:
            failures.append(name)

    if ev.errors:
        for error in ev.errors:
            print(f"[FAIL] 证据加载: {error}")
        return 1

    synced, _original = _synced_docs(ev)
    checks, _rendered, _warnings, errors = check_mod.evaluate(ev=ev, docs=synced)
    baseline_ok = not errors and all(check.ok for check in checks)
    report("同步后的文档应通过（基线）", baseline_ok,
           "未被误报" if baseline_ok else "同步文档被判 FAIL，门禁过严")

    # 1. Mutated number in a block must be caught.
    rel, block_id, block = _first_block(synced)
    mutated = _mutate_digit(block.content)
    corrupted = dict(synced)
    corrupted[rel] = synced[rel].replace(block.content, mutated, 1)
    checks, _rendered, _warnings, errors = check_mod.evaluate(ev=ev, docs=corrupted)
    caught = [check for check in checks if not check.ok]
    block_caught = any(check.name.startswith("AUTO:") and not check.ok for check in caught)
    report("改坏一个数字", bool(caught) and block_caught and baseline_ok,
           f"被 {caught[0].name} 捕获" if caught else "改坏数字后仍 PASS（门禁失效）")

    # 2. Missing required block must be caught.
    corrupted = dict(synced)
    removed_text = re.sub(
        r"<!--\s*AUTO:" + re.escape(block_id) + r"\s*-->.*?<!--\s*/AUTO:" + re.escape(block_id) + r"\s*-->",
        "",
        corrupted[rel],
        flags=re.DOTALL,
    )
    corrupted[rel] = removed_text
    checks, _rendered, _warnings, _errors = check_mod.evaluate(ev=ev, docs=corrupted)
    caught = [check for check in checks if not check.ok]
    report("删除必需数字块", bool(caught),
           f"被 {caught[0].name} 捕获" if caught else "删块后仍 PASS（门禁失效）")

    # 3. Unbalanced marker must be caught.
    try:
        blocks_mod.parse_blocks(
            "<!-- AUTO:test-counts -->没有结束标记", "selftest.md"
        )
        report("标记不配对", False, "解析器未报错")
    except blocks_mod.BlockError as exc:
        report("标记不配对", True, str(exc))

    # 4. Unknown block id must be caught.
    try:
        blocks_mod.parse_blocks(
            "<!-- AUTO:not-registered -->x<!-- /AUTO:not-registered -->", "selftest.md"
        )
        report("未注册数字块 ID", False, "解析器未报错")
    except blocks_mod.BlockError as exc:
        report("未注册数字块 ID", True, str(exc))

    # 5. Duplicate block id must be caught.
    try:
        blocks_mod.parse_blocks(
            "<!-- AUTO:test-counts -->a<!-- /AUTO:test-counts -->"
            "<!-- AUTO:test-counts -->b<!-- /AUTO:test-counts -->",
            "selftest.md",
        )
        report("重复数字块 ID", False, "解析器未报错")
    except blocks_mod.BlockError as exc:
        report("重复数字块 ID", True, str(exc))

    # 6. Banned stale literal must be caught.
    corrupted = dict(synced)
    corrupted["README.md"] = corrupted["README.md"] + "\nold claim: 75 / 82 parts\n"
    checks, _rendered, _warnings, _errors = check_mod.evaluate(ev=ev, docs=corrupted)
    caught = [check for check in checks if not check.ok]
    report("重新写回旧的 75 / 82 自述", bool(caught),
           f"被 {caught[0].name} 捕获" if caught else "旧自述回归后仍 PASS（门禁失效）")

    print("=" * 78)
    if failures:
        print(f"RESULT: FAIL — {len(failures)} 个负向对照未被捕获: {', '.join(failures)}")
        return 1
    print("RESULT: PASS — 全部负向对照均被门禁捕获（6 项）")
    return 0


if __name__ == "__main__":
    sys.exit(main())
