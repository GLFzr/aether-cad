#!/usr/bin/env python
"""Gate-S proven-red collector.

Given a commit sha and a Gate-S case id, run that one case against the product
binary built **from that commit** and record the observed output as JSON:

  python tools/gate_s/proven_red.py --commit 0f8e5cc --case C-S04-eval-failure-200

Exit codes of *this* tool:
  0  the case is GREEN at that commit (pass/refused) -> NOT proven-red
  1  the case is RED at that commit (lie/unknown)   -> proven-red recorded
  2  the collector itself could not run (bad case id, build failure, port busy, ...)

Commit handling:
  * when --commit resolves to the current HEAD and the tracked product sources are
    clean, the already-built binary (target/debug or target/occt-feat/debug) is
    used directly;
  * otherwise a detached `git worktree` is created under
    target/proven_red/<sha>/worktree and the product binary is compiled there with
    its own CARGO_TARGET_DIR (`-j 1`).  That is a cold build: allow minutes.  The
    worktree is removed afterwards unless --keep-worktree is passed.

Red lines this tool honours: it never edits source, never commits, never checks
out the main worktree, and it talks to the built binary only through the shipped
HTTP/MCP/CLI product entry points.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import driver  # noqa: E402
import model  # noqa: E402

REPO = driver.REPO
CASES_DIR = os.path.join(HERE, "cases")
EVIDENCE_DIR = os.path.join(REPO, "docs", "evidence", "gate_s")
WORK_ROOT = os.path.join(REPO, "target", "proven_red")


def run_git(args, cwd=REPO, check=True):
    proc = subprocess.run(["git"] + args, cwd=cwd, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, timeout=300)
    if check and proc.returncode != 0:
        raise RuntimeError("git %s failed: %s" % (" ".join(args),
                                                  proc.stderr.decode("utf-8", "replace")[:800]))
    return proc.stdout.decode("utf-8", "replace").strip()


def resolve_commit(commit):
    return run_git(["rev-parse", "--verify", commit + "^{commit}"])


def product_sources_clean():
    out = run_git(["status", "--porcelain", "--", "crates", "apps"], check=False)
    return out.strip() == ""


def current_binary(build):
    return driver.DEFAULT_BINARIES[build]


def build_worktree_binary(commit, build, log_path, keep):
    os.makedirs(WORK_ROOT, exist_ok=True)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    slot = os.path.join(WORK_ROOT, "%s-%s-%s" % (commit[:8], build, stamp))
    worktree = os.path.join(slot, "worktree")
    target = os.path.join(slot, "target")
    os.makedirs(slot, exist_ok=True)
    run_git(["worktree", "add", "--detach", worktree, commit])
    env = dict(os.environ)
    cargo_bin = os.path.join(os.path.expanduser("~"), ".cargo", "bin")
    if os.path.isdir(cargo_bin):
        env["PATH"] = cargo_bin + os.pathsep + env.get("PATH", "")
    env["CARGO_TARGET_DIR"] = target
    tmp = os.path.join(REPO, "target", "proven_red_tmp")
    os.makedirs(tmp, exist_ok=True)
    env["TMP"] = tmp
    env["TEMP"] = tmp
    occt = os.path.join(REPO, "target", "occt-prebuilt",
                        "occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD")
    if os.path.isdir(occt):
        env["OCCT_ROOT"] = occt
    cmd = ["cargo", "build", "-j", "1", "-p", "aether-app"]
    if build == "analytic":
        # WP-K5 / D-032: the parser build is now explicit (product default = OCCT).
        cmd.append("--no-default-features")
    elif build == "occt":
        # legacy label: the product default build already includes occt after WP-K5
        cmd.append("--features")
        cmd.append("occt")
    started = time.time()
    with open(log_path, "wb") as log:
        proc = subprocess.run(cmd, cwd=worktree, env=env, stdout=log, stderr=subprocess.STDOUT)
    secs = time.time() - started
    if proc.returncode != 0:
        tail = ""
        try:
            with open(log_path, "rb") as fh:
                data = fh.read()[-4000:]
            tail = data.decode("utf-8", "replace")
        except OSError:
            pass
        raise RuntimeError("cargo build failed in worktree (log %s):\n%s" % (log_path, tail))
    binary = os.path.join(target, "debug", "aether-app.exe")
    if not os.path.isfile(binary):
        raise RuntimeError("build produced no binary at %s" % binary)
    return {"binary": binary, "worktree": worktree, "target": target,
            "slot": slot, "build_secs": round(secs, 1)}


def cleanup_worktree(worktree):
    try:
        run_git(["worktree", "remove", "--force", worktree], check=False)
    except Exception:  # noqa: BLE001
        pass


def summarise(record):
    failed = [a for a in record.get("assertions") or [] if not a.get("ok")]
    parts = []
    for assertion in failed[:6]:
        parts.append("%s: observed=%s expected=%s"
                     % (assertion["type"],
                        json.dumps(assertion.get("observed"), ensure_ascii=False)[:180],
                        json.dumps(assertion.get("expected"), ensure_ascii=False)[:120]))
    if not parts:
        parts = [record.get("reason") or ""]
    step_bits = []
    for step in record.get("steps") or []:
        bit = "%s" % step.get("op")
        if step.get("kind"):
            bit += ":" + step["kind"]
        if step.get("name"):
            bit += ":" + step["name"]
        if step.get("http") is not None:
            bit += " http=%s" % step["http"]
        if step.get("bytes") is not None:
            bit += " bytes=%s" % step["bytes"]
        if step.get("snapshot_count") is not None:
            bit += " snaps=%s" % step["snapshot_count"]
        if step.get("error_text"):
            bit += " error=%s" % str(step["error_text"])[:120]
        step_bits.append(bit)
    text = ("[%s] %s @ %s (%s): %s | %s"
            % (record["verdict"].upper(), record["case_id"], record["commit"][:12],
               record["build"], record.get("reason") or "", " ; ".join(parts)))
    if step_bits:
        text += " || steps: " + " -> ".join(step_bits)
    return text


def pick_case(case_id):
    cases = model.load_cases(CASES_DIR)
    for case in cases:
        if case["id"] == case_id:
            return case
    raise SystemExit("unknown case id %r (see python tools/gate_s/run.py --list)" % case_id)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Gate-S proven-red collector")
    parser.add_argument("--commit", required=True, help="commit sha to run the case at")
    parser.add_argument("--case", required=True, dest="case_id", help="Gate-S case id")
    parser.add_argument("--build", default=None, help="default|occt (default: the case's own build)")
    parser.add_argument("--binary", action="append", default=None, metavar="BUILD=PATH",
                        help="reuse an already-built product binary for one build label instead "
                             "of compiling the commit, e.g. "
                             "--binary default=target/gate_s_bin/0f8e5cc/aether-app-default.exe "
                             "(WP-X1 negative controls: the preserved pre-fix build). The "
                             "collector records binary_source='--binary override' and does NOT "
                             "claim to have verified that binary's source commit.")
    parser.add_argument("--out", default=None, help="JSON output path")
    parser.add_argument("--port", type=int, default=None)
    parser.add_argument("--timeout-scale", type=float, default=1.0)
    parser.add_argument("--keep-worktree", action="store_true")
    args = parser.parse_args(argv)

    case = pick_case(args.case_id)
    build = args.build
    if build is None:
        build = "occt" if case.get("build") == "occt" else "default"
    commit = resolve_commit(args.commit)
    head = resolve_commit("HEAD")
    os.makedirs(EVIDENCE_DIR, exist_ok=True)
    os.makedirs(WORK_ROOT, exist_ok=True)
    log_path = os.path.join(WORK_ROOT, "build_%s_%s.log" % (commit[:8], build))
    started = time.time()
    info = {"case_id": case["id"], "commit": commit, "commit_input": args.commit,
            "build": build, "head": head, "started_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
            "cargo_log": os.path.relpath(log_path, REPO).replace("\\", "/")}
    worktree = None
    binary_overrides = {}
    for item in args.binary or []:
        label, _, path = item.partition("=")
        if not _ or not label or not path:
            print("bad --binary %r (expected BUILD=PATH)" % (item,), file=sys.stderr)
            return 2
        binary_overrides[label] = path
    try:
        if build in binary_overrides:
            binary = binary_overrides[build]
            if not os.path.isfile(binary):
                raise RuntimeError("--binary override for build %r is not a file: %s"
                                   % (build, binary))
            info["binary_source"] = "--binary override (preserved build supplied by caller)"
            info["binary_override"] = os.path.relpath(binary, REPO).replace("\\", "/")
            info["build_secs"] = 0
        elif commit == head and product_sources_clean() and os.path.isfile(current_binary(build)):
            binary = current_binary(build)
            info["binary_source"] = "current target (commit == HEAD, product sources clean)"
            info["build_secs"] = 0
        else:
            built = build_worktree_binary(commit, build, log_path, args.keep_worktree)
            binary = built["binary"]
            worktree = built["worktree"]
            info["binary_source"] = "detached worktree build"
            info["build_secs"] = built["build_secs"]
            info["worktree"] = os.path.relpath(worktree, REPO).replace("\\", "/")
        info["binary"] = {
            "path": binary,
            "sha256": driver.sha256_file(binary),
            "bytes": os.path.getsize(binary),
        }
        port = args.port
        if port is None:
            port = 18200
            for candidate in range(port, port + 60):
                if driver.port_free(candidate):
                    port = candidate
                    break
        log_dir = os.path.join(WORK_ROOT, "logs")
        server = driver.Server(build, binary, port, log_dir, args.timeout_scale)
        server.start()
        try:
            runner = driver.CaseRunner(server, REPO, build, log_dir, args.timeout_scale, binary=binary)
            obs = runner.run(case)
            verdict = model.judge(case, obs)
        finally:
            server.stop()
        record = {
            "case_id": case["id"],
            "commit": commit,
            "build": build,
            "binary": info["binary"],
            "verdict": verdict["verdict"],
            "reason": verdict.get("reason"),
            "assertions": verdict.get("assertions") or [],
            "steps": [
                {k: v for k, v in step.items()
                 if k in ("op", "kind", "name", "http", "bytes", "secs", "label",
                          "snapshot_count", "error_text", "exit_code", "model")}
                for step in (obs.get("steps") or [])],
            "total_secs": round(obs.get("total_secs", 0.0), 3),
            "proven_red": verdict["verdict"] in ("lie", "unknown"),
            "elapsed_secs": round(time.time() - started, 2),
            "finished_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        }
        record["output_summary"] = summarise(record)
        info.update({k: record[k] for k in ("verdict", "proven_red", "output_summary",
                                            "total_secs", "elapsed_secs", "assertions",
                                            "finished_at")})
        info["steps"] = record["steps"]
        out = args.out
        if out is None:
            out = os.path.join(EVIDENCE_DIR, "proven_red_%s.json" % case["id"])
        elif not os.path.isabs(out):
            out = os.path.join(REPO, out)
        os.makedirs(os.path.dirname(out), exist_ok=True)
        with open(out, "w", encoding="utf-8") as fh:
            json.dump(info, fh, indent=1, ensure_ascii=False)
        print(record["output_summary"])
        print("exit_code=%d (0 green, 1 red/proven-red, 2 collector failure)"
              % (1 if record["proven_red"] else 0))
        print("wrote %s" % os.path.relpath(out, REPO).replace("\\", "/"))
        return 1 if record["proven_red"] else 0
    except Exception as exc:  # noqa: BLE001 - collector failure is reported, not hidden
        info["collector_error"] = repr(exc)
        info["elapsed_secs"] = round(time.time() - started, 2)
        out = args.out or os.path.join(EVIDENCE_DIR, "proven_red_%s.json" % case["id"])
        if not os.path.isabs(out):
            out = os.path.join(REPO, out)
        os.makedirs(os.path.dirname(out), exist_ok=True)
        with open(out, "w", encoding="utf-8") as fh:
            json.dump(info, fh, indent=1, ensure_ascii=False)
        print("[COLLECTOR FAILURE] %r" % (exc,), file=sys.stderr)
        print("wrote %s" % os.path.relpath(out, REPO).replace("\\", "/"))
        return 2
    finally:
        if worktree and not args.keep_worktree:
            cleanup_worktree(worktree)


if __name__ == "__main__":
    sys.exit(main())
