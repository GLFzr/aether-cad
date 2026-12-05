"""Auto-generated documentation number blocks + doc guardrails (WP-S13).

A block is the text between

    <!-- AUTO:<block-id> -->
    ...generated text...
    <!-- /AUTO:<block-id> -->

The text is **rendered from evidence** (see `evidence.py`); nobody writes the
numbers by hand.  `gen.py` writes the rendered text into the documents and
`check.py` fails when the text in a document differs from the rendered text.

Line endings: every document is read as bytes and normalised CRLF -> LF before
any comparison, so the gate does not depend on `core.autocrlf` / checkout state
(review B1).  `.gitattributes` additionally forces LF for markdown.

Two marker styles are supported:
  * inline  -- both markers on the same line (used inside README's bullet);
  * block   -- markers on their own lines (multi-line text).
"""

from __future__ import annotations

import json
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

ERRATA_CHECKS_FILE = "tools/docs_gate/errata_checks.json"
OUTSIDE_NUMBERS_FILE = "tools/docs_gate/outside_numbers.json"

_BLOCK_RE = (
    r"(?P<start><!--\s*AUTO:(?P<id>[a-z0-9][a-z0-9-]*)\s*-->)"
    r"(?P<content>.*?)"
    r"(?P<end><!--\s*/AUTO:(?P=id)\s*-->)"
)
_BLOCK_RE_COMPILED = re.compile(_BLOCK_RE, re.DOTALL)
_ANY_MARK_RE = re.compile(r"<!--\s*/?AUTO:([a-z0-9][a-z0-9-]*)\s*-->")
# A plain integer token: not part of an identifier, version, decimal or path.
_NUMBER_TOKEN_RE = re.compile(r"(?<![\w.\-])\d+(?![\w.\-])")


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
        "**测试数量（自动生成，禁止手改；单一数据源 `docs/evidence/docs_gate/test_counts.json`，由 Lead 每波门禁更新）**",
        "",
        f"- 默认构建 **{f['default']}** / OCCT 构建 **{f['occt']}**",
        f"- 来源：`{f['source']}`；更新于 `{f['updated_at']}`",
    ]
    if f.get("note"):
        lines.append(f"- 说明：{f['note']}")
    return "\n".join(lines)


def _test_counts_inline(facts):
    f = facts["test-counts"]
    return (
        f"默认构建 **{f['default']}** / OCCT 构建 **{f['occt']}** Rust 测试"
        "（数据源 `docs/evidence/docs_gate/test_counts.json`，由 Lead 每波门禁更新）"
    )


def _gate_title(facts, key):
    fact = facts[key]
    mode = fact["mode_label"]
    if fact["group"].startswith("当前 v2"):
        tag = facts.get("_v2_freeze_tag", "gate-s/baseline-v2")
        return f"Gate-S {fact['group']}（{mode}，冻结 tag `{tag}`）"
    return f"Gate-S {fact['group']}（{mode}）"


def _gate_block(facts, key):
    f = facts[key]
    if f["commit"]:
        commit = f"被测源码 `{f['commit']}`"
        if f["repo_dirty"]:
            commit += "（工作树含未提交改动）"
    else:
        commit = "被测源码 commit 未记录"
    title = _gate_title(facts, key)
    lines = [
        f"**{title}（自动生成，禁止手改；数据源 `{f['source']}`）**",
        "",
        f"- {f['group']}：{f['mode_label']} 档、**{f['cases_total']}** 条用例；{commit}；生成于 `{f['generated_at']}`",
        f"- pass **{f['pass']}** / refused **{f['refused']}** / "
        f"lie **{f['lie']}**（其中 S 类 **{f['lie_count_s']}**）/ unknown **{f['unknown']}**",
        f"- fixed_ratio **{_ratio(f['fixed_ratio'])}**、resolved_ratio **{_ratio(f['resolved_ratio'])}**",
    ]
    return "\n".join(lines)


BLOCKS = {
    "test-counts": BlockSpec("test-counts", "block", _test_counts),
    "test-counts-inline": BlockSpec("test-counts-inline", "inline", _test_counts_inline),
    "gate-s-v1-baseline": BlockSpec(
        "gate-s-v1-baseline", "block",
        lambda facts: _gate_block(facts, "gate-s-v1-baseline"),
    ),
    "gate-s-v1-full": BlockSpec(
        "gate-s-v1-full", "block",
        lambda facts: _gate_block(facts, "gate-s-v1-full"),
    ),
    "gate-s-v2-baseline": BlockSpec(
        "gate-s-v2-baseline", "block",
        lambda facts: _gate_block(facts, "gate-s-v2-baseline"),
    ),
    "gate-s-v2-full": BlockSpec(
        "gate-s-v2-full", "block",
        lambda facts: _gate_block(facts, "gate-s-v2-full"),
    ),
}

# Blocks that every listed document must contain.
REQUIRED_BLOCKS = {
    "README.md": ("test-counts-inline",),
    "docs/CAPABILITY_SCOPE.md": (
        "test-counts",
        "gate-s-v1-baseline",
        "gate-s-v1-full",
        "gate-s-v2-baseline",
        "gate-s-v2-full",
    ),
}


class BlockError(Exception):
    pass


class FoundBlock:
    def __init__(self, block_id, start, end, content, start_marker, end_marker):
        self.id = block_id
        self.start = start
        self.end = end
        self.content = content
        self.start_marker = start_marker
        self.end_marker = end_marker


def parse_blocks(text, where):
    """Return {block_id: FoundBlock} for one document, or raise BlockError."""
    blocks = {}
    all_markers = list(_ANY_MARK_RE.finditer(text))
    span = 0
    for match in _BLOCK_RE_COMPILED.finditer(text):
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

    The document's own newline convention is preserved; comparisons normalise
    CRLF away, so a CRLF worktree cannot make `gen.py` and `check.py` disagree.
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


def normalize_newlines(text):
    """Byte-level line-ending normalisation (review B1)."""
    return text.replace("\r\n", "\n")


def read_text_file(rel):
    with open(os.path.join(REPO_ROOT, rel), "rb") as fh:
        return normalize_newlines(fh.read().decode("utf-8"))


def read_doc(rel):
    return read_text_file(rel)


def read_all_docs(doc_files=DOC_FILES):
    return {rel: read_doc(rel) for rel in doc_files}


def write_doc(rel, text):
    path = os.path.join(REPO_ROOT, rel)
    with open(path, "w", encoding="utf-8", newline="") as fh:
        fh.write(text)


def compare_block(block, spec, rendered_text):
    """Return None when equal (after CRLF normalisation), else a diff string."""
    actual = normalize_newlines(block.content).strip()
    expected = normalize_newlines(rendered_text).strip()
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
    if not diffs:
        diffs.append("    仅换行符不同（CRLF/LF）——文档被手工改写成了另一种行尾")
    return "\n".join(diffs)


# -- Gate-S `repo_check` mirror ------------------------------------------------
# tools/gate_s/cases/*.json contains `kind == "repo"` cases whose oracle is a
# property of shipped documentation.  The Gate-S corpus is frozen (FREEZE.md),
# so this mirror only *reads* it; the stronger 7-erratum checks live in
# `errata_checks.json` below (review M1).
def collect_repo_checks(cases_dir=None):
    """Return [(case_id, oracle, check_dict, path)] for doc-targeted repo checks."""
    if cases_dir is None:
        cases_dir = os.path.join(REPO_ROOT, "tools", "gate_s", "cases")
    import glob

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
    text = normalize_newlines(file_path.read_text(encoding="utf-8"))
    target = check.get("text", "")
    if kind == "contains":
        ok = target in text
        return ok, f"{check['path']} contains {target!r} -> {ok}"
    if kind == "not_contains":
        ok = target not in text
        return ok, f"{check['path']} not_contains {target!r} -> {ok}"
    return False, f"{check['path']} 未知 repo_check 类型 {kind!r}"


# -- §12b errata machine checks (review M1; 7 errata, one config entry each) ---
def load_errata_checks():
    path = os.path.join(REPO_ROOT, ERRATA_CHECKS_FILE)
    with open(path, "r", encoding="utf-8") as fh:
        payload = json.load(fh)
    checks = payload.get("checks")
    if not isinstance(checks, list) or not checks:
        raise ValueError(f"{ERRATA_CHECKS_FILE} 必须包含非空 checks 数组")
    return checks


def evaluate_errata_checks(checks):
    """Return [(id, title, ok, detail)] for every configured erratum check."""
    results = []
    for check in checks:
        check_id = check.get("id", "?")
        title = check.get("title", check_id)
        problems = []
        for spec in check.get("files") or []:
            rel = spec.get("path", "")
            phrases = spec.get("contains") or []
            try:
                text = read_text_file(rel)
            except OSError as exc:
                problems.append(f"{rel} 不可读: {exc}")
                continue
            for phrase in phrases:
                if phrase not in text:
                    problems.append(f"{rel} 缺少关键短语 {phrase!r}")
        results.append((check_id, title, not problems, "；".join(problems) if problems else "全部关键短语在位"))
    return results


# -- hand-written number scan outside AUTO blocks (review M2) ------------------
def load_outside_number_policy():
    path = os.path.join(REPO_ROOT, OUTSIDE_NUMBERS_FILE)
    with open(path, "r", encoding="utf-8") as fh:
        policy = json.load(fh)
    if not isinstance(policy, dict):
        raise ValueError(f"{OUTSIDE_NUMBERS_FILE} 必须是 JSON object")
    return policy


def candidate_drift_numbers(facts, policy):
    """Numbers that live in AUTO blocks today or are known stale (>= min_value)."""
    min_value = int(policy.get("min_value", 20))
    numbers = set()
    for key in ("gate-s-v1-baseline", "gate-s-v1-full", "gate-s-v2-baseline", "gate-s-v2-full"):
        fact = facts.get(key) or {}
        for field in ("cases_total", "pass", "refused", "lie", "unknown", "lie_count_s"):
            value = fact.get(field)
            if isinstance(value, int) and value >= min_value:
                numbers.add(str(value))
    counts = facts.get("test-counts") or {}
    for field in ("default", "occt"):
        value = counts.get(field)
        if isinstance(value, int) and value >= min_value:
            numbers.add(str(value))
    for value in policy.get("extra_numbers") or []:
        if int(value) >= min_value:
            numbers.add(str(int(value)))
    return sorted(numbers, key=int)


def strip_auto_blocks(text):
    return _BLOCK_RE_COMPILED.sub("", text)


def scan_outside_numbers(docs, facts, policy):
    """Return [(file, severity, number, [lines])] for outside-block hits."""
    candidates = set(candidate_drift_numbers(facts, policy))
    whitelist = set(policy.get("whitelist") or [])
    hits = []
    for rel, severity in (policy.get("scan_files") or {}).items():
        text = docs.get(rel)
        if text is None:
            continue
        stripped = strip_auto_blocks(normalize_newlines(text))
        found = {}
        for match in _NUMBER_TOKEN_RE.finditer(stripped):
            number = match.group(0).lstrip("0") or "0"
            if number not in candidates:
                continue
            if f"{rel}:{number}" in whitelist:
                continue
            line_no = stripped[: match.start()].count("\n") + 1
            found.setdefault(number, []).append(line_no)
        for number in sorted(found, key=int):
            hits.append((rel, severity, number, found[number]))
    return hits, candidates
