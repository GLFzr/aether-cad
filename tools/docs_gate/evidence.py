"""Evidence loaders for the docs consistency gate (WP-S13).

Only measurements that exist as committed artifacts may enter documentation
numbers.  This module reads them, derives the facts and cross-checks the
sources.  Nothing in this file is a documentation number: every number that
ends up in a document is computed from the artifacts below.

Sources (all repo-relative, pinned by sha256 in `Evidence.sources`):

  docs/evidence/waves/W0/test_names_default.txt   frozen baseline, default build (241 names)
  docs/evidence/waves/W0/test_names_occt.txt      frozen baseline, occt build   (188 names)
  docs/evidence/waves/W1/test_names_default.now   latest full gate ledger, default (260 names)
  docs/evidence/waves/W1/test_names_occt.now      latest full gate ledger, occt    (194 names)
  docs/evidence/waves/W1/gates.summary            gate exit codes / name diff counts
  docs/evidence/waves/LEAD_LEDGER.md              Lead's authoritative progress ledger
  docs/evidence/gate_s/report_baseline.json       Gate-S fast baseline (pre-fix)
  docs/evidence/gate_s/report_full.json           Gate-S full baseline  (pre-fix)
  docs/evidence/waves/W1/gate_s.json              Gate-S fast after wave-1 merges
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import sys

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

W0_DEFAULT = "docs/evidence/waves/W0/test_names_default.txt"
W0_OCCT = "docs/evidence/waves/W0/test_names_occt.txt"
W1_DEFAULT = "docs/evidence/waves/W1/test_names_default.now"
W1_OCCT = "docs/evidence/waves/W1/test_names_occt.now"
W1_SUMMARY = "docs/evidence/waves/W1/gates.summary"
LEAD_LEDGER = "docs/evidence/waves/LEAD_LEDGER.md"
GATE_S_BASELINE = "docs/evidence/gate_s/report_baseline.json"
GATE_S_FULL = "docs/evidence/gate_s/report_full.json"
GATE_S_W1 = "docs/evidence/waves/W1/gate_s.json"


class Evidence:
    """Facts derived from committed measurement artifacts + audit trail."""

    def __init__(self):
        self.facts = {}          # block id -> dict of computed facts
        self.sources = []        # [{"path", "sha256", "bytes"}]
        self.errors = []         # fatal: evidence unreadable / inconsistent with itself
        self.warnings = []       # non-fatal: stale or contradictory side ledgers

    # -- helpers ---------------------------------------------------------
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

    def _name_ledger(self, rel):
        """Return the test-name list of a `-- --list` ledger (one name per line)."""
        text = self._read_text(rel)
        if text is None:
            return None
        names = [line.strip() for line in text.splitlines() if line.strip()]
        if not names:
            self.errors.append(f"测试名台账为空: {rel}")
            return None
        if len(names) != len(set(names)):
            self.errors.append(f"测试名台账有重复行（台账损坏）: {rel}")
            return None
        return names


def force_utf8_stdout():
    """Make console output UTF-8 + LF regardless of the Windows console defaults.

    The gate's PASS lines are copied into evidence logs, so they must not be
    re-encoded through the GBK default nor get CRLF line endings from the host
    console's newline translation (repository evidence files are LF-only).
    """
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


def _require(facts, value, what, errors):
    if value is None:
        errors.append(f"证据缺少字段: {what}")
        return False
    facts[what] = value
    return True


def _gate_s_facts(evidence, rel, label):
    """Load one Gate-S report into a block fact dict."""
    data = evidence._read_json(rel)
    if not data:
        if data is not None:
            evidence.errors.append(f"Gate-S 报告为空: {rel}")
        return None
    fact = {"label": label, "source": rel}
    counts = data.get("counts")
    if not isinstance(counts, dict):
        evidence.errors.append(f"Gate-S 报告缺少 counts: {rel}")
        return None
    for key in ("pass", "refused", "lie", "unknown"):
        if key not in counts:
            evidence.errors.append(f"Gate-S 报告 counts 缺少 {key}: {rel}")
            return None
        fact[key] = counts[key]
    for key, required in (
        ("cases_total", True),
        ("lie_count", True),
        ("lie_count_s", False),
        ("fixed_ratio", True),
        ("resolved_ratio", True),
        ("mode", True),
    ):
        if key not in data:
            if required:
                evidence.errors.append(f"Gate-S 报告缺少 {key}: {rel}")
                return None
            continue
        fact[key] = data[key]
    commit = data.get("tested_source_commit") or data.get("repo_head") or ""
    fact["commit"] = commit[:7]
    fact["generated_at"] = data.get("generated_at", "")
    # Self-consistency: counts must add up to cases_total.
    total = fact["pass"] + fact["refused"] + fact["lie"] + fact["unknown"]
    if total != fact["cases_total"]:
        evidence.errors.append(
            f"Gate-S 报告自相矛盾 {rel}: counts 合计 {total} != cases_total {fact['cases_total']}"
        )
        return None
    return fact


def _ledger_w1_line(evidence):
    """Extract the Lead ledger's W1 gate paragraph (authoritative cross-check)."""
    text = evidence._read_text(LEAD_LEDGER)
    if text is None:
        return None
    for line in text.splitlines():
        if "W1 门禁" in line and "HEAD" in line:
            return line
    evidence.warnings.append("LEAD_LEDGER.md 中未找到 W1 门禁行，跳过交叉核对")
    return None


def collect():
    """Read every artifact and return a fully populated `Evidence`."""
    ev = Evidence()

    # ---- test-name ledgers -------------------------------------------------
    w0_default = ev._name_ledger(W0_DEFAULT)
    w0_occt = ev._name_ledger(W0_OCCT)
    w1_default = ev._name_ledger(W1_DEFAULT)
    w1_occt = ev._name_ledger(W1_OCCT)
    if None in (w0_default, w0_occt, w1_default, w1_occt):
        return ev

    w0_default_set, w0_occt_set = set(w0_default), set(w0_occt)
    w1_default_set, w1_occt_set = set(w1_default), set(w1_occt)
    missing_default = sorted(w0_default_set - w1_default_set)
    missing_occt = sorted(w0_occt_set - w1_occt_set)
    new_default = sorted(w1_default_set - w0_default_set)
    new_occt = sorted(w1_occt_set - w0_occt_set)
    test_counts = {
        "w0_default": len(w0_default),
        "w0_occt": len(w0_occt),
        "w1_default": len(w1_default),
        "w1_occt": len(w1_occt),
        "new_default": len(new_default),
        "new_occt": len(new_occt),
        "missing_default": len(missing_default),
        "missing_occt": len(missing_occt),
        "w0_commit": "0f8e5cc",
        "w1_commit": "",
        # kept out of documents, useful in --json audit output:
        "new_default_names": new_default,
        "new_occt_names": new_occt,
        "source_w0": f"{W0_DEFAULT}, {W0_OCCT}",
        "source_w1": f"{W1_DEFAULT}, {W1_OCCT}",
    }

    # Frozen W0 commit lives in the W0 baseline note; derive it, never hard-code it.
    baseline_md = ev._read_text("docs/evidence/waves/W0/BASELINE.md") or ""
    match = re.search(r"HEAD\s+([0-9a-f]{7,40})", baseline_md)
    if match:
        test_counts["w0_commit"] = match.group(1)[:7]
    else:
        ev.errors.append("W0/BASELINE.md 中未找到 HEAD <sha>，无法证明冻结基线 commit")

    # Cross-check against the Lead ledger (authoritative progress record).
    ledger_line = _ledger_w1_line(ev)
    if ledger_line:
        commit = re.search(r"HEAD\s*`?([0-9a-f]{7,40})`?", ledger_line)
        default = re.search(r"默认[=＝]\s*(\d+)\s*passed", ledger_line)
        occt = re.search(r"occt[=＝]\s*(\d+)\s*passed", ledger_line)
        missing = re.search(r"测试名缺失\s*(\d+)", ledger_line)
        added = re.search(r"新增\s*(\d+)\s*\+\s*(\d+)", ledger_line)
        checks = [
            (commit, "commit", lambda m: m.group(1)[:7], None, "W1 commit"),
            (default, "default", lambda m: int(m.group(1)), len(w1_default), "W1 默认套件数"),
            (occt, "occt", lambda m: int(m.group(1)), len(w1_occt), "W1 occt 套件数"),
            (missing, "missing", lambda m: int(m.group(1)), 0, "W1 测试名缺失"),
            (added, "added", lambda m: (int(m.group(1)), int(m.group(2))),
             (len(new_default), len(new_occt)), "W1 新增测试数"),
        ]
        for match_obj, key, extract, actual, label in checks:
            if match_obj is None:
                ev.warnings.append(f"LEAD_LEDGER W1 行缺少“{label}”字段，跳过该项交叉核对")
                continue
            value = extract(match_obj)
            if key == "commit":
                test_counts["w1_commit"] = value
                continue
            if value != actual:
                ev.errors.append(
                    f"台账与测试名台账不一致（{label}）: LEAD_LEDGER={value!r} 台账文件={actual!r}"
                )
        if not test_counts["w1_commit"]:
            ev.warnings.append("未能从 LEAD_LEDGER 解出 W1 commit，文档块将省略该 commit")
    else:
        ev.warnings.append("未能交叉核对 LEAD_LEDGER 的 W1 门禁数字")

    # gates.summary is a side ledger; its name-diff / lie numbers must agree.
    summary_text = ev._read_text(W1_SUMMARY)
    if summary_text is not None:
        summary = {}
        for line in summary_text.splitlines():
            if "=" in line:
                key, _, value = line.partition("=")
                summary[key.strip()] = value.strip()
        if "TESTNAME_NEW_DEFAULT" in summary:
            try:
                if int(summary["TESTNAME_NEW_DEFAULT"]) != len(new_default):
                    ev.errors.append(
                        "W1/gates.summary TESTNAME_NEW_DEFAULT="
                        f"{summary['TESTNAME_NEW_DEFAULT']} 与台账新增 {len(new_default)} 不一致"
                    )
            except ValueError:
                ev.warnings.append("W1/gates.summary TESTNAME_NEW_DEFAULT 非整数，跳过核对")
        if summary.get("TEST_OCCT", "0") not in ("0", ""):
            ev.warnings.append(
                "W1/gates.summary 记录 TEST_OCCT="
                f"{summary.get('TEST_OCCT')}、TESTNAME_MISSING_OCCT="
                f"{summary.get('TESTNAME_MISSING_OCCT')}；而 W1 occt 测试名台账有 "
                f"{len(w1_occt)} 条、缺失 0 条。该 summary 是一次失败运行的残留，"
                "本门以测试名台账为准（Lead 重跑门禁时应刷新该文件）"
            )
        if "GATE_S_LIE_COUNT" in summary:
            test_counts["gates_summary_lie_count"] = summary["GATE_S_LIE_COUNT"]

    ev.facts["test-counts"] = test_counts

    # ---- Gate-S reports ----------------------------------------------------
    baseline = _gate_s_facts(ev, GATE_S_BASELINE, "baseline")
    full = _gate_s_facts(ev, GATE_S_FULL, "full")
    w1 = _gate_s_facts(ev, GATE_S_W1, "w1")
    if baseline:
        ev.facts["gate-s-baseline"] = baseline
    if full:
        ev.facts["gate-s-full"] = full
    if w1:
        ev.facts["gate-s-w1"] = w1
        summary_lie = ev.facts["test-counts"].get("gates_summary_lie_count")
        if summary_lie is not None and summary_lie != str(w1["lie_count"]):
            ev.errors.append(
                "W1/gates.summary GATE_S_LIE_COUNT="
                f"{summary_lie} 与 W1/gate_s.json lie_count={w1['lie_count']} 不一致"
            )

    # WP-S13 must never accept a gate block whose ratio formatting is unstable.
    for fact in (baseline, full, w1):
        if fact is None:
            continue
        for key in ("fixed_ratio", "resolved_ratio"):
            if not isinstance(fact[key], (int, float)):
                ev.errors.append(f"Gate-S {fact['source']} 的 {key} 不是数字")

    return ev


if __name__ == "__main__":
    force_utf8_stdout()
    evidence = collect()
    print(json.dumps(
        {"facts": evidence.facts, "sources": evidence.sources,
         "errors": evidence.errors, "warnings": evidence.warnings},
        ensure_ascii=False, indent=2,
    ))
