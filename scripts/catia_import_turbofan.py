import json
import math
import os
import sys
import time
import win32com.client
from catia_audit_common import audit_step_file, evaluate_volume_gate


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


def main():
    repo_root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    base_dir = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else os.path.join(repo_root, "exports", "turbofan")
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

    app = win32com.client.Dispatch("CATIA.Application")
    app.Visible = True
    app.DisplayFileAlerts = False

    # Close any leftover open windows cleanly without quitting CATIA
    while app.Documents.Count > 0:
        try:
            app.Documents.Item(1).Close()
        except Exception:
            break

    part_results = []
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
        rec = {
            "part_number": pn,
            "step_file": stp_file,
            "status": "FAIL",
            "bodies": 0,
            "hybrid_bodies": 0,
            "catia_volume_mm3": 0.0,
            "aether_volume_mm3": p["volume_mm3"],
            "import_ms": 0.0,
            "error": None,
        }
        doc = None
        try:
            app.Documents.Open(stp_abs)
            doc = app.ActiveDocument
            part = doc.Part
            bodies = part.Bodies.Count
            hbodies = part.HybridBodies.Count
            shapes_count = 0
            vol_mm3 = 0.0
            if bodies >= 1:
                try:
                    main_body = part.Bodies.Item(1)
                    shapes_count = int(main_body.Shapes.Count)
                    spa = doc.GetWorkbench("SPAWorkbench")
                    ref = part.CreateReferenceFromObject(main_body)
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
            step_audit = audit_step_file(stp_abs)
            vol_gate = evaluate_volume_gate(vol_mm3, rec["aether_volume_mm3"], step_audit)
            rec.update(step_audit)
            rec.update(vol_gate)
            base_ok = bodies >= 1 and shapes_count >= 1 and hbodies == 0 and vol_mm3 > 0.0
            if base_ok and rec["volume_pass"]:
                rec["status"] = "OK"
            elif base_ok:
                rec["status"] = "VOLUME_MISMATCH"
            else:
                rec["status"] = "SURFACE_ONLY"
            pn_to_catpart[pn] = cat_abs
            print(
                f"  [{idx:02d}/{len(unique_masters)}] {stp_file}: {rec['status']} "
                f"repr={rec['step_repr_kind']} pcurves={rec['pcurve_count']} "
                f"bodies={bodies} shapes={shapes_count} hb={hbodies} "
                f"vol={vol_mm3:.1f} vs {rec['aether_volume_mm3']:.1f} mm3 "
                f"(delta={rec['volume_delta_pct']}%)",
                flush=True,
            )
        except Exception as e:
            rec["error"] = str(e)
            print(f"  [{idx:02d}/{len(unique_masters)}] {stp_file}: ERROR {e}")
        finally:
            rec["import_ms"] = (time.perf_counter() - t0) * 1000.0
            if doc is not None:
                try:
                    doc.Close()
                except Exception:
                    pass
        part_results.append(rec)

    # Assemble all 104 instances into CATProduct
    print(f"[CATIA] Assembling {len(parts_list)} components into CATProduct...")
    asm_ok = False
    asm_children = 0
    asm_error = None
    prod_abs = os.path.abspath(os.path.join(base_dir, "CFM56_7B_Turbofan_Assembled.CATProduct"))
    asm_doc = None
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

    # Verify Unified AP242 RGB Assembly STEP directly in CATIA
    unified_stp = os.path.abspath(os.path.join(base_dir, "CFM56_7B_Turbofan_Unified_Assembly.stp"))
    unified_children = 0
    unified_ok = False
    unified_error = None
    udoc = None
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

    vol_deltas = [r["volume_delta_pct"] for r in part_results if r.get("volume_delta_pct") is not None]
    vol_mismatches = sum(1 for r in part_results if r.get("status") == "VOLUME_MISMATCH")
    summary = {
        "unique_parts_total": len(unique_masters),
        "unique_parts_solid_ok": sum(1 for r in part_results if r["status"] == "OK"),
        "volume_mismatch_count": vol_mismatches,
        "max_volume_delta_pct": max(vol_deltas) if vol_deltas else None,
        "exact_step_parts": sum(1 for r in part_results if r.get("step_repr_kind") == "MANIFOLD_SOLID_BREP"),
        "faceted_step_parts": sum(1 for r in part_results if r.get("step_repr_kind") == "FACETED_BREP"),
        "catproduct_assembled": asm_ok,
        "catproduct_children": asm_children,
        "catproduct_error": asm_error,
        "unified_step_ok": unified_ok,
        "unified_step_children": unified_children,
        "unified_step_error": unified_error,
        "parts": part_results,
    }
    report_path = os.path.abspath(os.path.join(base_dir, "catia_import_report.json"))
    with open(report_path, "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=2, ensure_ascii=False)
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
