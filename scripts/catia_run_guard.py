"""Crash-safe run harness for the CATIA V5 import scripts (``catia_import_*.py``).

Why a hard watchdog, and why ``faulthandler`` is the right tool
----------------------------------------------------------------
The import scripts drive a live CATIA V5 session over COM (``win32com``).  A COM
call can block *forever*: CATIA pops a modal dialog (file-alert, unresolved
import option, licence prompt, "document modified" prompt) or the RPC channel
wedges.  Such a call cannot be interrupted from the same thread: no exception is
raised, no Python bytecode runs, and a ``try/except``/``signal.alarm`` around the
call is useless because the thread is parked inside a C-level COM wait.

``faulthandler.dump_traceback_later(timeout_s, exit=True)`` is the only stdlib
mechanism that can break that deadlock.  It starts a *C-level* watchdog thread
which, after ``timeout_s`` wall-clock seconds, dumps every thread's Python stack
to stderr and then calls ``_exit(1)``.  The watchdog thread does not need the GIL
to fire, so it terminates the wedged interpreter even while the main thread is
stuck inside a COM call.  That is exactly what a supervisor needs:

* the stuck import process dies within ``timeout_s`` seconds (no more infinite
  hang that eats a 20-40 minute CATIA session);
* the stack dump names the exact COM call/STEP file that wedged CATIA, so the
  operator can see the poison part;
* CATIA itself is left running - we never call ``Quit()`` and killing the Python
  client does not close the CATIA process (the instance is shared).

The price is that the *whole* process dies, so in-memory state of the remaining
parts is lost.  This module therefore also provides a crash-safe append-only
progress journal and an incremental atomic report writer.  A restarted run can
replay the parts that already finished (``--resume``) and skip the poison part
(``--skip-parts``), which a supervisor (``catia_run_all.py``) automates.

CLI convention shared by the three import scripts and by ``catia_run_all.py``
------------------------------------------------------------------------------
``--part-timeout SECONDS``
    Per-part hard timeout (default 90).  ``<= 0`` disables the watchdog (not
    recommended: a blocked COM call then hangs forever).
``--phase-timeout SECONDS``
    Hard timeout for the assembly / screenshot / unified-STEP phases
    (default 600).  ``<= 0`` disables it.
``--skip-parts ID,ID,...``
    Part ids that must not be retried; they are reported with
    ``status="TIMEOUT"`` and an ``error`` that names the timeout.
``--resume``
    Replay finished parts from ``catia_progress.jsonl`` instead of re-importing
    them into CATIA.

Files written under ``exports/<assembly>/``
-------------------------------------------
``catia_progress.jsonl``
    One JSON object per line, flushed (and fsynced) after every event, so it is
    readable after a hard kill.  Events: ``part_start``, ``part_finish``,
    ``phase``.
``catia_import_report.json``
    Rewritten atomically after every part.  Partial reports carry
    ``"run_complete": false`` and ``"orphaned_parts": [...]``; the final write
    carries ``"run_complete": true``.

This module uses the Python 3.12 standard library only and never imports
``win32com`` (the tests run without CATIA).
"""

from __future__ import annotations

import contextlib
import faulthandler
import json
import os
import sys
import tempfile
import time

DEFAULT_PART_TIMEOUT_S = 90.0
DEFAULT_PHASE_TIMEOUT_S = 600.0

JOURNAL_FILENAME = "catia_progress.jsonl"
REPORT_FILENAME = "catia_import_report.json"
WATCHDOG_LOG_FILENAME = "catia_watchdog.log"

EVENT_PART_START = "part_start"
EVENT_PART_FINISH = "part_finish"
EVENT_PHASE = "phase"

PHASE_ASSEMBLY = "assembly"
PHASE_UNIFIED_STEP = "unified_step"
PHASE_REPORT = "report"

TIMEOUT_STATUS = "TIMEOUT"

#: Populated only when ``sys.stderr`` is unusable (e.g. pythonw) and the
#: watchdog had to dump into ``exports/<assembly>/catia_watchdog.log``.
_WATCHDOG_FALLBACK_STREAM = None


# ---------------------------------------------------------------------------
# CLI helpers
# ---------------------------------------------------------------------------
def parse_skip_parts(value) -> set:
    """Parse ``"A,B , C"`` (or a list of ids) into a set of stripped part ids."""
    if not value:
        return set()
    if isinstance(value, (list, tuple, set, frozenset)):
        items = value
    else:
        items = str(value).split(",")
    parts = set()
    for item in items:
        name = str(item).strip()
        if name:
            parts.add(name)
    return parts


# ---------------------------------------------------------------------------
# Progress journal (append-only, crash readable)
# ---------------------------------------------------------------------------
def read_journal_events(path: str) -> list:
    """Read ``path`` as a JSON-lines event list.

    Lines that do not parse are skipped: a watchdog hard-exit can truncate the
    very last line while it is being written, and that must never make the whole
    journal unreadable.
    """
    events = []
    try:
        with open(path, "r", encoding="utf-8", errors="replace") as handle:
            for raw in handle:
                raw = raw.strip()
                if not raw:
                    continue
                try:
                    event = json.loads(raw)
                except (ValueError, TypeError):
                    continue
                if isinstance(event, dict):
                    events.append(event)
    except FileNotFoundError:
        return []
    except OSError:
        return []
    return events


def finished_parts(events) -> set:
    """Part ids that have a matching ``part_finish`` event."""
    done = set()
    for event in events:
        if event.get("event") == EVENT_PART_FINISH and event.get("part") is not None:
            done.add(str(event["part"]))
    return done


# Alias with the API name required by the task description.
def completed_parts(events) -> set:
    return finished_parts(events)


def orphaned_parts(events) -> list:
    """Part ids that started but never finished, in start order.

    These are the parts killed by the hard-timeout watchdog (or by a crash): the
    supervisor records them as ``TIMEOUT`` and skips them on the next attempt.
    """
    order = []
    seen = set()
    for event in events:
        if event.get("event") == EVENT_PART_START and event.get("part") is not None:
            part = str(event["part"])
            if part not in seen:
                seen.add(part)
                order.append(part)
    finished = finished_parts(events)
    return [part for part in order if part not in finished]


def finish_records(events) -> dict:
    """Last ``part_finish`` record per part (``part_id -> record dict|None``)."""
    records = {}
    for event in events:
        if event.get("event") == EVENT_PART_FINISH and event.get("part") is not None:
            records[str(event["part"])] = event.get("record")
    return records


class ProgressJournal:
    """Append-only JSONL progress journal with a flush (and fsync) per event."""

    def __init__(self, base_dir: str, filename: str = JOURNAL_FILENAME, clock=time.time,
                 create: bool = True, fsync: bool = True):
        self.base_dir = os.path.abspath(base_dir)
        self.path = os.path.join(self.base_dir, filename)
        self._clock = clock
        self._fsync = bool(fsync)
        self._handle = None
        if create:
            os.makedirs(self.base_dir, exist_ok=True)

    # -- writing ---------------------------------------------------------
    def _ensure_handle(self):
        if self._handle is None or self._handle.closed:
            self._handle = open(self.path, "a", encoding="utf-8", newline="\n")
        return self._handle

    def flush(self) -> None:
        """Force the journal bytes to the OS (and disk) so a hard kill cannot lose them."""
        if self._handle is not None and not self._handle.closed:
            self._handle.flush()
            if self._fsync:
                try:
                    os.fsync(self._handle.fileno())
                except (OSError, ValueError):
                    pass

    def append(self, event: dict) -> dict:
        payload = dict(event)
        payload.setdefault("ts", round(float(self._clock()), 3))
        line = json.dumps(payload, ensure_ascii=False, separators=(",", ":"))
        handle = self._ensure_handle()
        handle.write(line + "\n")
        self.flush()
        return payload

    def part_start(self, part) -> dict:
        return self.append({"event": EVENT_PART_START, "part": str(part)})

    def part_finish(self, part, status, record=None, elapsed_s=None) -> dict:
        event = {
            "event": EVENT_PART_FINISH,
            "part": str(part),
            "status": str(status),
        }
        if record is not None:
            event["record"] = record
        if elapsed_s is not None:
            event["elapsed_s"] = round(float(elapsed_s), 6)
        return self.append(event)

    def phase(self, name) -> dict:
        return self.append({"event": EVENT_PHASE, "name": str(name)})

    # -- reading ---------------------------------------------------------
    def read_events(self) -> list:
        return read_journal_events(self.path)

    def completed_parts(self) -> set:
        return completed_parts(self.read_events())

    def orphaned_parts(self) -> list:
        return orphaned_parts(self.read_events())

    def finish_records(self) -> dict:
        return finish_records(self.read_events())

    def close(self) -> None:
        if self._handle is not None:
            try:
                self._handle.close()
            finally:
                self._handle = None

    def __enter__(self):
        return self

    def __exit__(self, exc_type, exc, tb):
        self.close()
        return False


# ---------------------------------------------------------------------------
# Hard timeout watchdog
# ---------------------------------------------------------------------------
def _watchdog_stream(journal):
    """Return ``(stream, owned)`` for the faulthandler dump, or ``(None, False)``."""
    stream = sys.stderr
    if stream is not None:
        try:
            stream.fileno()
            return stream, False
        except (OSError, ValueError, AttributeError):
            pass
    if journal is not None:
        try:
            os.makedirs(journal.base_dir, exist_ok=True)
            path = os.path.join(journal.base_dir, WATCHDOG_LOG_FILENAME)
            return open(path, "a", encoding="utf-8", buffering=1), True
        except OSError:
            pass
    return None, False


def arm_hard_timeout(seconds, journal=None) -> bool:
    """Arm the C-level faulthandler watchdog; returns True when armed.

    ``seconds <= 0`` disables the watchdog and returns False.  When it fires the
    process dumps every thread stack and hard-exits with status 1.
    """
    global _WATCHDOG_FALLBACK_STREAM
    try:
        timeout_s = float(seconds or 0.0)
    except (TypeError, ValueError):
        timeout_s = 0.0
    if timeout_s <= 0.0:
        return False
    stream, owned = _watchdog_stream(journal)
    if stream is None:
        print(
            "[catia-guard] WARNING: no usable stderr, cannot arm the per-part watchdog",
            file=sys.stderr if sys.stderr is not None else sys.stdout,
        )
        return False
    try:
        faulthandler.cancel_dump_traceback_later()
        faulthandler.dump_traceback_later(timeout_s, exit=True, file=stream)
    except (RuntimeError, ValueError, OSError) as exc:
        print(f"[catia-guard] WARNING: cannot arm the watchdog: {exc}", file=stream)
        if owned:
            try:
                stream.close()
            except OSError:
                pass
        return False
    if owned:
        _WATCHDOG_FALLBACK_STREAM = stream
    return True


def disarm_hard_timeout() -> None:
    """Cancel a previously armed watchdog (no-op when none is armed)."""
    global _WATCHDOG_FALLBACK_STREAM
    try:
        faulthandler.cancel_dump_traceback_later()
    except (RuntimeError, ValueError):
        pass
    if _WATCHDOG_FALLBACK_STREAM is not None:
        try:
            _WATCHDOG_FALLBACK_STREAM.close()
        except OSError:
            pass
        _WATCHDOG_FALLBACK_STREAM = None


@contextlib.contextmanager
def hard_timeout(seconds, journal=None):
    """Context manager that arms the hard watchdog around a block of COM calls."""
    armed = arm_hard_timeout(seconds, journal)
    try:
        yield armed
    finally:
        if armed:
            disarm_hard_timeout()


class PartGuard:
    """Context manager: journal one part and kill the process if it hangs.

    On entry the journal gets a ``part_start`` event and the watchdog is armed.
    On exit the watchdog is cancelled and a ``part_finish`` event is appended
    (status taken from ``set_record()``/``set_status()``, or ``ERROR`` when the
    block raised, or ``OK`` otherwise).  An exception is never suppressed.

    If the watchdog fires the process hard-exits: no ``part_finish`` is written,
    so the part shows up in ``orphaned_parts()`` and the supervisor can skip it.
    """

    def __init__(self, journal: ProgressJournal, part, timeout_s: float = DEFAULT_PART_TIMEOUT_S):
        self.journal = journal
        self.part = str(part)
        try:
            self.timeout_s = float(timeout_s or 0.0)
        except (TypeError, ValueError):
            self.timeout_s = 0.0
        self.enabled = self.timeout_s > 0.0
        self.status = None
        self.record = None
        self._t0 = None
        self._armed = False

    def __enter__(self):
        self._t0 = time.monotonic()
        self.journal.part_start(self.part)
        if self.enabled:
            self._armed = arm_hard_timeout(self.timeout_s, self.journal)
        return self

    def set_record(self, record):
        self.record = dict(record) if isinstance(record, dict) else record
        if isinstance(self.record, dict) and self.record.get("status"):
            self.status = str(self.record["status"])
        return self

    def set_status(self, status):
        self.status = str(status)
        return self

    def elapsed_s(self) -> float:
        if self._t0 is None:
            return 0.0
        return max(0.0, time.monotonic() - self._t0)

    def __exit__(self, exc_type, exc, tb):
        if self._armed:
            disarm_hard_timeout()
            self._armed = False
        status = self.status
        if status is None:
            status = "ERROR" if exc_type is not None else "OK"
        self.journal.part_finish(self.part, status, self.record, self.elapsed_s())
        return False


def part_guard(journal: ProgressJournal, part, timeout_s: float = DEFAULT_PART_TIMEOUT_S) -> PartGuard:
    """Return a :class:`PartGuard` for ``part`` (``timeout_s <= 0`` disables it)."""
    return PartGuard(journal, part, timeout_s)


# ---------------------------------------------------------------------------
# Atomic incremental report
# ---------------------------------------------------------------------------
def write_json_atomic(path: str, payload, indent: int = 2) -> str:
    """Write ``payload`` as JSON to ``path`` atomically (tmp file + ``os.replace``).

    A killed run therefore never leaves a half-written report, and no ``.tmp``
    file survives a successful write.
    """
    target = os.path.abspath(path)
    directory = os.path.dirname(target) or "."
    os.makedirs(directory, exist_ok=True)
    fd, tmp_path = tempfile.mkstemp(
        prefix="." + os.path.basename(target) + ".", suffix=".tmp", dir=directory
    )
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as handle:
            json.dump(payload, handle, indent=indent, ensure_ascii=False)
            handle.write("\n")
            handle.flush()
            try:
                os.fsync(handle.fileno())
            except (OSError, ValueError):
                pass
        os.replace(tmp_path, target)
    except BaseException:
        try:
            os.unlink(tmp_path)
        except OSError:
            pass
        raise
    return target


def skipped_record(base_fields, timeout_s: float, reason: str = None,
                   status: str = TIMEOUT_STATUS) -> dict:
    """Build a ``status="TIMEOUT"`` part record that names the timeout in ``error``."""
    record = dict(base_fields or {})
    record["status"] = status
    if reason:
        record["error"] = reason
    else:
        record["error"] = (
            "TIMEOUT: part exceeded --part-timeout {timeout:g}s; the CATIA COM call "
            "blocked (modal dialog or wedged RPC) and the faulthandler watchdog "
            "hard-exited the import process. The part is skipped on restart and is "
            "never silently dropped.".format(timeout=float(timeout_s or 0.0))
        )
    record["skipped"] = True
    return record


class ReportAccumulator:
    """Rewrites ``catia_import_report.json`` atomically after every part.

    ``fields`` holds the non-part summary keys (updated by the script as phases
    complete); ``summary_fn(parts)`` recomputes part-derived counters on every
    write; ``journal`` supplies the live ``orphaned_parts`` list.
    """

    def __init__(self, path: str, fields: dict = None, journal: ProgressJournal = None,
                 parts_key: str = "parts", summary_fn=None, skipped_parts=None):
        self.path = os.path.abspath(path)
        self.fields = dict(fields or {})
        self.journal = journal
        self.parts_key = str(parts_key)
        self.summary_fn = summary_fn
        self.parts = []
        self.writes = 0
        self.skipped_parts = set(skipped_parts or ())

    def add_part(self, record: dict) -> dict:
        self.parts.append(dict(record))
        self.write_partial()
        return record

    def set_parts(self, records) -> None:
        self.parts = [dict(record) for record in records]
        self.write_partial()

    def mark_skipped(self, part_ids) -> None:
        for part_id in part_ids or ():
            self.skipped_parts.add(str(part_id))

    def payload(self, run_complete: bool = False) -> dict:
        payload = dict(self.fields)
        if self.summary_fn is not None:
            extra = self.summary_fn(list(self.parts))
            if isinstance(extra, dict):
                payload.update(extra)
        payload[self.parts_key] = [dict(record) for record in self.parts]
        payload["run_complete"] = bool(run_complete)
        payload["orphaned_parts"] = (
            list(self.journal.orphaned_parts()) if self.journal is not None else []
        )
        payload["skipped_parts"] = sorted(self.skipped_parts)
        return payload

    def write_partial(self) -> dict:
        payload = self.payload(False)
        write_json_atomic(self.path, payload)
        self.writes += 1
        return payload

    def write_final(self) -> dict:
        payload = self.payload(True)
        write_json_atomic(self.path, payload)
        self.writes += 1
        return payload


__all__ = [
    "DEFAULT_PART_TIMEOUT_S",
    "DEFAULT_PHASE_TIMEOUT_S",
    "JOURNAL_FILENAME",
    "REPORT_FILENAME",
    "WATCHDOG_LOG_FILENAME",
    "EVENT_PART_START",
    "EVENT_PART_FINISH",
    "EVENT_PHASE",
    "PHASE_ASSEMBLY",
    "PHASE_UNIFIED_STEP",
    "PHASE_REPORT",
    "TIMEOUT_STATUS",
    "ProgressJournal",
    "PartGuard",
    "ReportAccumulator",
    "read_journal_events",
    "finished_parts",
    "completed_parts",
    "orphaned_parts",
    "finish_records",
    "parse_skip_parts",
    "arm_hard_timeout",
    "disarm_hard_timeout",
    "hard_timeout",
    "part_guard",
    "write_json_atomic",
    "skipped_record",
]
