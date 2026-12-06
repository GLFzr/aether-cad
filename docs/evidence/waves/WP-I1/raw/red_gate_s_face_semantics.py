#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""Product-level proven-red probe for WP-I1 / register M08 (read-only Gate-S instrumentation).

Executes two `/api/evaluate` calls on the shipped `aether-app --serve` HTTP API with one declared
parameter moved (`@param T` 25 mm -> 30 mm) and compares the product snapshots **per face id**:

* the shipped assertion `face_id_stable` only compares the *id list*, so it passes here even though
  the ids no longer name the same faces;
* the proposed assertion `face_semantics_stable` pairs each `face_id` with the entity semantics the
  snapshot already carries (`surface_kind` + outward `normal` + `is_inner_cavity`) and requires the
  pair to be unchanged.

The probe writes one JSON record with the observed id lists, the moved semantic ids, the volumes
(so the parameter change is shown to be real) and the verdict the proposed assertion would return.

This file is evidence, not shipped test code; it uses only `tools/gate_s/driver.py` read-only.

Command:
    python docs/evidence/waves/WP-I1/raw/red_gate_s_face_semantics.py \
        --binary /tmp/aether-app-master.exe \
        --out docs/evidence/waves/WP-I1/raw/red_gate_s_face_semantics.json
"""
import argparse
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", "..", "..", ".."))
sys.path.insert(0, os.path.join(REPO, "tools", "gate_s"))

import driver  # noqa: E402

MODEL = os.path.join(REPO, "docs", "evidence", "deep_test", "models", "s02b_bracket_nochamfer.aether")


def face_semantics(raw_bytes):
    """`face_id -> (surface_kind, normal rounded, is_inner_cavity)` of the last snapshot."""
    payload = json.loads(raw_bytes)
    snapshots = payload.get("snapshots") or []
    if not snapshots:
        raise SystemExit("no snapshot in the evaluate response: %r" % (payload.get("error"),))
    last = snapshots[-1]
    faces = {}
    for face in last.get("faces") or []:
        normal = face.get("normal")
        faces[int(face["face_id"])] = (
            face.get("surface_kind"),
            None if normal is None else [round(float(component), 6) for component in normal],
            bool(face.get("is_inner_cavity")),
        )
    return faces, last.get("volume_after_mm3"), last.get("faces")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--port", type=int, default=18735)
    args = parser.parse_args()

    source = open(MODEL, "r", encoding="utf-8").read()
    assert "param T = 25.0mm;" in source
    perturbed = source.replace("param T = 25.0mm;", "param T = 30.0mm;")

    log_dir = os.path.join(REPO, "target", "gate_s_logs")
    binary = args.binary if os.path.isabs(args.binary) else os.path.join(REPO, args.binary)
    server = driver.Server("default", binary, args.port, log_dir, 1.0)
    server.start()
    try:
        before_raw = server.evaluate(source)
        after_raw = server.evaluate(perturbed)
        before, before_volume, _ = face_semantics(before_raw["bytes"])
        after, after_volume, _ = face_semantics(after_raw["bytes"])
    finally:
        server.stop()

    shared = sorted(set(before) & set(after))
    moved = [face_id for face_id in shared if before[face_id] != after[face_id]]
    record = {
        "probe": "red_gate_s_face_semantics",
        "register_ids": ["M08", "R55"],
        "case": "proposed wp-i1-face-semantics-across-a-real-parameter-change",
        "model": "docs/evidence/deep_test/models/s02b_bracket_nochamfer.aether",
        "perturbation": "@param T = 25.0mm -> 30.0mm (declared range 15..40)",
        "binary": {
            "path": binary.replace("\\", "/"),
            "sha256": driver.sha256_file(binary),
            "mtime": time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(os.path.getmtime(binary))),
            "source": "red capture tree cd3e41b7e0bbdc298fe8e144b7e75e0e44a6b0ff build (WP-I1 work stashed; pre-WP-I1 product sources)",
        },
        "before_face_ids": sorted(before),
        "after_face_ids": sorted(after),
        "shipped_face_id_stable_assertion": {
            "ok": sorted(before) == sorted(after),
            "note": "the shipped C-AUDIT-M08-tnp assertion compares only the id list; it is "
                    "satisfied although the ids name different faces",
        },
        "volume_before_mm3": before_volume,
        "volume_after_mm3": after_volume,
        "moved_semantic_face_ids": moved,
        "moved_count": len(moved),
        "shared_count": len(shared),
        "proposed_face_semantics_stable_assertion": {
            "ok": not moved,
            "verdict_if_merged": "lie" if moved else "pass",
            "detail": "%d of %d shared face ids name a different face (surface kind / outward "
                      "normal / cavity side) after the parameter change (M08)" % (len(moved), len(shared)),
        },
    }
    out_path = args.out if os.path.isabs(args.out) else os.path.join(REPO, args.out)
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    with open(out_path, "w", encoding="utf-8") as handle:
        json.dump(record, handle, ensure_ascii=False, indent=2)
        handle.write("\n")
    print(json.dumps(record, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
