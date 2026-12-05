"""Evidence loaders for the docs consistency gate (WP-S13).

Only committed measurement artifacts may enter documentation numbers.  This
module reads them, derives the facts and cross-checks the sources; it contains
**no test counts of its own** (single source: `docs/evidence/docs_gate/test_counts.json`,
maintained by the Lead once per wave).

Sources (all repo-relative, pinned by sha256 in `Evidence.sources`):

  docs/evidence/docs_gate/test_counts.json        the ONLY source of test counts
  docs/evidence/gate_s/report_baseline.json       Gate-S pre-fix baseline v1 (fast)
  docs/evidence/gate_s/report_full.json           Gate-S pre-fix baseline v1 (full)
  docs/evidence/gate_s/report_baseline_v2.json    Gate-S frozen baseline v2 (fast)
  docs/evidence/gate_s/report_full_v2.json        Gate-S frozen baseline v2 (full)
  docs/evidence/gate_s/FREEZE.md                  v2 freeze tag / provenance
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import sys

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

TEST_COUNTS = "docs/evidence/docs_gate/test_counts.json"
FREEZE = "docs/evidence/gate_s/FREEZE.md"

# block id -> (path, generation group, mode label)
GATE_S_REPORTS = {
    "gate-s-v1-baseline": (
        "docs/evidence/gate_s/report_baseline.json",
        "修复前基线 v1",
        "fast",
    ),
    "gate-s-v1-full": (
        "docs/evidence/gate_s/report_full.json",
        "修复前基线 v1",
        "full",
    ),
    "gate-s-v2-baseline": (
        "docs/evidence/gate_s/report_baseline_v2.json",
        "当前 v2 基线",
        "fast",
    ),
    "gate-s-v2-full": (
        "docs/evidence/gate_s/report_full_v2.json",
        "当前 v2 基线",
        "full",
    ),
}


class Evidence:
    """Facts derived from committed measurement artifacts + audit trail."""

    def __init__(self):
        self.facts = {}
        self.sources = []
        self.errors = []
        self.warnings = []

    def _record_source(self, rel, raw):
        self.sources.append(
            {
                "path": rel,
                "sha256": hashlib.sha256(raw).hexdigest(),
                "bytes": len(raw),
            }
        )

    def _read_bytes(self, rel):
        path = os.path.join(REPO_ROOT, rel)
        try:
            with open(path, "rb") as fh:
                raw = fh.read()
        except OSError as exc:
            self.errors.append(f"无法读取证据文件 {rel}: {exc}")
            return None
        self._record_source(rel, raw)
        return raw

    def _read_text(self, rel):
        raw = self._read_bytes(rel)
        if raw is None:
            return None
        try:
            return raw.decode("utf-8")
        except UnicodeDecodeError as exc:
            self.errors.append(f"证据文件不是 UTF-8: {rel}: {exc}")
            return None

    def _read_json(self, rel):
        text = self._read_text(rel)
        if text is None:
            return None
        try:
            return json.loads(text)
        except ValueError as exc:
            self.errors.append(f"证据 JSON 解析失败 {rel}: {exc}")
            return None


def force_utf8_stdout():
    """UTF-8 + LF console output (Windows defaults are GBK and newline-translated)."""
    for stream in (sys.stdout, sys.stderr):
        reconfigure = getattr(stream, "reconfigure", None)
        if reconfigure is None:
            continue
        try:
            reconfigure(encoding="utf-8", newline="\n")
        except (ValueError, OSError):
            try:
                reconfigure(encoding="utf-8")
            except (ValueError, OSError):
                pass


def _load_test_counts(ev):
    """The Lead-maintained single source of truth for the Rust test counts."""
    data = ev._read_json(TEST_COUNTS)
    if not isinstance(data, dict):
        if data is not None:
            ev.errors.append(f"测试数台账必须是 JSON object: {TEST_COUNTS}")
        return None
    fact = {"source_file": TEST_COUNTS}
    for key in ("default", "occt"):
        value = data.get(key)
        if not isinstance(value, int) or isinstance(value, bool) or value < 0:
            ev.errors.append(f"测试数台账 {TEST_COUNTS} 的 {key!r} 必须是非负整数，实际 {value!r}")
            return None
        fact[key] = value
    for key in ("source", "updated_at"):
        value = data.get(key)
        if not isinstance(value, str) or not value.strip():
            ev.errors.append(f"测试数台账 {TEST_COUNTS} 缺少非空 {key!r}")
            return None
        fact[key] = value.strip()
    fact["note"] = str(data.get("note", "")).strip()
    return fact


def _load_gate_s(ev, block_id, path, group, mode_label):
    data = ev._read_json(path)
    if not isinstance(data, dict):
        if data is not None:
            ev.errors.append(f"Gate-S 报告必须是 JSON object: {path}")
        return None
    fact = {"source": path, "group": group, "mode_label": mode_label}
    counts = data.get("counts")
    if not isinstance(counts, dict):
        ev.errors.append(f"Gate-S 报告缺少 counts: {path}")
        return None
    for key in ("pass", "refused", "lie", "unknown"):
        if key not in counts:
            ev.errors.append(f"Gate-S 报告 counts 缺少 {key}: {path}")
            return None
        fact[key] = counts[key]
    for key in ("cases_total", "lie_count", "lie_count_s", "fixed_ratio", "resolved_ratio", "mode"):
        if key not in data:
            ev.errors.append(f"Gate-S 报告缺少 {key}: {path}")
            return None
        fact[key] = data[key]
    if not isinstance(fact["cases_total"], int) or fact["cases_total"] <= 0:
        ev.errors.append(f"Gate-S 报告 cases_total 非正: {path}: {fact['cases_total']!r}")
        return None
    total = fact["pass"] + fact["refused"] + fact["lie"] + fact["unknown"]
    if total != fact["cases_total"]:
        ev.errors.append(
            f"Gate-S 报告自相矛盾 {path}: counts 合计 {total} != cases_total {fact['cases_total']}"
        )
        return None
    if fact["lie_count"] != fact["lie"]:
        ev.errors.append(
            f"Gate-S 报告自相矛盾 {path}: lie_count {fact['lie_count']} != counts.lie {fact['lie']}"
        )
        return None
    # M4: never render a dirty run as if it were a clean commit.
    commit = data.get("tested_source_commit") or data.get("repo_head_at_run") or data.get("repo_head") or ""
    commit = str(commit)
    fact["commit"] = commit[:7] if commit else ""
    fact["repo_dirty"] = bool(data.get("repo_dirty"))
    fact["generated_at"] = str(data.get("generated_at", ""))
    fact["schema_ok"] = True
    return fact


def collect():
    """Read every artifact and return a fully populated `Evidence`."""
    ev = Evidence()

    counts = _load_test_counts(ev)
    if counts:
        ev.facts["test-counts"] = counts

    for block_id, (path, group, mode_label) in GATE_S_REPORTS.items():
        fact = _load_gate_s(ev, block_id, path, group, mode_label)
        if fact:
            ev.facts[block_id] = fact

    # v2 freeze tag / provenance (rendered into the v2 block titles).
    freeze = ev._read_text(FREEZE) or ""
    tag = re.search(r"tag\s+`(gate-s/[A-Za-z0-9._\-]+)`", freeze)
    ev.facts["_v2_freeze_tag"] = tag.group(1) if tag else "gate-s/baseline-v2"
    ev.facts["_v2_freeze_source"] = FREEZE

    # Staleness warning: test counts updated before the newest Gate-S report.
    if counts and "gate-s-v2-full" in ev.facts and "gate-s-v2-baseline" in ev.facts:
        newest = max(
            ev.facts["gate-s-v2-full"]["generated_at"],
            ev.facts["gate-s-v2-baseline"]["generated_at"],
        )
        if counts["updated_at"] < newest:
            ev.warnings.append(
                f"测试数台账 updated_at={counts['updated_at']} 早于最新 Gate-S 报告 {newest}"
                "（测试数可能比 Gate-S 报告旧；Lead 重跑门禁时请同步更新）"
            )

    return ev


if __name__ == "__main__":
    force_utf8_stdout()
    evidence = collect()
    print(json.dumps(
        {"facts": evidence.facts, "sources": evidence.sources,
         "errors": evidence.errors, "warnings": evidence.warnings},
        ensure_ascii=False, indent=2,
    ))
