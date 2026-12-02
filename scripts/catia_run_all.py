"""Supervisor for the CATIA V5 import scripts: per-part timeout + automatic resume.

The three ``catia_import_*.py`` scripts drive a shared CATIA V5 session over COM.
A single STEP file can wedge CATIA on a modal dialog; the in-process watchdog in
:mod:`catia_run_guard` then dumps all thread stacks and hard-exits the import
process.  This supervisor is what makes that survivable:

1. it launches the import script in ``--resume`` mode (finished parts are
   replayed from ``catia_progress.jsonl`` instead of being re-imported);
2. when the child exits non-zero it reads the journal, collects the parts that
   started but never finished (the watchdog victims), adds them to a ``SKIPPED``
   list and restarts the child with ``--skip-parts`` so the poison part is never
   retried;
3. a skipped part is materialised in the final ``catia_import_report.json`` with
   ``status: "TIMEOUT"`` and an ``error`` that names the timeout - it is never
   silently dropped;
4. it restarts at most ``--max-restarts`` times (once per orphan batch), and if
   the budget is exhausted the remaining killed parts are still recorded as
   ``TIMEOUT``.

Typical usage::

    python scripts/catia_run_all.py --assembly chassis --part-timeout 90 --max-restarts 3
    python scripts/catia_run_all.py --assembly porsche911 --part-timeout 90 --max-restarts 3
    python scripts/catia_run_all.py --assembly turbofan --part-timeout 90 --max-restarts 3

Exit codes
----------
``0``  every part is ``OK`` and every volume gate passed (a fully green report).
``2``  the run finished but at least one part was skipped after the per-part
       timeout (``status: "TIMEOUT"``): the report is a *partial* deliverable.
       Read the report before deciding whether to retry those parts later.
``1``  hard failure: the child could not produce a report, the run did not reach
       the end (``run_complete=false``, e.g. the assembly phase was killed), or
       some non-skipped part is not ``OK`` / failed its volume gate.

``--dry-run`` prints the exact command line(s) that would be executed and
launches nothing (and writes nothing).

CATIA is never quit: the child only closes the documents it opened.  If a modal
dialog is left on screen by a killed attempt, dismiss it in the CATIA window
before the supervisor's next attempt.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time

SCRIPTS_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.dirname(SCRIPTS_DIR)

if SCRIPTS_DIR not in sys.path:
    sys.path.insert(0, SCRIPTS_DIR)

import catia_run_guard as guard  # noqa: E402

ASSEMBLY_SCRIPTS = {
    "chassis": "catia_import_chassis.py",
    "porsche911": "catia_import_porsche911.py",
    "turbofan": "catia_import_turbofan.py",
}

REPORT_PARTS_KEYS = {
    "chassis": "parts",
    "porsche911": "catpart_imports",
    "turbofan": "parts",
}

EXIT_OK = 0
EXIT_HARD = 1
EXIT_PARTIAL = 2


def _num(value) -> str:
    """Render a timeout as ``90`` rather than ``90.0`` for readable command lines."""
    try:
        number = float(value)
    except (TypeError, ValueError):
        return str(value)
    if number.is_integer():
        return str(int(number))
    return "%g" % number


def build_child_command(args, base_dir: str, skip_parts) -> list:
    """Build the exact argv used to launch the assembly's import script."""
    script = os.path.join(SCRIPTS_DIR, ASSEMBLY_SCRIPTS[args.assembly])
    command = [
        args.python,
        script,
        base_dir,
        "--part-timeout",
        _num(args.part_timeout),
        "--phase-timeout",
        _num(args.phase_timeout),
        "--resume",
    ]
    if skip_parts:
        command.extend(["--skip-parts", ",".join(sorted(skip_parts))])
    return command


def _read_report(path: str):
    try:
        with open(path, "r", encoding="utf-8") as handle:
            data = json.load(handle)
    except (OSError, ValueError):
        return None
    return data if isinstance(data, dict) else None


def _journal_orphans(base_dir: str, skipped) -> list:
    journal = guard.ProgressJournal(base_dir, create=False)
    return [part for part in journal.orphaned_parts() if part not in skipped]


def _extract_parts(report, preferred_key: str):
    if not isinstance(report, dict):
        return [], preferred_key
    for key in (preferred_key, "parts", "catpart_imports"):
        if isinstance(report.get(key), list):
            return report[key], key
    return report.setdefault(preferred_key, []), preferred_key


def _run_child(command, child_timeout: float):
    """Run the child; returns ``(returncode|None, timed_out)``."""
    try:
        if child_timeout and float(child_timeout) > 0.0:
            completed = subprocess.run(command, timeout=float(child_timeout))
            return completed.returncode, False
        completed = subprocess.run(command)
        return completed.returncode, False
    except subprocess.TimeoutExpired:
        return None, True
    except OSError as exc:
        print(f"[guard] ERROR: cannot launch the import script: {exc}", file=sys.stderr, flush=True)
        return None, False


def _ensure_timeout_records(report: dict, skipped, timeout_s: float, parts_key: str) -> bool:
    """Guarantee every skipped part appears in the report as ``status="TIMEOUT"``."""
    parts = report.get(parts_key)
    if not isinstance(parts, list):
        parts = []
        report[parts_key] = parts
    present = set()
    for record in parts:
        if not isinstance(record, dict):
            continue
        for key in ("part_number", "step_file", "part", "id"):
            value = record.get(key)
            if value:
                present.add(str(value))
    missing = [part_id for part_id in sorted(skipped) if part_id not in present]
    for part_id in missing:
        parts.append(
            guard.skipped_record(
                {"part_number": part_id, "step_file": None},
                timeout_s,
                reason=(
                    "TIMEOUT: skipped by catia_run_all.py after the per-part watchdog "
                    "killed a previous attempt on this part (--part-timeout {timeout:g}s); "
                    "the part is reported but never re-imported."
                ).format(timeout=float(timeout_s or 0.0)),
            )
        )
    if missing:
        if isinstance(report.get("unique_parts_total"), int):
            report["unique_parts_total"] = max(report["unique_parts_total"], len(parts))
        if "unique_parts_solid_ok" in report:
            report["unique_parts_solid_ok"] = sum(
                1 for record in parts
                if isinstance(record, dict) and record.get("status") == "OK"
            )
        if "volume_mismatch_count" in report:
            report["volume_mismatch_count"] = sum(
                1 for record in parts
                if isinstance(record, dict) and record.get("status") == "VOLUME_MISMATCH"
            )
        if "failed_count" in report:
            report["failed_count"] = sum(
                1 for record in parts
                if isinstance(record, dict)
                and record.get("status") not in ("OK", guard.TIMEOUT_STATUS)
            )
    new_skipped = sorted({str(part) for part in skipped})
    changed = bool(missing) or report.get("skipped_parts") != new_skipped
    report["skipped_parts"] = new_skipped
    return changed


def _evaluate(report: dict, skipped, parts_key: str, report_path: str):
    """Return ``(exit_code, human_reason)``."""
    parts, _key = _extract_parts(report, parts_key)
    timed_out = [
        record for record in parts
        if isinstance(record, dict) and record.get("status") == guard.TIMEOUT_STATUS
    ]
    has_skip = bool(skipped) or bool(timed_out)
    if has_skip:
        return EXIT_PARTIAL, (
            "partial: {count} part(s) skipped after the per-part timeout and reported as "
            "status=TIMEOUT; the report is valid at {path}".format(
                count=max(len(skipped), len(timed_out)), path=report_path
            )
        )
    if not report.get("run_complete"):
        return EXIT_HARD, (
            "hard failure: the import run did not reach the end (run_complete=false); "
            "all finished parts are preserved in {path}".format(path=report_path)
        )
    total = report.get("unique_parts_total")
    if isinstance(total, int) and len(parts) != total:
        return EXIT_HARD, (
            "hard failure: the report lists {actual} parts but the manifest declares "
            "{total}".format(actual=len(parts), total=total)
        )
    bad = [
        record for record in parts
        if isinstance(record, dict)
        and (record.get("status") != "OK" or record.get("volume_pass") is not True)
    ]
    if bad:
        return EXIT_HARD, (
            "hard failure: {count} part(s) are not OK or failed the volume gate "
            "(see {path})".format(count=len(bad), path=report_path)
        )
    return EXIT_OK, "all parts OK and all volume gates passed"


def _parse_args(argv=None):
    parser = argparse.ArgumentParser(
        prog="catia_run_all.py",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        description="Supervised, crash-safe runner for the CATIA V5 import scripts.",
        epilog=(
            "exit codes:\n"
            "  0  every part OK and every volume gate passed\n"
            "  2  partial: at least one part was skipped after the per-part timeout\n"
            "     (reported with status=TIMEOUT, never silently dropped)\n"
            "  1  hard failure: no report, run did not finish, or a non-skipped\n"
            "     part is not OK / failed its volume gate\n"
            "\n"
            "CATIA is never quit; if a killed attempt left a modal dialog on screen,\n"
            "dismiss it before the next attempt."
        ),
    )
    parser.add_argument(
        "--assembly",
        required=True,
        choices=sorted(ASSEMBLY_SCRIPTS),
        help="which assembly to import",
    )
    parser.add_argument(
        "--part-timeout",
        type=float,
        default=guard.DEFAULT_PART_TIMEOUT_S,
        metavar="SECONDS",
        help="per-part hard timeout passed to the child (default %(default)s; <=0 disables)",
    )
    parser.add_argument(
        "--phase-timeout",
        type=float,
        default=guard.DEFAULT_PHASE_TIMEOUT_S,
        metavar="SECONDS",
        help="assembly/unified-STEP phase hard timeout (default %(default)s; <=0 disables)",
    )
    parser.add_argument(
        "--max-restarts",
        type=int,
        default=3,
        metavar="N",
        help="maximum child restarts, one per orphan batch (default %(default)s)",
    )
    parser.add_argument(
        "--assembly-dir",
        default=None,
        metavar="PATH",
        help="export directory (default: <repo>/exports/<assembly>)",
    )
    parser.add_argument(
        "--python",
        default=sys.executable,
        metavar="PATH",
        help="Python interpreter used for the child (default: this interpreter)",
    )
    parser.add_argument(
        "--child-timeout",
        type=float,
        default=0.0,
        metavar="SECONDS",
        help="belt-and-braces wall-clock timeout for the whole child (default 0 = disabled)",
    )
    parser.add_argument(
        "--skip-parts",
        default="",
        metavar="ID,ID,...",
        help="part ids to skip from the very first attempt (reported as TIMEOUT)",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="print the commands that would be executed and launch nothing",
    )
    return parser.parse_args(argv)


def main(argv=None) -> int:
    args = _parse_args(argv)
    base_dir = (
        os.path.abspath(args.assembly_dir)
        if args.assembly_dir
        else os.path.join(REPO_ROOT, "exports", args.assembly)
    )
    report_path = os.path.join(base_dir, guard.REPORT_FILENAME)
    journal_path = os.path.join(base_dir, guard.JOURNAL_FILENAME)
    skipped = guard.parse_skip_parts(args.skip_parts)
    max_runs = 1 + max(0, int(args.max_restarts))

    if args.dry_run:
        command = build_child_command(args, base_dir, skipped)
        print(
            "[dry-run] assembly={assembly} base_dir={base_dir} part_timeout={part}s "
            "phase_timeout={phase}s max_restarts={restarts}".format(
                assembly=args.assembly,
                base_dir=base_dir,
                part=_num(args.part_timeout),
                phase=_num(args.phase_timeout),
                restarts=args.max_restarts,
            ),
            flush=True,
        )
        print(f"[dry-run] would run: {subprocess.list2cmdline(command)}", flush=True)
        print(
            "[dry-run] on a non-zero exit the supervisor would read "
            f"{journal_path}, append the orphaned part ids to --skip-parts and "
            f"restart (up to {args.max_restarts} times); no child process was launched "
            "and no files were written.",
            flush=True,
        )
        return EXIT_OK

    print(
        "[guard] assembly={assembly} base_dir={base_dir} part_timeout={part}s "
        "phase_timeout={phase}s max_restarts={restarts} report={report}".format(
            assembly=args.assembly,
            base_dir=base_dir,
            part=_num(args.part_timeout),
            phase=_num(args.phase_timeout),
            restarts=args.max_restarts,
            report=report_path,
        ),
        flush=True,
    )

    runs = 0
    last_rc = None
    while runs < max_runs:
        runs += 1
        command = build_child_command(args, base_dir, skipped)
        print(
            f"[guard] run {runs}/{max_runs} (skipped={sorted(skipped) or '-'})",
            flush=True,
        )
        print(f"[guard] cmd: {subprocess.list2cmdline(command)}", flush=True)
        started = time.time()
        last_rc, child_timed_out = _run_child(command, args.child_timeout)
        elapsed = time.time() - started
        report = _read_report(report_path)
        orphans = _journal_orphans(base_dir, skipped)
        run_complete = bool(report.get("run_complete")) if report else False
        print(
            "[guard] child rc={rc}{timed_out} elapsed={elapsed:.1f}s report={has_report} "
            "run_complete={complete} orphaned={orphans}".format(
                rc=last_rc,
                timed_out=" (child-timeout)" if child_timed_out else "",
                elapsed=elapsed,
                has_report="yes" if report is not None else "no",
                complete=run_complete,
                orphans=orphans or "-",
            ),
            flush=True,
        )
        if last_rc == 0:
            break
        if orphans and runs < max_runs:
            skipped.update(orphans)
            print(
                "[guard] the watchdog killed {count} part(s); restarting and skipping: "
                "{parts}".format(count=len(orphans), parts=", ".join(orphans)),
                flush=True,
            )
            print(
                "[guard] hint: dismiss any CATIA modal dialog before the next attempt; "
                "CATIA is never quit by this harness.",
                flush=True,
            )
            continue
        if not orphans and report is not None and not run_complete and runs < max_runs:
            print(
                "[guard] run did not reach the end (phase watchdog or crash); retrying "
                "with --resume (finished parts are replayed, not re-imported).",
                flush=True,
            )
            continue
        break

    remaining = _journal_orphans(base_dir, skipped)
    if remaining:
        skipped.update(remaining)
        print(
            "[guard] restart budget exhausted; recording the remaining killed part(s) as "
            "TIMEOUT: {parts}".format(parts=", ".join(remaining)),
            flush=True,
        )

    report = _read_report(report_path)
    if report is None:
        print(
            "[guard] FATAL: no valid report at {path}; the child never completed a part. "
            "Inspect {journal} and the stack dump on stderr.".format(
                path=report_path, journal=journal_path
            ),
            file=sys.stderr,
            flush=True,
        )
        return EXIT_HARD

    parts_key = REPORT_PARTS_KEYS[args.assembly]
    if _ensure_timeout_records(report, skipped, args.part_timeout, parts_key):
        guard.write_json_atomic(report_path, report)

    code, reason = _evaluate(report, skipped, parts_key, report_path)
    parts, _key = _extract_parts(report, parts_key)
    print(
        "[guard] report={path} run_complete={complete} parts={count} skipped={skipped}".format(
            path=report_path,
            complete=bool(report.get("run_complete")),
            count=len(parts),
            skipped=sorted(skipped) or "-",
        ),
        flush=True,
    )
    print(f"[guard] RESULT: {reason} (exit {code})", flush=True)
    return code


if __name__ == "__main__":
    sys.exit(main())
