#!/usr/bin/env python
"""Gate-S runner: `python tools/gate_s/run.py --fast [--json out.json]`.

Two budgets:
  --fast   <= 6 min   : every non-slow case, evaluate + status/volume/representation
  --full   <= 40 min  : the whole corpus on both builds, exports / STEP stats / MCP /
                        CLI / roundtrip / performance cases included

The runner owns `aether-app --serve <port>` processes and speaks the shipped HTTP
and MCP product API only.  See README.md for the case schema, the assertion
catalogue and the verdict rules.  Results are written to
docs/evidence/gate_s/report_<mode>.json when --json is given.
"""
import argparse
import json
import os
import shutil
import sys
import time
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import coverage as coverage_mod  # noqa: E402
import driver  # noqa: E402
import model  # noqa: E402

REPO = driver.REPO
CASES_DIR = os.path.join(HERE, "cases")
EVIDENCE_DIR = os.path.join(REPO, "docs", "evidence", "gate_s")


def git_head(repo):
    try:
        import subprocess
        out = subprocess.run(["git", "-C", repo, "rev-parse", "HEAD"], stdout=subprocess.PIPE,
                             stderr=subprocess.DEVNULL, timeout=30)
        return out.stdout.decode().strip() or None
    except Exception:  # noqa: BLE001
        return None


def git_dirty(repo):
    try:
        import subprocess
        out = subprocess.run(["git", "-C", repo, "status", "--porcelain"], stdout=subprocess.PIPE,
                             stderr=subprocess.DEVNULL, timeout=30)
        return bool(out.stdout.strip())
    except Exception:  # noqa: BLE001
        return None


def git_dirty_paths(repo, paths):
    """True when tracked product sources under `paths` differ from HEAD."""
    try:
        import subprocess
        out = subprocess.run(["git", "-C", repo, "status", "--porcelain", "--"] + list(paths),
                             stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=30)
        return bool(out.stdout.strip())
    except Exception:  # noqa: BLE001
        return None


def occt_version(repo):
    root = os.environ.get("OCCT_ROOT") or os.path.join(
        repo, "target", "occt-prebuilt", "occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD")
    return os.path.basename(root.rstrip("\\/")) if root else None


def build_family(build):
    """Canonical build family: legacy `occt` is the same binary as product `default`."""
    return model.build_family(build)


def case_corpus_sha(cases_dir):
    """SHA-256 over the frozen corpus bytes (sorted file names + contents).

    Recorded in the report so a later reader can prove which corpus produced the
    numbers without trusting a mutable working tree (WP-X1 / D-045).
    """
    import hashlib
    digest = hashlib.sha256()
    for name in sorted(os.listdir(cases_dir)):
        if not name.endswith(".json"):
            continue
        digest.update(name.encode("utf-8"))
        digest.update(b"\0")
        with open(os.path.join(cases_dir, name), "rb") as fh:
            digest.update(fh.read())
        digest.update(b"\0")
    return digest.hexdigest()


def select_cases(cases, mode, builds, ids):
    selected = []
    wanted = {build_family(b.strip()) for b in builds.split(",") if b.strip()}
    needles = [n.strip() for n in (ids or "").split(",") if n.strip()]
    for case in cases:
        if mode == "fast" and case.get("mode") != "fast":
            continue
        # v3 frozen mapping (`build`) plus the WP-X1 additive `also_builds`
        # expansion (D-039/D-045); identical to the v3 behaviour when the field
        # is absent.
        case_builds = [b for b in model.case_builds(case) if build_family(b) in wanted]
        if not case_builds:
            continue
        if needles and not any(n in case["id"] for n in needles):
            continue
        selected.append((case, case_builds))
    return selected


def case_needs_fresh(case):
    if case.get("fresh") is not None:
        return bool(case["fresh"])
    expect = case.get("expect") or {}
    return bool(expect.get("no_stale_state"))


def run(args):
    started = time.time()
    # v2 (REVIEW §④-9): pin the source identity at the *start* of the run.  The v1
    # report re-read HEAD when writing, so a HEAD move during a run mislabelled the
    # binary's source.  `tested_source_commit` is only known to be HEAD's source
    # when the product tree was clean at start; record both facts.
    head_at_run = git_head(REPO)
    product_sources_dirty_at_start = git_dirty_paths(REPO, ["crates", "apps"])
    cases_dir = args.cases_dir or CASES_DIR
    all_cases = model.load_cases(cases_dir)
    if args.list:
        for case in all_cases:
            print("%-46s corpus=%s class=%s build=%-7s mode=%-4s kinds=%s regs=%s"
                  % (case["id"], case.get("corpus"), case.get("class"), case.get("build"),
                     case.get("mode"), ",".join(sorted({s.get("op") for s in case.get("steps") or []})),
                     ",".join(case.get("register_ids") or [])))
        return 0
    selected = select_cases(all_cases, args.mode, args.builds, args.ids)
    if args.max_cases:
        selected = selected[: args.max_cases]
    if not selected:
        print("no cases selected", file=sys.stderr)
        return 2
    binaries = {}
    overrides = {"default": args.binary_default, "occt": args.binary_occt,
                 "analytic": args.binary_analytic}
    for label in ("default", "occt", "analytic"):
        binaries[label] = overrides.get(label) or driver.DEFAULT_BINARIES[label]
    needed_builds = sorted({b for _, bs in selected for b in bs})
    binary_info = {}
    for build in needed_builds:
        path = binaries[build]
        if not os.path.isfile(path):
            print("missing binary for build %r: %s" % (build, path), file=sys.stderr)
            print("build it first: %s" % driver.BUILD_HINTS.get(build, "?"), file=sys.stderr)
            return 2
        binary_info[build] = {
            "path": os.path.relpath(path, REPO).replace("\\", "/"),
            "sha256": driver.sha256_file(path),
            "bytes": os.path.getsize(path),
            "mtime": time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(os.path.getmtime(path))),
        }
    log_dir = os.path.join(REPO, "target", "gate_s_logs")
    os.makedirs(log_dir, exist_ok=True)
    tmp_dir = os.path.join(REPO, "target", "gate_s_out")
    os.makedirs(tmp_dir, exist_ok=True)
    # Snapshot the binaries for the whole run: the shared target/ directory is also
    # used by other work packages, and a rebuild landing mid-run must never mix two
    # different kernels inside one report (observed once during WP0.2).
    run_stamp = time.strftime("%Y%m%d-%H%M%S")
    snapshot_dir = os.path.join(REPO, "target", "gate_s_bin", "run_" + run_stamp)
    os.makedirs(snapshot_dir, exist_ok=True)
    for build in list(binary_info):
        source_path = binaries[build]
        snapshot_path = os.path.join(snapshot_dir, "aether-app-%s.exe" % build)
        shutil.copyfile(source_path, snapshot_path)
        sha = driver.sha256_file(snapshot_path)
        binary_info[build]["source_path"] = os.path.relpath(source_path, REPO).replace("\\", "/")
        binary_info[build]["snapshot_path"] = os.path.relpath(snapshot_path, REPO).replace("\\", "/")
        binary_info[build]["sha256_source"] = binary_info[build]["sha256"]
        binary_info[build]["sha256"] = sha
        binaries[build] = snapshot_path

    servers = {}
    results = []
    servers_started = []
    dirty = {}

    def ensure_server(build, fresh):
        server = servers.get(build)
        if server is not None and (server.proc is None or server.proc.poll() is not None):
            # a crashed server must never poison the following cases
            try:
                server.stop()
            except Exception:  # noqa: BLE001
                pass
            servers.pop(build, None)
            server = None
        if server is not None and fresh:
            server.stop()
            server = None
        if server is None:
            # distinct offset per build label: `occt` and `analytic` must never share
            # a port (they are different binaries after WP-K5; default/occt are the
            # same binary but still get separate server processes).
            port = args.port_base + {"default": 0, "occt": 7, "analytic": 14}.get(build, 21)
            for candidate in range(port, port + 60):
                if driver.port_free(candidate):
                    port = candidate
                    break
            server = driver.Server(build, binaries[build], port, log_dir, args.timeout_scale)
            server.start()
            servers[build] = server
            servers_started.append(build)
            dirty[build] = False
        return server

    try:
        for case, case_builds in selected:
            for build in case_builds:
                fresh = case_needs_fresh(case) or dirty.get(build, True)
                server = None
                if case.get("kind") == "repo" or all(
                        step.get("op") in ("repo",) for step in case.get("steps") or []):
                    server = None
                    if servers.get(build) is not None:
                        servers[build].stop()
                        servers.pop(build, None)
                else:
                    try:
                        server = ensure_server(build, fresh)
                    except Exception as exc:  # noqa: BLE001 - report infra failure per case
                        results.append({
                            "id": case["id"], "build": build, "corpus": case.get("corpus"),
                            "class": case.get("class"), "verdict": "unknown",
                            "reason": "server failed to start: %r" % (exc,),
                            "secs": 0.0, "assertions": [], "register_ids": case.get("register_ids") or [],
                        })
                        dirty[build] = True
                        continue
                runner = driver.CaseRunner(server, REPO, build, log_dir, args.timeout_scale,
                                           binary=binaries[build])
                t0 = time.time()
                try:
                    obs = runner.run(case)
                    verdict = model.judge(case, obs)
                except Exception as exc:  # noqa: BLE001 - never lose the whole run on one case
                    obs = {"fatal": "case crashed: %r" % (exc,), "steps": [], "total_secs": time.time() - t0}
                    verdict = {"verdict": "unknown", "assertions": [],
                               "reason": "case crashed: %r" % (exc,)}
                    traceback.print_exc()
                record = {
                    "id": case["id"],
                    "build": build,
                    "corpus": case.get("corpus"),
                    "class": case.get("class"),
                    "kind": case.get("kind"),
                    "title": case.get("title") or case.get("description"),
                    "verdict": verdict["verdict"],
                    "reason": verdict.get("reason"),
                    "capability_refusal_m": bool(verdict.get("capability_refusal_m")),
                    "pass_required_rejection": bool(verdict.get("pass_required_rejection")),
                    "secs": round(obs.get("total_secs", time.time() - t0), 3),
                    "assertions": verdict.get("assertions") or [],
                    "register_ids": case.get("register_ids") or [],
                    "oracle": case.get("oracle"),
                    "steps": [
                        {k: v for k, v in step.items()
                         if k in ("op", "kind", "name", "http", "bytes", "secs", "label",
                                  "snapshot_count", "error_text", "exit_code", "model")}
                        for step in (obs.get("steps") or [])
                    ],
                }
                if obs.get("handle"):
                    record["handle"] = obs["handle"]
                results.append(record)
                # state bookkeeping: a successful evaluate replaces snapshots cleanly;
                # any transport failure forces a fresh server before the next case
                last_eval = model.last_evaluate(obs)
                transport_failure = any(
                    step.get("http") is None and step.get("op") in ("evaluate", "export", "mcp", "http")
                    for step in (obs.get("steps") or []))
                if transport_failure:
                    dirty[build] = True
                elif last_eval is not None:
                    code = model.http_status_code(last_eval.get("http"))
                    dirty[build] = bool(last_eval.get("error_text")) or code is None or not (
                        200 <= code < 300)
                print("[%-4s] %-46s %-8s %6.2fs %s"
                      % (build, case["id"], verdict["verdict"].upper(), record["secs"],
                         verdict.get("reason") or ""), flush=True)
    finally:
        for server in list(servers.values()):
            try:
                server.stop()
            except Exception:  # noqa: BLE001
                pass

    elapsed = time.time() - started
    for build, info in binary_info.items():
        try:
            after = driver.sha256_file(os.path.join(REPO, info["snapshot_path"]))
            info["sha256_after_run"] = after
            info["stable_during_run"] = after == info["sha256"]
        except OSError:
            info["sha256_after_run"] = None
            info["stable_during_run"] = False
    counts = {"pass": 0, "refused": 0, "lie": 0, "unknown": 0}
    for record in results:
        counts[record["verdict"]] = counts.get(record["verdict"], 0) + 1
    lies = [r for r in results if r["verdict"] == "lie"]
    lie_s = [r for r in lies if r["class"] == "S"]
    unknown = [r for r in results if r["verdict"] == "unknown"]
    refused = [r for r in results if r["verdict"] == "refused"]
    refused_non_m = [r for r in refused if r["class"] != "M"]
    refused_m_class = [r for r in results
                       if r.get("capability_refusal_m") or (r["verdict"] == "refused"
                                                            and r["class"] == "M")]
    # D-018: a must_fail case whose required behaviour IS an explicit refusal is a
    # PASS (behaviour correct), but it is not a "capability fixed".  Flag those
    # passes so the report can give both `fixed_ratio` and `fixed_ratio_strict`.
    pass_required_rejection = [r for r in results
                               if r["verdict"] == "pass" and r.get("pass_required_rejection")]
    by_class = {}
    for record in results:
        cls = record["class"] or "?"
        by_class.setdefault(cls, {"total": 0, "pass": 0, "refused": 0, "lie": 0, "unknown": 0})
        by_class[cls]["total"] += 1
        by_class[cls][record["verdict"]] = by_class[cls].get(record["verdict"], 0) + 1
    by_build = {}
    for record in results:
        build = record["build"]
        by_build.setdefault(build, {"total": 0, "pass": 0, "refused": 0, "lie": 0, "unknown": 0})
        by_build[build]["total"] += 1
        by_build[build][record["verdict"]] = by_build[build].get(record["verdict"], 0) + 1
    used_types = sorted({a["type"] for r in results for a in r["assertions"]})
    unused_types = [t for t in model.ALL_ASSERTION_TYPES if t not in used_types]
    total = len(results)
    # v2 ratio definitions (Lead 2026-12-06 / V3 §5.2-4):
    #   fixed_ratio    = pass / total
    #   resolved_ratio = (pass + refused for S/A/R/D) / total
    # M-class capability refusals are reported in `refused_m_class` and never
    # counted as resolved, whichever bucket they ended in (v2 puts them in
    # UNKNOWN, so the four-bucket counts stay honest).
    resolved_numerator = counts.get("pass", 0) + len(refused_non_m)
    # D-018: `fixed_ratio` counts every PASS; `fixed_ratio_strict` excludes the
    # PASSes that are "the required behaviour is an explicit refusal" (must_fail
    # cases), so it measures capability actually delivered.  `resolved_ratio`
    # keeps its v2 definition and is unchanged by this split.
    fixed_ratio_strict = ((counts.get("pass", 0) - len(pass_required_rejection)) / total
                          if total else None)
    s_class_lie = len(lie_s)
    # D-034 (final measurement rule): the hard gate `S-class lie == 0` is measured
    # on the SHIPPED PRODUCT DEFAULT build; the analytic parser is a library-mode,
    # non-default path whose residual S-lies must be disclosed case by case, never
    # claimed to be zero.  `s_lie_by_build` keeps the raw per-label split, and
    # `s_lie_by_build_family` merges the legacy `occt` label into `default`.
    s_lie_by_build = {}
    s_lie_by_build_family = {}
    for record in lie_s:
        s_lie_by_build[record["build"]] = s_lie_by_build.get(record["build"], 0) + 1
        family = build_family(record["build"])
        s_lie_by_build_family[family] = s_lie_by_build_family.get(family, 0) + 1
    product_default_measured = any(build_family(r["build"]) == "default" for r in results)
    if product_default_measured:
        hard_gate_ok = s_lie_by_build_family.get("default", 0) == 0
        hard_gate_basis = "product-default (shipped build; D-034)"
    else:
        # single-build / analytic-only runs still fail on their own S-lies; a run
        # that never measured the product default cannot certify the D-034 gate.
        hard_gate_ok = s_class_lie == 0
        hard_gate_basis = ("all measured builds (product default NOT measured in this run)"
                           if s_class_lie else
                           "vacuous: no build measured; the product-default gate is "
                           "unverified, run --builds analytic,default")
    try:
        register_coverage = coverage_mod.register_coverage_from_results(results)
    except Exception as exc:  # noqa: BLE001 - coverage must never lose the report
        register_coverage = {"error": repr(exc)}
    corpus_sha = case_corpus_sha(cases_dir)
    report = {
        "tool": "gate_s",
        "schema_version": 4,
        "mode": args.mode,
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "repo_head": git_head(REPO),
        "repo_head_at_run": head_at_run,
        "tested_source_commit": (args.tested_source_commit or head_at_run),
        "tested_source_commit_basis": ("--tested-source-commit" if args.tested_source_commit
                                       else "git HEAD captured at run start"),
        "repo_dirty": git_dirty(REPO),
        "product_sources_dirty_at_start": product_sources_dirty_at_start,
        "case_corpus_sha": corpus_sha,
        "cases_corpus_dir": os.path.relpath(cases_dir, REPO).replace("\\", "/"),
        "occt_version": occt_version(REPO),
        "python": sys.version.split()[0],
        "binaries": binary_info,
        "budget_secs": 360 if args.mode == "fast" else 2400,
        "elapsed_secs": round(elapsed, 2),
        "budget_ok": elapsed <= (360 if args.mode == "fast" else 2400),
        "cases_total": total,
        "counts": counts,
        "counts_by_class": by_class,
        "counts_by_build": by_build,
        "build_semantics": driver.BUILD_SEMANTICS,
        "build_expansion": {
            "primary_field": "build",
            "additive_field": "also_builds",
            "note": "case_builds = expand(build) + expand(also_builds) with build-family "
                    "de-duplication (occt == default binary); D-039/D-045",
            "cases_with_also_builds": sorted(c["id"] for c in all_cases if c.get("also_builds")),
        },
        "lie_count": counts.get("lie", 0),
        "lie_count_s": s_class_lie,
        "s_lie_count_by_build": s_lie_by_build,
        "s_lie_count_by_build_family": s_lie_by_build_family,
        "s_lie_count_product_default": (s_lie_by_build_family.get("default", 0)
                                        if product_default_measured else None),
        "s_lie_count_analytic": s_lie_by_build_family.get("analytic", 0),
        "hard_gate": {
            "rule": "GATE_S_SPEC §3 + D-034: lie == 0 on S-class cases measured on the "
                    "SHIPPED PRODUCT DEFAULT build; the analytic library-mode residual is "
                    "disclosed in s_lie_count_analytic / lie_details and never claimed zero",
            "basis": hard_gate_basis,
            "product_default_measured": product_default_measured,
            "s_class_lie": s_class_lie,
            "s_class_lie_product_default": (s_lie_by_build_family.get("default", 0)
                                            if product_default_measured else None),
            "s_class_lie_analytic": s_lie_by_build_family.get("analytic", 0),
            "passed": hard_gate_ok,
        },
        "fixed_ratio": round(counts.get("pass", 0) / total, 6) if total else None,
        "pass_required_rejection_count": len(pass_required_rejection),
        "fixed_ratio_strict": (round(fixed_ratio_strict, 6)
                               if fixed_ratio_strict is not None else None),
        "fixed_ratio_strict_definition":
            "fixed_ratio_strict = (pass - pass_required_rejection) / total. "
            "pass_required_rejection = PASS results of `must_fail` cases, i.e. cases "
            "whose required behaviour is an explicit 4xx refusal with a reason; they are "
            "behaviourally correct (D-018) but are NOT evidence that a capability was "
            "implemented, so the strict ratio excludes them. fixed_ratio = pass/total "
            "stays for comparison with GATE_S_SPEC §3.",
        "resolved_ratio": round(resolved_numerator / total, 6) if total else None,
        "resolved_ratio_definition":
            "resolved_ratio = (pass + refused_non_M_class) / total, i.e. explicit "
            "refusals only resolve S/A/R/D classes; M-class capability gaps are never "
            "counted as resolved (NEXT_ROUND_PLAN_V3 §5.2-4). The v1 formula "
            "(pass + all refused) is kept as resolved_ratio_v1_formula for comparison "
            "only and is NOT a settlement number.",
        "resolved_ratio_v1_formula": (round((counts.get("pass", 0) + counts.get("refused", 0))
                                            / total, 6) if total else None),
        "register_coverage": register_coverage,
        "refused_m_class": [
            {"id": r["id"], "build": r["build"], "class": r["class"],
             "verdict": r["verdict"], "reason": r["reason"]}
            for r in refused_m_class],
        "refused_m_class_count": len(refused_m_class),
        "lie_details": [
            {"id": r["id"], "build": r["build"], "class": r["class"], "corpus": r["corpus"],
             "reason": r["reason"], "register_ids": r["register_ids"],
             "failed_assertions": [
                 {"type": a["type"], "observed": a["observed"], "expected": a["expected"],
                  "detail": a["detail"]}
                 for a in r["assertions"] if not a["ok"]],
             "steps": r["steps"]}
            for r in lies
        ],
        "refused_details": [
            {"id": r["id"], "build": r["build"], "class": r["class"], "reason": r["reason"]}
            for r in refused],
        "unknown_details": [
            {"id": r["id"], "build": r["build"], "class": r["class"], "reason": r["reason"]}
            for r in unknown],
        "assertion_types_declared": model.ALL_ASSERTION_TYPES,
        "assertion_types_used": used_types,
        "assertion_types_unused": unused_types,
        "results": results,
    }
    if args.json:
        path = args.json if os.path.isabs(args.json) else os.path.join(REPO, args.json)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as fh:
            json.dump(report, fh, indent=1, ensure_ascii=False)
        print("wrote %s" % os.path.relpath(path, REPO).replace("\\", "/"))
    if not args.no_coverage:
        try:
            cov = coverage_mod.build_coverage(REPO, cases_dir)
            cov_path = os.path.join(EVIDENCE_DIR, "coverage.json")
            os.makedirs(EVIDENCE_DIR, exist_ok=True)
            with open(cov_path, "w", encoding="utf-8") as fh:
                json.dump(cov, fh, indent=1, ensure_ascii=False)
            print("wrote %s (open registers covered %d/%d)"
                  % (os.path.relpath(cov_path, REPO).replace("\\", "/"),
                     cov["covered_open"], cov["open_register_total"]))
        except Exception as exc:  # noqa: BLE001
            print("coverage failed: %r" % (exc,), file=sys.stderr)
    print("")
    print("Gate-S %s: total=%d pass=%d refused=%d LIE=%d unknown=%d  (S-class LIE=%d)  %.1fs"
          % (args.mode, total, counts.get("pass", 0), counts.get("refused", 0),
             counts.get("lie", 0), counts.get("unknown", 0), len(lie_s), elapsed))
    print("ratios: fixed=pass/total=%s  fixed_strict=(pass-required_rejection)/total=%s  "
          "resolved=(pass+refused_non_M)/total=%s  "
          "M-class capability refusals listed separately: %d"
          % (report["fixed_ratio"], report["fixed_ratio_strict"],
             report["resolved_ratio"], len(refused_m_class)))
    print("required-rejection PASS (D-018, must_fail cases that correctly refused): %d"
          % len(pass_required_rejection))
    print("build distribution (v3 semantics: analytic=parser, default/occt=OCCT product): %s"
          % ", ".join("%s: total=%d pass=%d refused=%d LIE=%d unknown=%d"
                      % (b, v["total"], v.get("pass", 0), v.get("refused", 0),
                         v.get("lie", 0), v.get("unknown", 0))
                      for b, v in sorted(by_build.items())))
    cov = register_coverage if isinstance(register_coverage, dict) else {}
    for build, blk in sorted((cov.get("per_build") or {}).items()):
        print("register coverage [%s]: %d/%d open registers covered by executed cases"
              % (build, blk.get("covered_open", 0), cov.get("open_register_total", 0)))
    print("S-class LIE: product-default=%s analytic=%s (D-034: hard gate is product-default)"
          % (report["s_lie_count_product_default"], report["s_lie_count_analytic"]))
    if unused_types:
        print("declared-but-unused assertion types: %s" % ", ".join(unused_types))
    # Machine-enforced hard gate (GATE_S_SPEC §3, REVIEW §④-7, D-034): the gate is
    # the shipped product default build's S-class LIE count.  The analytic
    # library-mode residual is printed above and listed in lie_details; it is
    # disclosed, never silently tolerated.
    if not hard_gate_ok:
        if product_default_measured:
            print("HARD GATE FAILED: %d S-class LIE case(s) on the product-default build "
                  "— see lie_details in the report" % s_lie_by_build_family.get("default", 0),
                  file=sys.stderr)
        else:
            print("HARD GATE FAILED: %d S-class LIE case(s); the product-default build was "
                  "not measured in this run (pass --builds analytic,default)"
                  % s_class_lie, file=sys.stderr)
        return 1
    return 0


def main(argv=None):
    parser = argparse.ArgumentParser(description="Gate-S acceptance runner (product-entry only)")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--fast", dest="mode", action="store_const", const="fast",
                       help="fast budget (<=6 min): non-slow cases")
    group.add_argument("--full", dest="mode", action="store_const", const="full",
                       help="full budget (<=40 min): all cases, both builds, exports/MCP/CLI")
    parser.set_defaults(mode="fast")
    parser.add_argument("--json", help="write the machine-readable report to this path")
    parser.add_argument("--builds", default="analytic,occt",
                        help="comma separated builds: analytic (parser, --no-default-features) "
                             "and occt/default (WP-K5 product default = OCCT); `both` in a "
                             "case expands to analytic+default")
    parser.add_argument("--ids", default="", help="comma separated case-id substrings")
    parser.add_argument("--max-cases", type=int, default=0, help="stop after N cases (debug)")
    parser.add_argument("--port-base", type=int, default=18080)
    parser.add_argument("--timeout-scale", type=float, default=1.0)
    parser.add_argument("--binary-default", default=None)
    parser.add_argument("--binary-occt", default=None)
    parser.add_argument("--binary-analytic", default=None)
    parser.add_argument("--tested-source-commit", default=None,
                        help="commit the binaries were built from; recorded as "
                             "`tested_source_commit` so a moving HEAD cannot be confused "
                             "with the measured source")
    parser.add_argument("--cases-dir", default=None,
                        help="corpus directory (default: tools/gate_s/cases); a pilot "
                             "corpus can be scored without touching the frozen one")
    parser.add_argument("--no-coverage", action="store_true")
    parser.add_argument("--list", action="store_true", help="list cases and exit")
    args = parser.parse_args(argv)
    return run(args)


if __name__ == "__main__":
    sys.exit(main())
