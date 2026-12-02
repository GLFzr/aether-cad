"""Tests for the crash-safe CATIA harness (``catia_run_guard`` / ``catia_run_all``).

Everything here runs without CATIA and without ``win32com``: the journal, the
atomic report writer and the watchdog are pure Python, and the import scripts are
only byte-compiled / text-inspected (never imported, which would import
``win32com``).

The hard-timeout test spawns a real child process that sleeps inside
``part_guard(..., timeout_s=1)``.  The child must die after ~1 s with the
faulthandler stack dump on stderr (exit code 1) and leave a journal with an
orphaned part - that is the actual proof that a blocked COM call cannot hang the
run forever.

Run with::

    python -m unittest discover -s scripts/tests -v
"""

from __future__ import annotations

import contextlib
import importlib
import io
import json
import os
import py_compile
import subprocess
import sys
import tempfile
import time
import types
import unittest
from unittest import mock

SCRIPTS_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if SCRIPTS_DIR not in sys.path:
    sys.path.insert(0, SCRIPTS_DIR)

import catia_audit_common  # noqa: E402
import catia_run_all  # noqa: E402
import catia_run_guard as guard  # noqa: E402

IMPORT_SCRIPTS = (
    "catia_import_chassis.py",
    "catia_import_porsche911.py",
    "catia_import_turbofan.py",
)

# Child program for the hard-timeout test: sys.argv[1] = journal dir,
# sys.argv[2] = scripts dir (on sys.path).  The child must be hard-killed by the
# watchdog before ``time.sleep(5)`` returns.
HANGING_CHILD = r"""
import sys
import time

sys.path.insert(0, sys.argv[2])
import catia_run_guard as guard

journal = guard.ProgressJournal(sys.argv[1])
with guard.part_guard(journal, "PART-HANG", 1.0):
    time.sleep(5.0)
print("NOT-REACHED")
"""


class TempDirTestCase(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = self._tmp.name
        self.addCleanup(self._tmp.cleanup)

    def _journal(self, base_dir=None):
        """Create a journal and guarantee its file handle is closed before cleanup."""
        journal = guard.ProgressJournal(base_dir or self.tmp)
        self.addCleanup(journal.close)
        return journal


class ParseSkipPartsTests(unittest.TestCase):
    def test_parses_comma_list_and_strips(self):
        self.assertEqual(guard.parse_skip_parts(" A, B ,,C "), {"A", "B", "C"})

    def test_empty_and_none(self):
        self.assertEqual(guard.parse_skip_parts(""), set())
        self.assertEqual(guard.parse_skip_parts(None), set())
        self.assertEqual(guard.parse_skip_parts([",", " "]), {","})
        self.assertEqual(guard.parse_skip_parts(["", "  ", "P1"]), {"P1"})


class ProgressJournalTests(TempDirTestCase):
    def test_append_flush_completed_and_orphaned_round_trip(self):
        journal = self._journal()
        journal.part_start("P1")
        journal.part_finish("P1", "OK", {"part_number": "P1", "status": "OK"}, 1.25)
        journal.part_start("P2")  # killed by the watchdog: never finished
        journal.part_start("P3")
        journal.part_finish("P3", "FAIL", {"part_number": "P3", "status": "FAIL"}, 0.5)
        journal.part_start("P4")  # in flight
        journal.phase(guard.PHASE_ASSEMBLY)

        # Everything must already be on disk without closing the journal.
        with open(journal.path, "r", encoding="utf-8") as handle:
            lines = [json.loads(line) for line in handle if line.strip()]
        self.assertEqual(len(lines), 7)
        self.assertEqual(lines[0]["event"], "part_start")
        self.assertEqual(lines[0]["part"], "P1")
        self.assertIsInstance(lines[0]["ts"], float)

        fresh = guard.ProgressJournal(self.tmp, create=False)
        self.assertEqual(fresh.completed_parts(), {"P1", "P3"})
        self.assertEqual(fresh.orphaned_parts(), ["P2", "P4"])
        self.assertEqual(fresh.finish_records()["P1"]["status"], "OK")
        self.assertTrue(
            any(event.get("event") == "phase" and event.get("name") == "assembly"
                for event in fresh.read_events())
        )

    def test_finished_part_is_not_orphaned_even_with_duplicate_events(self):
        journal = self._journal()
        journal.part_start("P1")
        journal.part_start("P1")
        journal.part_finish("P1", "TIMEOUT", {"status": "TIMEOUT"}, 0.0)
        self.assertEqual(journal.orphaned_parts(), [])
        self.assertEqual(journal.completed_parts(), {"P1"})

    def test_truncated_last_line_does_not_break_the_journal(self):
        journal = self._journal()
        journal.part_start("P1")
        journal.part_finish("P1", "OK", {"status": "OK"}, 0.1)
        journal.close()
        with open(journal.path, "a", encoding="utf-8") as handle:
            # Simulate a hard kill in the middle of the next line.
            handle.write('{"event": "part_start", "part": "P2", "ts":')
        events = journal.read_events()
        self.assertEqual(len(events), 2)
        self.assertEqual(journal.completed_parts(), {"P1"})
        self.assertEqual(journal.orphaned_parts(), [])

    def test_missing_journal_reads_as_empty(self):
        missing = guard.ProgressJournal(os.path.join(self.tmp, "nope"), create=False)
        self.assertEqual(missing.read_events(), [])
        self.assertEqual(missing.orphaned_parts(), [])
        self.assertFalse(os.path.exists(missing.path))


class AtomicJsonTests(TempDirTestCase):
    def test_writes_valid_json_without_leaving_tmp_file(self):
        path = os.path.join(self.tmp, "nested", "catia_import_report.json")
        guard.write_json_atomic(path, {"run_complete": False, "parts": []})
        with open(path, "r", encoding="utf-8") as handle:
            self.assertEqual(json.load(handle), {"run_complete": False, "parts": []})
        leftovers = [name for name in os.listdir(os.path.dirname(path)) if name.endswith(".tmp")]
        self.assertEqual(leftovers, [])

    def test_replaces_existing_file_atomically(self):
        path = os.path.join(self.tmp, "report.json")
        guard.write_json_atomic(path, {"generation": 1})
        guard.write_json_atomic(path, {"generation": 2})
        with open(path, "r", encoding="utf-8") as handle:
            self.assertEqual(json.load(handle), {"generation": 2})
        self.assertEqual(
            [name for name in os.listdir(self.tmp) if name.endswith(".tmp")], []
        )


def _summary_from_parts(parts):
    return {
        "unique_parts_solid_ok": sum(1 for r in parts if r.get("status") == "OK"),
        "volume_mismatch_count": sum(
            1 for r in parts if r.get("status") == "VOLUME_MISMATCH"
        ),
    }


class ReportAccumulatorTests(TempDirTestCase):
    def _accumulator(self, **kwargs):
        return guard.ReportAccumulator(
            os.path.join(self.tmp, "catia_import_report.json"),
            fields={"unique_parts_total": 2},
            summary_fn=_summary_from_parts,
            **kwargs,
        )

    def test_partial_report_is_valid_and_flags_incomplete_run(self):
        journal = self._journal()
        accumulator = self._accumulator(journal=journal)
        accumulator.write_partial()
        accumulator.add_part({"part_number": "P1", "status": "OK", "volume_pass": True})

        with open(accumulator.path, "r", encoding="utf-8") as handle:
            data = json.load(handle)
        self.assertFalse(data["run_complete"])
        self.assertEqual(data["orphaned_parts"], [])
        self.assertEqual(data["unique_parts_total"], 2)
        self.assertEqual(data["unique_parts_solid_ok"], 1)
        self.assertEqual(len(data["parts"]), 1)

    def test_in_flight_part_appears_as_orphaned_in_partial_report(self):
        journal = self._journal()
        accumulator = self._accumulator(journal=journal)
        journal.part_start("P2")
        accumulator.add_part({"part_number": "P1", "status": "OK", "volume_pass": True})
        with open(accumulator.path, "r", encoding="utf-8") as handle:
            data = json.load(handle)
        self.assertFalse(data["run_complete"])
        self.assertEqual(data["orphaned_parts"], ["P2"])

    def test_final_report_sets_run_complete_and_empty_orphans(self):
        journal = self._journal()
        accumulator = self._accumulator(journal=journal)
        journal.part_start("P2")
        journal.part_finish("P2", "OK", {"status": "OK"}, 0.1)
        accumulator.add_part({"part_number": "P2", "status": "OK", "volume_pass": True})
        payload = accumulator.write_final()
        self.assertTrue(payload["run_complete"])
        self.assertEqual(payload["orphaned_parts"], [])
        with open(accumulator.path, "r", encoding="utf-8") as handle:
            self.assertTrue(json.load(handle)["run_complete"])

    def test_skipped_parts_are_named_in_the_report(self):
        accumulator = self._accumulator(skipped_parts={"BAD-STEP"})
        payload = accumulator.write_final()
        self.assertEqual(payload["skipped_parts"], ["BAD-STEP"])

    def test_timeout_record_names_the_timeout(self):
        record = guard.skipped_record(
            {"part_number": "P9", "step_file": "p9.stp", "status": "FAIL"}, 90
        )
        self.assertEqual(record["status"], guard.TIMEOUT_STATUS)
        self.assertIn("TIMEOUT", record["error"])
        self.assertIn("90", record["error"])
        self.assertTrue(record["skipped"])


class PartGuardTests(TempDirTestCase):
    def test_success_writes_start_and_finish(self):
        journal = self._journal()
        with guard.part_guard(journal, "P1", 1.0) as part:
            self.assertTrue(part.enabled)
            part.set_record({"part_number": "P1", "status": "PARTIAL_HB"})
        self.assertEqual(journal.completed_parts(), {"P1"})
        self.assertEqual(journal.orphaned_parts(), [])
        self.assertEqual(journal.finish_records()["P1"]["status"], "PARTIAL_HB")

    def test_success_cancels_the_watchdog(self):
        """If the watchdog were not cancelled this test process would die ~1 s later."""
        journal = self._journal()
        with guard.part_guard(journal, "P1", 1.0) as part:
            time.sleep(0.05)
            part.set_record({"status": "OK"})
        # Wait past the original deadline: surviving this proves the timer is gone.
        deadline = time.monotonic() + 1.3
        while time.monotonic() < deadline:
            time.sleep(0.02)
        self.assertEqual(journal.completed_parts(), {"P1"})
        self.assertEqual(journal.finish_records()["P1"]["status"], "OK")

    def test_timeout_le_zero_disables_the_watchdog(self):
        journal = self._journal()
        with guard.part_guard(journal, "P1", 0) as part:
            self.assertFalse(part.enabled)
            time.sleep(0.02)
            part.set_status("OK")
        self.assertEqual(journal.completed_parts(), {"P1"})

    def test_exception_still_writes_finish_and_is_not_suppressed(self):
        journal = self._journal()
        with self.assertRaises(RuntimeError):
            with guard.part_guard(journal, "P1", 1.0):
                raise RuntimeError("COM exploded")
        self.assertEqual(journal.completed_parts(), {"P1"})
        # Status was not set by the block, so the guard records ERROR.
        self.assertEqual(journal.finish_records()["P1"], None)
        events = journal.read_events()
        self.assertEqual(events[-1]["status"], "ERROR")


class WatchdogArmTests(unittest.TestCase):
    """The phase watchdog uses the same arm/disarm primitives as part_guard."""

    def test_disabled_timeout_does_not_arm(self):
        self.assertFalse(guard.arm_hard_timeout(0))
        self.assertFalse(guard.arm_hard_timeout(-5))

    def test_arm_then_disarm_cancels_the_timer(self):
        self.assertTrue(guard.arm_hard_timeout(1.0))
        guard.disarm_hard_timeout()
        # Surviving past the 1 s deadline proves the phase watchdog was cancelled.
        deadline = time.monotonic() + 1.2
        while time.monotonic() < deadline:
            time.sleep(0.02)

    def test_hard_timeout_context_manager_arms_and_disarms(self):
        with guard.hard_timeout(1.0) as armed:
            self.assertTrue(armed)
        deadline = time.monotonic() + 0.2
        while time.monotonic() < deadline:
            time.sleep(0.02)


class HardTimeoutChildProcessTests(TempDirTestCase):
    """The real proof: a hung (COM-like) call is killed by the watchdog."""

    def test_hung_child_is_hard_exited_by_the_watchdog(self):
        started = time.monotonic()
        completed = subprocess.run(
            [sys.executable, "-c", HANGING_CHILD, self.tmp, SCRIPTS_DIR],
            capture_output=True,
            text=True,
            timeout=30,
        )
        elapsed = time.monotonic() - started
        print(
            f"\n[hard-timeout] child exited rc={completed.returncode} after {elapsed:.2f}s "
            f"(watchdog was set to 1.0s, sleep was 5.0s)"
        )
        # The watchdog calls _exit(1) after dumping all thread stacks to stderr.
        self.assertEqual(completed.returncode, 1, msg=completed.stderr[-2000:])
        self.assertNotIn("NOT-REACHED", completed.stdout)
        self.assertIn("Timeout (0:00:01)!", completed.stderr)
        self.assertIn("Thread 0x", completed.stderr)
        self.assertIn('File "<string>", line', completed.stderr)
        # Spawn + 1.0s watchdog + Windows scheduling headroom.
        self.assertGreaterEqual(elapsed, 0.8)
        self.assertLess(elapsed, 4.0)

        # The journal on disk proves the part is an orphan the supervisor can skip.
        journal = guard.ProgressJournal(self.tmp, create=False)
        self.assertEqual(journal.orphaned_parts(), ["PART-HANG"])
        self.assertEqual(journal.completed_parts(), set())
        self.assertIsNone(journal.finish_records().get("PART-HANG"))


class RunAllDryRunTests(TempDirTestCase):
    def _run(self, *extra):
        return subprocess.run(
            [
                sys.executable,
                os.path.join(SCRIPTS_DIR, "catia_run_all.py"),
                "--assembly",
                "chassis",
                "--assembly-dir",
                self.tmp,
                "--part-timeout",
                "90",
                "--max-restarts",
                "3",
                "--dry-run",
                *extra,
            ],
            capture_output=True,
            text=True,
            timeout=60,
        )

    def test_dry_run_prints_commands_and_launches_nothing(self):
        completed = self._run()
        self.assertEqual(completed.returncode, 0, msg=completed.stderr)
        output = completed.stdout
        self.assertIn("[dry-run]", output)
        self.assertIn("catia_import_chassis.py", output)
        self.assertIn("--part-timeout 90", output)
        self.assertIn("--resume", output)
        self.assertIn("would run:", output)
        # Absolutely nothing may be written or launched.
        self.assertEqual(os.listdir(self.tmp), [])

    def test_dry_run_passes_the_initial_skip_list(self):
        completed = self._run("--skip-parts", "P1,P2")
        self.assertEqual(completed.returncode, 0, msg=completed.stderr)
        self.assertIn("--skip-parts P1,P2", completed.stdout)

    def test_help_documents_exit_codes(self):
        completed = subprocess.run(
            [sys.executable, os.path.join(SCRIPTS_DIR, "catia_run_all.py"), "--help"],
            capture_output=True,
            text=True,
            timeout=60,
        )
        self.assertEqual(completed.returncode, 0, msg=completed.stderr)
        self.assertIn("exit codes:", completed.stdout)
        self.assertIn("2  partial", completed.stdout)
        self.assertIn("--max-restarts", completed.stdout)


class RunAllLogicTests(TempDirTestCase):
    def test_all_green_report_exits_zero(self):
        report = {
            "run_complete": True,
            "unique_parts_total": 2,
            "parts": [
                {"part_number": "P1", "status": "OK", "volume_pass": True},
                {"part_number": "P2", "status": "OK", "volume_pass": True},
            ],
        }
        code, _reason = catia_run_all._evaluate(report, set(), "parts", "r.json")
        self.assertEqual(code, catia_run_all.EXIT_OK)

    def test_skipped_part_is_partial_exit_two(self):
        report = {
            "run_complete": True,
            "unique_parts_total": 2,
            "parts": [
                {"part_number": "P1", "status": "OK", "volume_pass": True},
                {"part_number": "P2", "status": guard.TIMEOUT_STATUS, "volume_pass": False},
            ],
        }
        code, _reason = catia_run_all._evaluate(report, {"P2"}, "parts", "r.json")
        self.assertEqual(code, catia_run_all.EXIT_PARTIAL)

    def test_unfinished_run_is_hard_failure(self):
        report = {"run_complete": False, "unique_parts_total": 2, "parts": []}
        code, _reason = catia_run_all._evaluate(report, set(), "parts", "r.json")
        self.assertEqual(code, catia_run_all.EXIT_HARD)

    def test_non_ok_part_without_skip_is_hard_failure(self):
        report = {
            "run_complete": True,
            "unique_parts_total": 1,
            "parts": [{"part_number": "P1", "status": "VOLUME_MISMATCH", "volume_pass": False}],
        }
        code, _reason = catia_run_all._evaluate(report, set(), "parts", "r.json")
        self.assertEqual(code, catia_run_all.EXIT_HARD)

    def test_ensure_timeout_records_materialises_missing_skipped_part(self):
        report = {
            "run_complete": True,
            "unique_parts_total": 2,
            "unique_parts_solid_ok": 1,
            "volume_mismatch_count": 0,
            "parts": [{"part_number": "P1", "status": "OK", "volume_pass": True}],
        }
        changed = catia_run_all._ensure_timeout_records(report, {"P2"}, 90, "parts")
        self.assertTrue(changed)
        self.assertEqual(len(report["parts"]), 2)
        timeout_record = report["parts"][1]
        self.assertEqual(timeout_record["status"], guard.TIMEOUT_STATUS)
        self.assertIn("TIMEOUT", timeout_record["error"])
        self.assertEqual(report["unique_parts_solid_ok"], 1)
        self.assertEqual(report["skipped_parts"], ["P2"])

    def test_ensure_timeout_records_is_idempotent_when_already_present(self):
        report = {
            "run_complete": True,
            "unique_parts_total": 1,
            "unique_parts_solid_ok": 0,
            "volume_mismatch_count": 0,
            "skipped_parts": ["P2"],
            "parts": [{"part_number": "P2", "status": guard.TIMEOUT_STATUS}],
        }
        changed = catia_run_all._ensure_timeout_records(report, {"P2"}, 90, "parts")
        self.assertFalse(changed)
        self.assertEqual(len(report["parts"]), 1)


# Fake import child for the supervisor integration test: first attempt leaves
# part "P2" orphaned (as the watchdog would), the restart receives
# ``--skip-parts P2`` and finishes the run with an explicit TIMEOUT record.
FAKE_CHILD = r"""
import json
import os
import sys

base_dir = sys.argv[1]
argv = sys.argv[2:]
skip = []
for index, token in enumerate(argv):
    if token == "--skip-parts" and index + 1 < len(argv):
        skip = [part for part in argv[index + 1].split(",") if part]

journal_path = os.path.join(base_dir, "catia_progress.jsonl")
report_path = os.path.join(base_dir, "catia_import_report.json")


def event(payload):
    with open(journal_path, "a", encoding="utf-8") as handle:
        handle.write(json.dumps(payload) + "\n")


parts = []
if os.path.exists(report_path):
    with open(report_path, "r", encoding="utf-8") as handle:
        parts = json.load(handle).get("parts", [])

if not skip:
    event({"event": "part_start", "part": "P1", "ts": 1.0})
    event({"event": "part_finish", "part": "P1", "status": "OK",
           "record": {"part_number": "P1", "status": "OK", "volume_pass": True},
           "elapsed_s": 0.1})
    parts.append({"part_number": "P1", "status": "OK", "volume_pass": True})
    event({"event": "part_start", "part": "P2", "ts": 1.1})  # killed: no finish
    with open(report_path, "w", encoding="utf-8") as handle:
        json.dump({"run_complete": False, "unique_parts_total": 2,
                   "unique_parts_solid_ok": 1, "volume_mismatch_count": 0,
                   "parts": parts, "orphaned_parts": ["P2"]}, handle)
    sys.exit(1)

if "P2" not in skip:
    sys.exit(3)

event({"event": "part_start", "part": "P2", "ts": 2.0})
event({"event": "part_finish", "part": "P2", "status": "TIMEOUT",
       "record": {"part_number": "P2", "status": "TIMEOUT",
                  "error": "TIMEOUT: part exceeded --part-timeout 1s; skipped",
                  "volume_pass": False}, "elapsed_s": 0.0})
parts = [part for part in parts if part.get("part_number") != "P2"]
parts.append({"part_number": "P2", "status": "TIMEOUT", "volume_pass": False,
              "error": "TIMEOUT: part exceeded --part-timeout 1s; skipped"})
with open(report_path, "w", encoding="utf-8") as handle:
    json.dump({"run_complete": True, "unique_parts_total": 2,
               "unique_parts_solid_ok": 1, "volume_mismatch_count": 0,
               "parts": parts, "skipped_parts": ["P2"], "orphaned_parts": []}, handle)
sys.exit(1)
"""


class RunAllRestartLoopTests(TempDirTestCase):
    """Exercises the real supervisor loop with a fake import child (no CATIA)."""

    def test_restarts_once_per_orphan_batch_and_reports_timeout(self):
        fake_child = os.path.join(self.tmp, "fake_import_child.py")
        with open(fake_child, "w", encoding="utf-8") as handle:
            handle.write(FAKE_CHILD)
        calls = []

        def fake_build(args, base_dir, skip_parts):
            calls.append(sorted(skip_parts))
            return [
                sys.executable,
                fake_child,
                base_dir,
                "--skip-parts",
                ",".join(sorted(skip_parts)),
            ]

        with mock.patch.object(
            catia_run_all, "build_child_command", side_effect=fake_build
        ), contextlib.redirect_stdout(io.StringIO()) as output:
            code = catia_run_all.main(
                [
                    "--assembly",
                    "chassis",
                    "--assembly-dir",
                    self.tmp,
                    "--part-timeout",
                    "1",
                    "--max-restarts",
                    "2",
                ]
            )

        self.assertEqual(code, catia_run_all.EXIT_PARTIAL)
        self.assertEqual(len(calls), 2, msg=output.getvalue())
        self.assertEqual(calls[0], [])
        self.assertEqual(calls[1], ["P2"])

        with open(os.path.join(self.tmp, "catia_import_report.json"), "r",
                  encoding="utf-8") as handle:
            report = json.load(handle)
        self.assertTrue(report["run_complete"])
        statuses = {record["part_number"]: record["status"] for record in report["parts"]}
        self.assertEqual(statuses, {"P1": "OK", "P2": "TIMEOUT"})
        timeout_record = [r for r in report["parts"] if r["part_number"] == "P2"][0]
        self.assertIn("TIMEOUT", timeout_record["error"])

        journal = guard.ProgressJournal(self.tmp, create=False)
        self.assertEqual(journal.orphaned_parts(), [])
        self.assertEqual(journal.completed_parts(), {"P1", "P2"})


# ---------------------------------------------------------------------------
# Minimal fake CATIA COM layer: enough of the automation object model for the
# three import scripts to run their real main() loops without CATIA/win32com.
# ---------------------------------------------------------------------------
class FakeMeasurable:
    def __init__(self, volume):
        self.Volume = volume


class FakeShapes:
    def __init__(self, count):
        self.Count = count


class FakeBody:
    def __init__(self, volume):
        self.Shapes = FakeShapes(3)
        self._volume = volume


class FakeBodies:
    def __init__(self, volume, count=1):
        self.Count = count
        self._items = [FakeBody(volume) for _ in range(max(count, 1))]

    def Item(self, index):
        return self._items[index - 1]


class FakeHybridBodies:
    def __init__(self, count=0):
        self.Count = count


class FakeSPAWorkbench:
    def __init__(self, volume):
        self._volume = volume

    def GetMeasurable(self, reference):
        return FakeMeasurable(self._volume)


class FakePart:
    def __init__(self, volume):
        self._volume = volume
        self.Bodies = FakeBodies(volume, 1)
        self.HybridBodies = FakeHybridBodies(0)

    def CreateReferenceFromObject(self, obj):
        return obj


class FakeProducts:
    def __init__(self):
        self.Count = 0
        self._items = []

    def AddComponentsFromFiles(self, files, mode):
        self.Count += 1
        self._items.append(FakeComponent())

    def Item(self, index):
        return self._items[index - 1]


class FakePosition:
    def __init__(self):
        self.components = None

    def SetComponents(self, components):
        self.components = tuple(components)


class FakeComponent:
    def __init__(self):
        self.Name = ""
        self.Position = FakePosition()


class FakeProduct:
    def __init__(self):
        self.PartNumber = ""
        self.Products = FakeProducts()


class FakeViewpoint:
    def PutOrigin(self, *args):
        pass

    def PutSightDirection(self, *args):
        pass

    def PutUpDirection(self, *args):
        pass


class FakeViewer:
    def __init__(self, app):
        self._app = app
        self.RenderingMode = 0
        self.Viewpoint3D = FakeViewpoint()

    def Reframe(self):
        pass

    def Update(self):
        pass

    def CaptureToFile(self, quality, path):
        self._app.captures.append(path)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as handle:
            handle.write(b"fake-jpg")


class FakeWindow:
    def __init__(self, app):
        self.ActiveViewer = FakeViewer(app)


class FakeDocument:
    def __init__(self, app):
        self._app = app
        self.Part = FakePart(app.volume)
        self.Product = FakeProduct()

    def GetWorkbench(self, name):
        return FakeSPAWorkbench(self.Part._volume)

    def SaveAs(self, path):
        self._app.save_as_calls.append(path)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as handle:
            handle.write("fake CATPart")

    def Close(self):
        self._app.closed_docs.append(self)
        try:
            self._app.Documents._open.remove(self)
        except ValueError:
            pass


class FakeDocuments:
    def __init__(self, app):
        self._app = app
        self._open = []

    @property
    def Count(self):
        return len(self._open)

    def Item(self, index):
        return self._open[index - 1]

    def Open(self, path):
        self._app.opens.append(path)
        if self._app.fail_token and self._app.fail_token in path:
            raise RuntimeError("fake COM failure opening " + os.path.basename(path))
        if self._app.hang_token and self._app.hang_token in path:
            # Simulates a blocked COM call (modal dialog): only the watchdog can
            # break out of here.
            time.sleep(30.0)
        document = FakeDocument(self._app)
        self._open.append(document)
        self._app._active = document
        return document

    def Add(self, kind):
        document = FakeDocument(self._app)
        self._open.append(document)
        self._app._active = document
        return document


class FakeCatiaApp:
    """Just enough CATIA.Application for the three scripts' real loops."""

    def __init__(self, volume=1e-6, fail_token=None, hang_token=None):
        # 1e-6 m^3 == 1000 mm^3, matching the fixtures' aether volume.
        self.volume = volume
        self.fail_token = fail_token
        self.hang_token = hang_token
        self.Documents = FakeDocuments(self)
        self.opens = []
        self.save_as_calls = []
        self.captures = []
        self.closed_docs = []
        self._active = None
        self.Visible = False
        self.DisplayFileAlerts = True

    @property
    def ActiveDocument(self):
        return self._active

    @property
    def ActiveWindow(self):
        return FakeWindow(self)


def _fake_com_modules(app):
    win32com = types.ModuleType("win32com")
    client = types.ModuleType("win32com.client")
    client.Dispatch = lambda *args, **kwargs: app

    def _no_running_catia(*args, **kwargs):
        raise RuntimeError("no running CATIA in this test")

    client.GetActiveObject = _no_running_catia
    win32com.client = client
    pythoncom = types.ModuleType("pythoncom")
    pythoncom.CoInitialize = lambda: None
    pythoncom.CoUninitialize = lambda: None
    return {"win32com": win32com, "win32com.client": client, "pythoncom": pythoncom}


def load_script_with_com(module_name, app):
    """Import one import script with fake win32com/pythoncom modules injected."""
    with mock.patch.dict(sys.modules, _fake_com_modules(app)):
        sys.modules.pop(module_name, None)
        module = importlib.import_module(module_name)
        sys.modules.pop(module_name, None)
    return module


STEP_TEXT = """ISO-10303-21;
DATA;
#1=MANIFOLD_SOLID_BREP('',#2);
#2=PLANE('',#3);
#3=PCURVE('',#4,#5);
ENDSEC;
END-ISO-10303-21;
"""

ASSEMBLY_FIXTURES = {
    "chassis": ("catia_import_chassis.py", "chassis_assembly_manifest.json",
                "Chassis_Suspension_Unified_Assembly.stp"),
    "turbofan": ("catia_import_turbofan.py", "cfm56_turbofan_manifest.json",
                 "CFM56_7B_Turbofan_Unified_Assembly.stp"),
    "porsche911": ("catia_import_porsche911.py", "porsche_911_assembly_manifest.json",
                   "Porsche911_992_Unified_Assembly.stp"),
}


def make_assembly_fixture(root, assembly, part_count=3):
    """Create a minimal ``exports/<assembly>`` tree (manifest + 3 STEP masters)."""
    _script, manifest_name, unified_name = ASSEMBLY_FIXTURES[assembly]
    base_dir = os.path.join(root, assembly)
    parts_dir = os.path.join(base_dir, "parts")
    os.makedirs(parts_dir)
    entries = []
    for index in range(1, part_count + 1):
        step_file = f"p{index}.stp"
        with open(os.path.join(parts_dir, step_file), "w", encoding="utf-8") as handle:
            handle.write(STEP_TEXT)
        entry = {
            "step_file": step_file,
            "instance_name": f"INST{index}",
            "translation_mm": [float(index), 0.0, 0.0],
            "rotation_deg": [0.0, 0.0, 0.0],
            "volume_mm3": 1000.0,
        }
        if assembly != "porsche911":
            entry["part_number"] = f"P{index}"
            entry["subsystem"] = "test"
        entries.append(entry)
    with open(os.path.join(base_dir, manifest_name), "w", encoding="utf-8") as handle:
        json.dump({"parts": entries}, handle)
    with open(os.path.join(base_dir, unified_name), "w", encoding="utf-8") as handle:
        handle.write(STEP_TEXT)
    return base_dir


class ImportScriptHarnessIntegrationTests(TempDirTestCase):
    """Runs each import script's real main() against a fake CATIA COM layer.

    This exercises the actual harness wiring (journal, per-part guard, skip and
    resume replay, atomic incremental report) end-to-end without CATIA.
    """

    def _load_with_com(self, module_name, app):
        return load_script_with_com(module_name, app)

    def _make_fixture(self, assembly):
        return make_assembly_fixture(self.tmp, assembly)

    @staticmethod
    def _report_parts(assembly, report):
        return report["catpart_imports"] if assembly == "porsche911" else report["parts"]

    @staticmethod
    def _part_ids(assembly):
        if assembly == "porsche911":
            return {"p1.stp", "p2.stp", "p3.stp"}
        return {"P1", "P2", "P3"}

    def _run(self, module, base_dir, extra_args=()):
        buffer = io.StringIO()
        with contextlib.redirect_stdout(buffer):
            module.main(
                [base_dir, "--part-timeout", "0", "--phase-timeout", "0", *extra_args]
            )
        return buffer.getvalue()

    def test_full_run_writes_green_report_and_journal_for_all_assemblies(self):
        for assembly, (script, _manifest, _unified) in ASSEMBLY_FIXTURES.items():
            with self.subTest(assembly=assembly):
                base_dir = self._make_fixture(assembly)
                app = FakeCatiaApp()
                module = self._load_with_com(script[:-3], app)
                output = self._run(module, base_dir)

                with open(os.path.join(base_dir, "catia_import_report.json"),
                          "r", encoding="utf-8") as handle:
                    report = json.load(handle)
                self.assertTrue(report["run_complete"], msg=output)
                self.assertEqual(report["unique_parts_total"], 3)
                self.assertEqual(report["unique_parts_solid_ok"], 3, msg=output)
                self.assertEqual(report["volume_mismatch_count"], 0)
                parts = self._report_parts(assembly, report)
                self.assertEqual([part["status"] for part in parts], ["OK", "OK", "OK"])
                self.assertTrue(all(part["volume_pass"] is True for part in parts))
                self.assertEqual(report["skipped_parts"], [])
                self.assertEqual(report["orphaned_parts"], [])
                if assembly == "porsche911":
                    self.assertEqual(report["assembled_count"], 3)
                else:
                    self.assertTrue(report["catproduct_assembled"], msg=output)

                journal = guard.ProgressJournal(base_dir, create=False)
                self.assertEqual(journal.completed_parts(), self._part_ids(assembly))
                self.assertEqual(journal.orphaned_parts(), [])

    def test_failed_part_becomes_fail_and_loop_continues(self):
        base_dir = self._make_fixture("chassis")
        app = FakeCatiaApp(fail_token="p2.stp")
        module = self._load_with_com("catia_import_chassis", app)
        with contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(SystemExit) as raised:
                self._run(module, base_dir)
        self.assertEqual(raised.exception.code, 1)

        with open(os.path.join(base_dir, "catia_import_report.json"),
                  "r", encoding="utf-8") as handle:
            report = json.load(handle)
        statuses = {part["part_number"]: part["status"] for part in report["parts"]}
        self.assertEqual(statuses, {"P1": "OK", "P2": "FAIL", "P3": "OK"})
        failed = [part for part in report["parts"] if part["part_number"] == "P2"][0]
        self.assertIn("fake COM failure", failed["error"])
        self.assertTrue(report["run_complete"])
        journal = guard.ProgressJournal(base_dir, create=False)
        self.assertEqual(journal.completed_parts(), {"P1", "P2", "P3"})
        self.assertEqual(journal.orphaned_parts(), [])

    def test_skip_parts_reports_timeout_and_never_opens_that_step(self):
        base_dir = self._make_fixture("chassis")
        app = FakeCatiaApp(fail_token="p2.stp")
        module = self._load_with_com("catia_import_chassis", app)
        with contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(SystemExit) as raised:
                self._run(module, base_dir, ("--skip-parts", "P2"))
        self.assertEqual(raised.exception.code, 1)

        with open(os.path.join(base_dir, "catia_import_report.json"),
                  "r", encoding="utf-8") as handle:
            report = json.load(handle)
        statuses = {part["part_number"]: part["status"] for part in report["parts"]}
        self.assertEqual(statuses, {"P1": "OK", "P2": "TIMEOUT", "P3": "OK"})
        timeout_part = [part for part in report["parts"] if part["part_number"] == "P2"][0]
        self.assertIn("TIMEOUT", timeout_part["error"])
        self.assertIn("part-timeout", timeout_part["error"])
        self.assertEqual(report["skipped_parts"], ["P2"])
        # The poison STEP must never be handed to CATIA again.
        self.assertFalse([path for path in app.opens if path.endswith("p2.stp")])
        journal = guard.ProgressJournal(base_dir, create=False)
        self.assertEqual(journal.completed_parts(), {"P1", "P2", "P3"})

    def test_resume_replays_finished_parts_and_retries_failed_one(self):
        base_dir = self._make_fixture("chassis")
        # First attempt: p2 fails, so no CATPart is produced for it.
        first_app = FakeCatiaApp(fail_token="p2.stp")
        first_module = self._load_with_com("catia_import_chassis", first_app)
        with contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(SystemExit):
                self._run(first_module, base_dir)

        # Second attempt with --resume: p1/p3 must be replayed from the journal
        # without reopening CATIA; only p2 is re-imported.
        second_app = FakeCatiaApp()
        second_module = self._load_with_com("catia_import_chassis", second_app)
        output = self._run(second_module, base_dir, ("--resume",))
        reopened = [os.path.basename(path) for path in second_app.opens]
        self.assertNotIn("p1.stp", reopened, msg=output)
        self.assertNotIn("p3.stp", reopened, msg=output)
        self.assertIn("p2.stp", reopened, msg=output)
        self.assertIn("resumed from journal", output)

        with open(os.path.join(base_dir, "catia_import_report.json"),
                  "r", encoding="utf-8") as handle:
            report = json.load(handle)
        self.assertTrue(report["run_complete"])
        self.assertEqual(
            [part["status"] for part in report["parts"]], ["OK", "OK", "OK"]
        )
        self.assertEqual(report["unique_parts_solid_ok"], 3)


    def test_resume_retries_a_timed_out_part_even_with_a_stale_catpart(self):
        base_dir = self._make_fixture("chassis")
        skip_app = FakeCatiaApp()
        skip_module = self._load_with_com("catia_import_chassis", skip_app)
        with contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(SystemExit):
                self._run(skip_module, base_dir, ("--skip-parts", "P2"))
        # Simulate a stale CATPart left behind by the killed attempt: --resume must
        # still retry the TIMEOUT part instead of replaying the timeout record.
        stale_catpart = os.path.join(base_dir, "catia_parts", "p2.CATPart")
        with open(stale_catpart, "w", encoding="utf-8") as handle:
            handle.write("stale")

        retry_app = FakeCatiaApp()
        retry_module = self._load_with_com("catia_import_chassis", retry_app)
        output = self._run(retry_module, base_dir, ("--resume",))
        reopened = [os.path.basename(path) for path in retry_app.opens]
        self.assertIn("p2.stp", reopened, msg=output)
        with open(os.path.join(base_dir, "catia_import_report.json"),
                  "r", encoding="utf-8") as handle:
            report = json.load(handle)
        self.assertEqual(
            [part["status"] for part in report["parts"]], ["OK", "OK", "OK"]
        )


PARTIAL_KILL_CHILD = r"""
import sys

root = sys.argv[1]
scripts_dir = sys.argv[2]
tests_dir = sys.argv[3]
sys.path.insert(0, scripts_dir)
sys.path.insert(0, tests_dir)

import test_catia_run_guard as T

base_dir = T.make_assembly_fixture(root, "chassis")
# The fake CATIA opens p1/p2 then blocks forever on p3 (like a modal dialog);
# the in-process watchdog is the only thing that can end this child.
app = T.FakeCatiaApp(hang_token="p3.stp")
module = T.load_script_with_com("catia_import_chassis", app)
module.main([base_dir, "--part-timeout", "1", "--phase-timeout", "0"])
print("NOT-REACHED")
"""


class PartialReportAfterHardKillTests(TempDirTestCase):
    """The 17/33 guarantee: a hard kill leaves a valid partial report on disk."""

    def test_kill_during_part_leaves_valid_partial_report(self):
        tests_dir = os.path.dirname(os.path.abspath(__file__))
        started = time.monotonic()
        completed = subprocess.run(
            [sys.executable, "-c", PARTIAL_KILL_CHILD, self.tmp, SCRIPTS_DIR, tests_dir],
            capture_output=True,
            text=True,
            timeout=60,
        )
        elapsed = time.monotonic() - started
        print(
            f"\n[partial-report] child killed rc={completed.returncode} after "
            f"{elapsed:.2f}s while part P3 hung (watchdog set to 1.0s)"
        )
        self.assertEqual(completed.returncode, 1, msg=completed.stderr[-2000:])
        self.assertIn("Timeout (0:00:01)!", completed.stderr)
        self.assertNotIn("NOT-REACHED", completed.stdout)

        base_dir = os.path.join(self.tmp, "chassis")
        report_path = os.path.join(base_dir, "catia_import_report.json")
        with open(report_path, "r", encoding="utf-8") as handle:
            report = json.load(handle)
        # A kill at part 3/3 must leave the 2 finished parts + explicit flags.
        self.assertFalse(report["run_complete"])
        self.assertEqual(report["orphaned_parts"], ["P3"])
        self.assertEqual([part["status"] for part in report["parts"]], ["OK", "OK"])
        self.assertEqual(report["unique_parts_total"], 3)

        journal = guard.ProgressJournal(base_dir, create=False)
        self.assertEqual(journal.completed_parts(), {"P1", "P2"})
        self.assertEqual(journal.orphaned_parts(), ["P3"])


class ImportScriptCliTests(unittest.TestCase):
    """The scripts must keep running exactly as before when launched with no flags.

    ``win32com``/``pythoncom`` are replaced by inert stub modules so the script
    modules can be imported here (nothing calls COM at import time).
    """

    def _load(self, module_name):
        win32com = types.ModuleType("win32com")
        client = types.ModuleType("win32com.client")
        client.Dispatch = lambda *args, **kwargs: None
        win32com.client = client
        pythoncom = types.ModuleType("pythoncom")
        pythoncom.CoInitialize = lambda: None
        pythoncom.CoUninitialize = lambda: None
        with mock.patch.dict(
            sys.modules,
            {"win32com": win32com, "win32com.client": client, "pythoncom": pythoncom},
        ):
            sys.modules.pop(module_name, None)
            module = importlib.import_module(module_name)
            sys.modules.pop(module_name, None)
        return module

    def test_default_invocation_is_unchanged(self):
        for filename in IMPORT_SCRIPTS:
            module = self._load(filename[:-3])
            args = module.parse_args([])
            self.assertIsNone(args.base_dir, msg=filename)
            self.assertEqual(args.part_timeout, guard.DEFAULT_PART_TIMEOUT_S, msg=filename)
            self.assertEqual(args.phase_timeout, guard.DEFAULT_PHASE_TIMEOUT_S, msg=filename)
            self.assertEqual(args.skip_parts, "", msg=filename)
            self.assertFalse(args.resume, msg=filename)

    def test_positional_export_directory_still_works(self):
        for filename in IMPORT_SCRIPTS:
            module = self._load(filename[:-3])
            args = module.parse_args([r"C:\exports\some-assembly"])
            self.assertEqual(args.base_dir, r"C:\exports\some-assembly", msg=filename)

    def test_new_harness_flags_parse(self):
        module = self._load("catia_import_chassis")
        args = module.parse_args(
            [
                "/tmp/export",
                "--part-timeout",
                "45",
                "--phase-timeout",
                "0",
                "--skip-parts",
                "A,B",
                "--resume",
            ]
        )
        self.assertEqual(args.part_timeout, 45.0)
        self.assertEqual(args.phase_timeout, 0.0)
        self.assertEqual(args.skip_parts, "A,B")
        self.assertTrue(args.resume)

    def test_help_renders_for_every_script(self):
        for filename in IMPORT_SCRIPTS:
            module = self._load(filename[:-3])
            buffer = io.StringIO()
            with contextlib.redirect_stdout(buffer):
                with self.assertRaises(SystemExit) as raised:
                    module.parse_args(["--help"])
            self.assertEqual(raised.exception.code, 0, msg=filename)
            help_text = buffer.getvalue()
            self.assertIn("--part-timeout", help_text, msg=filename)
            self.assertIn("--skip-parts", help_text, msg=filename)
            self.assertIn("--resume", help_text, msg=filename)


class ImportScriptStaticTests(TempDirTestCase):
    def test_scripts_byte_compile_and_never_quit_catia(self):
        for name in IMPORT_SCRIPTS:
            path = os.path.join(SCRIPTS_DIR, name)
            py_compile.compile(path, cfile=os.path.join(self.tmp, name + "c"), doraise=True)
            with open(path, "r", encoding="utf-8") as handle:
                source = handle.read()
            self.assertNotIn(".Quit(", source, msg=f"{name} must never call Quit()")
            self.assertNotIn("app.Quit", source, msg=f"{name} must never call app.Quit()")
            # The harness wiring that the supervisor relies on.
            self.assertIn("--part-timeout", source)
            self.assertIn("--resume", source)
            self.assertIn("--skip-parts", source)
            self.assertIn("guard.part_guard", source)
            self.assertIn("guard.ReportAccumulator", source)

    def test_run_guard_has_no_win32com_dependency(self):
        with open(os.path.join(SCRIPTS_DIR, "catia_run_guard.py"), "r", encoding="utf-8") as handle:
            source = handle.read()
        self.assertNotIn("import win32com", source)
        self.assertNotIn("pythoncom", source)

    def test_empty_step_audit_matches_audit_step_file_shape(self):
        step_path = os.path.join(self.tmp, "empty.stp")
        with open(step_path, "w", encoding="utf-8") as handle:
            handle.write("ISO-10303-21;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n")
        audited = catia_audit_common.audit_step_file(step_path)
        self.assertEqual(
            catia_audit_common.empty_step_audit(),
            audited,
        )


if __name__ == "__main__":
    unittest.main()
