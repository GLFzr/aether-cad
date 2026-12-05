"""Auto-generated documentation number blocks (WP-S13).

A block is the text between

    <!-- AUTO:<block-id> -->
    ...generated text...
    <!-- /AUTO:<block-id> -->

The text is **rendered from evidence** (see `evidence.py`); nobody writes the
numbers by hand.  `gen.py` writes the rendered text into the documents and
`check.py` fails when the text in a document differs from the rendered text.

Two marker styles are supported:
  * inline  -- both markers on the same line (used inside README's bullet);
  * block   -- markers on their own lines (multi-line text).
"""

from __future__ import annotations

import os
import re

from evidence import REPO_ROOT

DOC_FILES = ("README.md", "docs/CAPABILITY_SCOPE.md")

# Files whose *current* self-description numbers must stay auto-generated.
SELF_DESCRIPTION_FILES = ("README.md", "docs/CAPABILITY_SCOPE.md")

# Literals that used to be hand-written self-descriptions and are now either
# unverifiable or contradicted by measurements.  They must not come back.
BANNED_LITERALS = {
    "README.md": (
        "75 / 82",        # Gate-S C-AUDIT-D03-readme: assembly ratio is not a capability stat
        "75/82",
        "175 Rust",       # stale pre-Phase-15A test count
        "58 frontend",    # no committed frontend-test ledger
        "51 Python",      # no committed python-test ledger
        "57 / 25",        # stale intermediate representation split
    ),
    "docs/CAPABILITY_SCOPE.md": (
        "241 passed",
        "188 passed",
    ),
}

_BLOCK_RE = (
    r"(?P<start><!--\s*AUTO:(?P<id>[a-z0-9][a-z0-9-]*)\s*-->)"
    r"(?P<content>.*?)"
    r"(?P<end><!--\s*/AUTO:(?P=id)\s*-->)"
)
_ANY_MARK_RE = re.compile(r"<!--\s*/?AUTO:([a-z0-9][a-z0-9-]*)\s*-->")


class BlockSpec:
    def __init__(self, block_id, style, render):
        self.id = block_id
        self.style = style  # "inline" | "block"
        self.render = render


def _ratio(value):
    return f"{float(value):.4f}"


def _test_counts(facts):
    f = facts["test-counts"]
    lines = [
        "**测试数量（自动生成，禁止手改；生成器 `tools/docs_gate/gen.py`，校验器 `tools/docs_gate/check.py`）**",
        "",
        f"- 冻结基线（W0 台账，`{f['w0_commit']}`）：默认构建 **{f['w0_default']}** / OCCT 构建 **{f['w0_occt']}**",
    ]
    w1 = (
        f"- 最近门禁台账（W1，`{f['w1_commit']}`）" if f["w1_commit"]
        else "- 最近门禁台账（W1）"
    )
    lines.append(f"{w1}：默认构建 **{f['w1_default']}** / OCCT 构建 **{f['w1_occt']}**")
    lines.append(
        f"- 相对冻结基线：测试名缺失 **{f['missing_default']}** / **{f['missing_occt']}**，"
        f"新增 **+{f['new_default']}** / **+{f['new_occt']}**"
    )
    lines.append(
        "- 数据源：`docs/evidence/waves/W0/test_names_{default,occt}.txt`、"
        "`docs/evidence/waves/W1/test_names_{default,occt}.now`、`docs/evidence/waves/LEAD_LEDGER.md`"
    )
    return "\n".join(lines)


def _test_counts_inline(facts):
    f = facts["test-counts"]
    ledger = f"W1 台账 `{f['w1_commit']}`" if f["w1_commit"] else "W1 台账"
    return (
        f"默认构建 **{f['w1_default']}** / OCCT 构建 **{f['w1_occt']}** Rust 测试"
        f"（{ledger}；冻结基线 {f['w0_default']} / {f['w0_occt']}，"
        f"测试名缺失 {f['missing_default']} / {f['missing_occt']}）"
    )


def _gate_block(facts, key, title):
    f = facts[key]
    lines = [
        f"**{title}（自动生成，禁止手改；数据源 `{f['source']}`）**",
        "",
        f"- {f['mode']} 档、**{f['cases_total']}** 条用例、被测源码 `{f['commit']}`"
        f"（`{f['generated_at']}`）",
        f"- pass **{f['pass']}** / refused **{f['refused']}** / "
        f"lie **{f['lie']}**（其中 S 类 **{f['lie_count_s']}**）/ unknown **{f['unknown']}**",
        f"- fixed_ratio **{_ratio(f['fixed_ratio'])}**、resolved_ratio **{_ratio(f['resolved_ratio'])}**",
    ]
    return "\n".join(lines)


BLOCKS = {
    "test-counts": BlockSpec("test-counts", "block", _test_counts),
    "test-counts-inline": BlockSpec("test-counts-inline", "inline", _test_counts_inline),
    "gate-s-baseline": BlockSpec(
        "gate-s-baseline", "block",
        lambda facts: _gate_block(facts, "gate-s-baseline", "Gate-S 验收基线（fast）"),
    ),
    "gate-s-full": BlockSpec(
        "gate-s-full", "block",
        lambda facts: _gate_block(facts, "gate-s-full", "Gate-S 验收基线（full）"),
    ),
    "gate-s-w1": BlockSpec(
        "gate-s-w1", "block",
        lambda facts: _gate_block(facts, "gate-s-w1", "Gate-S W1 实测（fast）"),
    ),
}

# Blocks that every listed document must contain.
REQUIRED_BLOCKS = {
    "README.md": ("test-counts-inline",),
    "docs/CAPABILITY_SCOPE.md": (
        "test-counts",
        "gate-s-baseline",
        "gate-s-w1",
        "gate-s-full",
    ),
}


class BlockError(Exception):
    pass


class FoundBlock:
    def __init__(self, block_id, start, end, content, start_marker, end_marker):
        self.id = block_id
        self.start = start   # index of "<!-- AUTO:..." start
        self.end = end       # index just after "<!-- /AUTO:... -->"
        self.content = content
        self.start_marker = start_marker
        self.end_marker = end_marker


def parse_blocks(text, where):
    """Return {block_id: FoundBlock} for one document, or raise BlockError."""
    blocks = {}
    all_markers = list(_ANY_MARK_RE.finditer(text))
    span = 0
    for match in re.finditer(_BLOCK_RE, text, re.DOTALL):
        block_id = match.group("id")
        if block_id not in BLOCKS:
            raise BlockError(f"{where}: 未知数字块 <!-- AUTO:{block_id} -->（未在 blocks.py 注册）")
        if block_id in blocks:
            raise BlockError(f"{where}: 数字块 <!-- AUTO:{block_id} --> 重复出现")
        blocks[block_id] = FoundBlock(
            block_id,
            match.start(),
            match.end(),
            match.group("content"),
            match.group("start"),
            match.group("end"),
        )
        span += 2
    if len(all_markers) != span:
        raise BlockError(
            f"{where}: AUTO 标记不配对（找到 {len(all_markers)} 个标记，"
            f"仅 {span // 2} 个完整块）——不允许只有开始或只有结束标记"
        )
    return blocks


def apply_rendered(text, found, rendered):
    """Return `text` with every block's content replaced (markers preserved).

    The document's own newline convention is preserved: a CRLF document gets
    CRLF inside the generated blocks, an LF document stays LF-only.
    """
    newline = "\r\n" if "\r\n" in text else "\n"
    for block in sorted(found.values(), key=lambda item: item.start, reverse=True):
        spec = BLOCKS[block.id]
        replacement = rendered[block.id]
        if spec.style == "block":
            replacement = newline + replacement.replace("\n", newline) + newline
        text = (
            text[: block.start]
            + block.start_marker
            + replacement
            + block.end_marker
            + text[block.end :]
        )
    return text


def render_blocks(specs, facts):
    """Render {block_id: text} for the given specs using evidence facts."""
    rendered = {}
    for block_id, spec in specs.items():
        try:
            rendered[block_id] = spec.render(facts)
        except KeyError as exc:
            raise BlockError(f"数字块 {block_id} 渲染失败：证据缺少 {exc}") from exc
    return rendered


def read_doc(rel):
    path = os.path.join(REPO_ROOT, rel)
    with open(path, "r", encoding="utf-8", newline="") as fh:
        return fh.read()


def read_all_docs(doc_files=DOC_FILES):
    return {rel: read_doc(rel) for rel in doc_files}


def write_doc(rel, text):
    path = os.path.join(REPO_ROOT, rel)
    with open(path, "w", encoding="utf-8", newline="") as fh:
        fh.write(text)


def compare_block(block, spec, rendered_text):
    """Return None when equal, else a diff description string."""
    actual = block.content.strip()
    expected = rendered_text.strip()
    if actual == expected:
        return None
    return diff_text(expected, actual)


def diff_text(expected, actual):
    expected_lines = expected.splitlines()
    actual_lines = actual.splitlines()
    diffs = []
    for index in range(max(len(expected_lines), len(actual_lines))):
        expected_line = expected_lines[index] if index < len(expected_lines) else "<缺失>"
        actual_line = actual_lines[index] if index < len(actual_lines) else "<缺失>"
        if expected_line != actual_line:
            diffs.append(f"    line {index + 1}:")
            diffs.append(f"      期望(实测): {expected_line}")
            diffs.append(f"      文档(现状): {actual_line}")
    return "\n".join(diffs)


# -- Gate-S `repo_check` mirror ------------------------------------------------
# tools/gate_s/cases/*.json contains `kind == "repo"` cases whose oracle is a
# property of shipped documentation.  check.py mirrors those document-targeted
# assertions statically so the docs gate tracks the Lead's acceptance
# instrument instead of inventing its own rules.
def collect_repo_checks(cases_dir=None):
    """Return [(case_id, oracle, check_dict, path)] for doc-targeted repo checks."""
    if cases_dir is None:
        cases_dir = os.path.join(REPO_ROOT, "tools", "gate_s", "cases")
    import glob
    import json

    results = []
    if not os.path.isdir(cases_dir):
        return results
    for case_path in sorted(glob.glob(os.path.join(cases_dir, "*.json"))):
        with open(case_path, "r", encoding="utf-8") as fh:
            payload = json.load(fh)
        cases = payload["cases"] if isinstance(payload, dict) and "cases" in payload else payload
        for case in cases:
            checks = (case.get("expect") or {}).get("repo_check") or []
            for check in checks:
                path = str(check.get("path", ""))
                # Only documentation targets belong to this gate.
                if not (path == "README.md" or path.startswith("docs/")) or not path.endswith(".md"):
                    continue
                results.append((case.get("id", "?"), case.get("oracle", ""), check, path))
    return results


def evaluate_repo_check(check):
    """Return (ok, detail) for one repo_check dictionary."""
    from pathlib import Path

    kind = check.get("check")
    path = os.path.join(REPO_ROOT, check["path"])
    file_path = Path(path)
    if kind == "exists":
        ok = file_path.is_file()
        return ok, f"{check['path']} exists={ok}"
    if not file_path.is_file():
        return False, f"{check['path']} 不存在"
    text = file_path.read_text(encoding="utf-8")
    target = check.get("text", "")
    if kind == "contains":
        ok = target in text
        return ok, f"{check['path']} contains {target!r} -> {ok}"
    if kind == "not_contains":
        ok = target not in text
        return ok, f"{check['path']} not_contains {target!r} -> {ok}"
    return False, f"{check['path']} 未知 repo_check 类型 {kind!r}"
