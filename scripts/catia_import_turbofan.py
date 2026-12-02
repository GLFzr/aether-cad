import argparse
import json
import math
import os
import sys
import time
import win32com.client
import catia_run_guard as guard
from catia_audit_common import audit_step_file, empty_step_audit, evaluate_volume_gate


def euler_matrix_xyz(rx_deg: float, ry_deg: float, rz_deg: float):
    """Return 3x3 rotation matrix matching nalgebra UnitQuaternion::from_euler_angles(rx, ry, rz) = Rz * Ry * Rx."""
    rx = math.radians(rx_deg)
    ry = math.radians(ry_deg)
    rz = math.radians(rz_deg)
    cx, sx = math.cos(rx), math.sin(rx)
    cy, sy = math.cos(ry), math.sin(ry)
    cz, sz = math.cos(rz), math.sin(rz)

    r00 = cz * cy
    r01 = cz * sy * sx - sz * cx
    r02 = cz * sy * cx + sz * sx
    r10 = sz * cy
    r11 = sz * sy * sx + cz * cx
    r12 = sz * sy * cx - cz * sx
    r20 = -sy
    r21 = cy * sx
    r22 = cy * cx
    # CATIA SetComponents takes column vectors [c0, c1, c2, translation]
    return (r00, r10, r20, r01, r11, r21, r02, r12, r22)


def set_camera_view(viewer, eye, target, up, reframe: bool = True, field_of_view_deg: float = None):
    vp = viewer.Viewpoint3D
    vp.PutOrigin(list(eye))
    dx = target[0] - eye[0]
    dy = target[1] - eye[1]
    dz = target[2] - eye[2]
    L = math.sqrt(dx * dx + dy * dy + dz * dz) or 1.0
    vp.PutSightDirection([dx / L, dy / L, dz / L])
    vp.PutUpDirection(list(up))
    if reframe:
        viewer.Reframe()
    else:
        try:
            vp.FocusDistance = L
        except Exception:
            pass
    if field_of_view_deg is not None:
        try:
            vp.FieldOfView = field_of_view_deg
        except Exception:
            pass
    viewer.Update()


def parse_args(argv=None):
    """Parse the optional CLI.  With no flags the script behaves as it always did."""
    parser = argparse.ArgumentParser(
        prog="catia_import_turbofan.py",
        description=(
            "Convert CFM56-7B turbofan STEP parts to CATPart in CATIA V5, measure each "
            "solid volume, assemble the CATProduct and capture screenshots."
        ),
        epilog=(
            "The run is crash-safe: catia_progress.jsonl is appended (and flushed) per "
            "part, catia_import_report.json is rewritten atomically after every part, and "
            "a blocked CATIA COM call is killed by the per-part watchdog.  With no flags "
            "the script behaves exactly as before.  CATIA is never quit."
        ),
    )
    parser.add_argument(
        "base_dir",
        nargs="?",
        default=None,
        help="export directory (default: <repo>/exports/turbofan)",
    )
    parser.add_argument(
        "--part-timeout",
        type=float,
        default=guard.DEFAULT_PART_TIMEOUT_S,
        metavar="SECONDS",
        help="per-part hard timeout; a blocked COM call hard-exits after this "
             "(default: %(default)s; <=0 disables the watchdog)",
    )
    parser.add_argument(
        "--phase-timeout",
        type=float,
        default=guard.DEFAULT_PHASE_TIMEOUT_S,
        metavar="SECONDS",
        help="assembly/unified-STEP phase hard timeout "
             "(default: %(default)s; <=0 disables)",
    )
    parser.add_argument(
        "--skip-parts",
        default="",
        metavar="PN,PN,...",
        help="comma-separated part numbers that timed out on a previous attempt; "
             "they are reported with status TIMEOUT and never retried",
    )
    parser.add_argument(
        "--resume",
        action="store_true",
        help="replay finished parts from catia_progress.jsonl instead of re-importing them",
    )
    return parser.parse_args(argv)


def _base_part_record(p):
    """Per-part record with the historical turbofan shape (consumers rely on it)."""
    return {
        "part_number": p["part_number"],
        "step_file": p["step_file"],
        "status": "FAIL",
        "bodies": 0,
        "shapes_count": 0,
        "hybrid_bodies": 0,
        "catia_volume_mm3": 0.0,
        "aether_volume_mm3": p["volume_mm3"],
        "import_ms": 0.0,
        "error": None,
    }


def _apply_step_audit(rec, stp_abs, catia_vol_mm3, aether_vol_mm3):
    """Merge STEP audit + volume-gate fields into ``rec`` without ever raising."""
    try:
        step_audit = audit_step_file(stp_abs)
    except Exception as exc:  # missing/unreadable STEP must not abort the run
        step_audit = empty_step_audit()
        previous = rec.get("error")
        rec["error"] = f"{previous}; STEP audit failed: {exc}" if previous else f"STEP audit failed: {exc}"
    rec.update(step_audit)
    rec.update(evaluate_volume_gate(catia_vol_mm3, aether_vol_mm3, step_audit))
    return rec


def _summary_from_parts(parts):
    """Part-derived summary counters, recomputed on every incremental report write."""
    vol_deltas = [r["volume_delta_pct"] for r in parts if r.get("volume_delta_pct") is not None]
    return {
        "unique_parts_solid_ok": sum(1 for r in parts if r.get("status") == "OK"),
        "volume_mismatch_count": sum(1 for r in parts if r.get("status") == "VOLUME_MISMATCH"),
        "max_volume_delta_pct": max(vol_deltas) if vol_deltas else None,
        "exact_step_parts": sum(
            1 for r in parts if r.get("step_repr_kind") == "MANIFOLD_SOLID_BREP"
        ),
        "faceted_step_parts": sum(
            1 for r in parts if r.get("step_repr_kind") == "FACETED_BREP"
        ),
    }


def main(argv=None):
    args = parse_args(argv)
    repo_root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    base_dir = (
        os.path.abspath(args.base_dir)
        if args.base_dir
        else os.path.join(repo_root, "exports", "turbofan")
    )
    manifest_path = os.path.join(base_dir, "cfm56_turbofan_manifest.json")
    parts_dir = os.path.join(base_dir, "parts")
    catparts_dir = os.path.join(base_dir, "catia_parts")
    shots_dir = os.path.join(base_dir, "screenshots")
    os.makedirs(catparts_dir, exist_ok=True)
    os.makedirs(shots_dir, exist_ok=True)

    with open(manifest_path, "r", encoding="utf-8") as f:
        manifest = json.load(f)

    parts_list = manifest["parts"]
    # Collect unique STEP master files in build order
    unique_masters = []
    seen_pn = set()
    for p in parts_list:
        pn = p["part_number"]
        if pn not in seen_pn:
            seen_pn.add(pn)
            unique_masters.append(p)

    journal = guard.ProgressJournal(base_dir)
    skip_parts = guard.parse_skip_parts(args.skip_parts)
    accumulator = guard.ReportAccumulator(
        os.path.abspath(os.path.join(base_dir, "catia_import_report.json")),
        fields={
            "unique_parts_total": len(unique_masters),
            "catproduct_assembled": False,
            "catproduct_children": 0,
            "catproduct_error": None,
            "unified_step_ok": False,
            "unified_step_children": 0,
            "unified_step_error": None,
            "part_timeout_s": args.part_timeout,
            "phase_timeout_s": args.phase_timeout,
        },
        journal=journal,
        summary_fn=_summary_from_parts,
        skipped_parts=skip_parts,
    )
    if not os.path.exists(accumulator.path):
        # On a resumed run keep the previous partial report (with its finished
        # parts) on disk until replay rewrites it record by record.
        accumulator.write_partial()
    resumed_records = journal.finish_records() if args.resume else {}

    app = win32com.client.Dispatch("CATIA.Application")
    app.Visible = True
    app.DisplayFileAlerts = False

    # Close any leftover open windows cleanly without quitting CATIA
    while app.Documents.Count > 0:
        try:
            app.Documents.Item(1).Close()
        except Exception:
            break

    pn_to_catpart = {}

    print(f"[CATIA] Converting {len(unique_masters)} unique STEP parts -> CATPart...")
    for idx, p in enumerate(unique_masters, 1):
        pn = p["part_number"]
        stp_file = p["step_file"]
        stp_abs = os.path.abspath(os.path.join(parts_dir, stp_file))
        cat_abs = os.path.abspath(
            os.path.join(catparts_dir, os.path.splitext(stp_file)[0] + ".CATPart")
        )
        t0 = time.perf_counter()
        rec = _base_part_record(p)

        if pn in skip_parts or stp_file in skip_parts:
            # Killed by the watchdog on a previous attempt: report it, never retry it.
            rec = guard.skipped_record(rec, args.part_timeout)
            _apply_step_audit(rec, stp_abs, rec["catia_volume_mm3"], rec["aether_volume_mm3"])
            journal.part_finish(pn, guard.TIMEOUT_STATUS, rec, 0.0)
            accumulator.add_part(rec)
            print(
                f"  [{idx:02d}/{len(unique_masters):02d}] {stp_file}: TIMEOUT "
                "(skipped after a previous watchdog kill)"
            )
            continue

        resumed = resumed_records.get(pn)
        if (
            args.resume
            and isinstance(resumed, dict)
            and resumed.get("status") != guard.TIMEOUT_STATUS
            and os.path.exists(cat_abs)
        ):
            # Finished on a previous attempt: replay the journaled record, no CATIA work.
            rec = dict(resumed)
            pn_to_catpart[pn] = cat_abs
            accumulator.add_part(rec)
            print(
                f"  [{idx:02d}/{len(unique_masters):02d}] {stp_file}: {rec.get('status')} "
                "(resumed from journal)"
            )
            continue

        try:
            with guard.part_guard(journal, pn, args.part_timeout) as part:
                accumulator.write_partial()  # journal now lists this part as in-flight
                doc = None
                com_failed = False
                try:
                    app.Documents.Open(stp_abs)
                    doc = app.ActiveDocument
                    part_obj = doc.Part
                    bodies = part_obj.Bodies.Count
                    hbodies = part_obj.HybridBodies.Count
                    shapes_count = 0
                    vol_mm3 = 0.0
                    if bodies >= 1:
                        try:
                            main_body = part_obj.Bodies.Item(1)
                            shapes_count = int(main_body.Shapes.Count)
                            spa = doc.GetWorkbench("SPAWorkbench")
                            ref = part_obj.CreateReferenceFromObject(main_body)
                            meas = spa.GetMeasurable(ref)
                            vol_mm3 = float(meas.Volume) * 1e9
                        except Exception:
                            vol_mm3 = 0.0
                    if os.path.exists(cat_abs):
                        os.remove(cat_abs)
                    doc.SaveAs(cat_abs)
                    rec["bodies"] = int(bodies)
                    rec["shapes_count"] = shapes_count
                    rec["hybrid_bodies"] = int(hbodies)
                    rec["catia_volume_mm3"] = vol_mm3
                    pn_to_catpart[pn] = cat_abs
                except Exception as exc:
                    # A bad STEP must never abort the run: record FAIL and continue.
                    com_failed = True
                    rec["status"] = "FAIL"
                    rec["error"] = str(exc)
                finally:
                    rec["import_ms"] = (time.perf_counter() - t0) * 1000.0
                    if doc is not None:
                        try:
                            doc.Close()
                        except Exception:
                            pass
                _apply_step_audit(
                    rec,
                    stp_abs,
                    rec["catia_volume_mm3"],
                    rec["aether_volume_mm3"],
                )
                base_ok = (
                    rec["bodies"] >= 1
                    and rec["shapes_count"] >= 1
                    and rec["hybrid_bodies"] == 0
                    and rec["catia_volume_mm3"] > 0.0
                )
                if com_failed:
                    pass  # keep the failure (and its error) from the COM step
                elif base_ok and rec["volume_pass"]:
                    rec["status"] = "OK"
                elif base_ok:
                    rec["status"] = "VOLUME_MISMATCH"
                else:
                    rec["status"] = "SURFACE_ONLY"
                part.set_record(rec)
        except Exception as exc:  # journal/report I/O failures: keep the loop alive
            rec["status"] = "FAIL"
            rec["error"] = str(exc)
            rec["import_ms"] = (time.perf_counter() - t0) * 1000.0
        accumulator.add_part(rec)
        print(
            f"  [{idx:02d}/{len(unique_masters):02d}] {stp_file}: {rec['status']} "
            f"repr={rec.get('step_repr_kind')} pcurves={rec.get('pcurve_count')} "
            f"bodies={rec['bodies']} shapes={rec['shapes_count']} hb={rec['hybrid_bodies']} "
            f"vol={rec['catia_volume_mm3']:.1f} vs {rec['aether_volume_mm3']:.1f} mm3 "
            f"(delta={rec.get('volume_delta_pct')}%)",
            flush=True,
        )

    # Assemble all 104 instances into CATProduct
    print(f"[CATIA] Assembling {len(parts_list)} components into CATProduct...")
    asm_ok = False
    asm_children = 0
    asm_error = None
    prod_abs = os.path.abspath(os.path.join(base_dir, "CFM56_7B_Turbofan_Assembled.CATProduct"))
    asm_doc = None
    journal.phase(guard.PHASE_ASSEMBLY)
    asm_watchdog_armed = guard.arm_hard_timeout(args.phase_timeout, journal)
    try:
        asm_doc = app.Documents.Add("Product")
        root_prod = asm_doc.Product
        root_prod.PartNumber = "CFM56_7B_TURBOFAN_CUTAWAY"
        products = root_prod.Products

        for idx, inst in enumerate(parts_list):
            pn = inst["part_number"]
            cat_abs = pn_to_catpart.get(pn)
            if not cat_abs:
                continue
            before_n = products.Count
            products.AddComponentsFromFiles([cat_abs], "All")
            if products.Count > before_n:
                comp = products.Item(products.Count)
                try:
                    comp.Name = inst["instance_name"]
                except Exception:
                    pass
                tx, ty, tz = inst["translation_mm"]
                rx, ry, rz = inst["rotation_deg"]
                m = euler_matrix_xyz(rx, ry, rz)
                comp.Position.SetComponents((*m, float(tx), float(ty), float(tz)))

        asm_children = int(products.Count)
        if os.path.exists(prod_abs):
            os.remove(prod_abs)
        asm_doc.SaveAs(prod_abs)

        win = app.ActiveWindow
        viewer = win.ActiveViewer
        try:
            viewer.RenderingMode = 1  # Shading with Edges
        except Exception:
            pass
        # Cutaway open sector faces (-Y, +Z) after 195 deg rotation (75..195 deg open)
        cx, cy, cz = 1350.0, 0.0, 0.0
        views = [
            ("turbofan_cutaway_hero.jpg", (cx - 2100.0, cy - 2300.0, cz + 1450.0), (cx, cy, cz), (0.0, 0.0, 1.0), True, None),
            ("turbofan_front34_fan.jpg", (-1700.0, -1800.0, 1100.0), (950.0, 0.0, 0.0), (0.0, 0.0, 1.0), True, None),
            ("turbofan_side_cutaway.jpg", (1350.0, -3400.0, 100.0), (1350.0, 0.0, 0.0), (0.0, 0.0, 1.0), True, None),
            ("turbofan_agb_gears.jpg", (1470.0, -450.0, -320.0), (1470.0, 0.0, -518.0), (0.0, 0.0, 1.0), False, 35.0),
            ("turbofan_fan_blade_detail.jpg", (-320.0, -780.0, 720.0), (620.0, 0.0, 420.0), (0.0, 0.0, 1.0), False, 35.0),
        ]
        for fname, eye, tgt, up, refr, fov in views:
            set_camera_view(viewer, eye, tgt, up, reframe=refr, field_of_view_deg=fov)
            viewer.CaptureToFile(5, os.path.abspath(os.path.join(shots_dir, fname)))
        asm_ok = asm_children == len(parts_list)
    except Exception as e:
        asm_error = str(e)
        print(f"[CATIA] CATProduct assembly error: {e}")
    finally:
        if asm_doc is not None:
            try:
                asm_doc.Close()
            except Exception:
                pass
        if asm_watchdog_armed:
            guard.disarm_hard_timeout()

    # Verify Unified AP242 RGB Assembly STEP directly in CATIA
    unified_stp = os.path.abspath(os.path.join(base_dir, "CFM56_7B_Turbofan_Unified_Assembly.stp"))
    unified_children = 0
    unified_ok = False
    unified_error = None
    udoc = None
    journal.phase(guard.PHASE_UNIFIED_STEP)
    unified_watchdog_armed = guard.arm_hard_timeout(args.phase_timeout, journal)
    try:
        print("[CATIA] Opening CFM56_7B_Turbofan_Unified_Assembly.stp...")
        app.Documents.Open(unified_stp)
        udoc = app.ActiveDocument
        uprod = udoc.Product
        unified_children = int(uprod.Products.Count)
        win = app.ActiveWindow
        viewer = win.ActiveViewer
        try:
            viewer.RenderingMode = 1
        except Exception:
            pass
        set_camera_view(viewer, (-850.0, -2350.0, 1350.0), (1350.0, 0.0, 0.0), (0.0, 0.0, 1.0))
        viewer.CaptureToFile(5, os.path.abspath(os.path.join(shots_dir, "turbofan_unified_catia.jpg")))
        unified_ok = unified_children > 0
    except Exception as e:
        unified_error = str(e)
        print(f"[CATIA] Unified STEP open error: {e}")
    finally:
        if udoc is not None:
            try:
                udoc.Close()
            except Exception:
                pass
        if unified_watchdog_armed:
            guard.disarm_hard_timeout()

    journal.phase(guard.PHASE_REPORT)
    accumulator.fields.update(
        {
            "catproduct_assembled": asm_ok,
            "catproduct_children": asm_children,
            "catproduct_error": asm_error,
            "unified_step_ok": unified_ok,
            "unified_step_children": unified_children,
            "unified_step_error": unified_error,
        }
    )
    summary = accumulator.write_final()
    journal.close()
    report_path = accumulator.path
    vol_mismatches = summary["volume_mismatch_count"]
    print(f"[CATIA] Report written -> {report_path}")
    print(
        f"[CATIA] SUMMARY: solids={summary['unique_parts_solid_ok']}/{summary['unique_parts_total']}, "
        f"vol_mismatches={vol_mismatches}, max_delta={summary['max_volume_delta_pct']}%, "
        f"exact={summary['exact_step_parts']}, faceted={summary['faceted_step_parts']}, "
        f"CATProduct={asm_children}/{len(parts_list)} (ok={asm_ok}), "
        f"Unified={unified_children} (ok={unified_ok})"
    )
    if summary["unique_parts_solid_ok"] != summary["unique_parts_total"] or vol_mismatches > 0:
        sys.exit(1)


if __name__ == "__main__":
    main()
