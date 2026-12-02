# -*- coding: utf-8 -*-
"""Import modular Porsche 911 STEP AP242 parts into CATIA V5-6R2022,
inspect each part's solid volume & bounding box in CATIA, save individual .CATPart files,
assemble all 37 detachable components into a Porsche911_992.CATProduct, and capture screenshots."""
from __future__ import annotations

import json
import math
import os
import sys
import time

import pythoncom
import win32com.client
from catia_audit_common import audit_step_file, evaluate_volume_gate


def connect_catia():
    pythoncom.CoInitialize()
    try:
        app = win32com.client.GetActiveObject("CATIA.Application")
        launched = False
    except Exception:
        app = win32com.client.Dispatch("CATIA.Application")
        launched = True
    try:
        app.Visible = True
        app.DisplayFileAlerts = False
    except Exception:
        pass
    return app, launched


def euler_matrix(t, r_deg):
    rx, ry, rz = (math.radians(a) for a in r_deg)
    cx, sx = math.cos(rx), math.sin(rx)
    cy, sy = math.cos(ry), math.sin(ry)
    cz, sz = math.cos(rz), math.sin(rz)
    m = [
        [cz * cy, cz * sy * sx - sz * cx, cz * sy * cx + sz * sx],
        [sz * cy, sz * sy * sx + cz * cx, sz * sy * cx - cz * sx],
        [-sy, cy * sx, cy * cx],
    ]
    return [
        m[0][0], m[0][1], m[0][2],
        m[1][0], m[1][1], m[1][2],
        m[2][0], m[2][1], m[2][2],
        t[0], t[1], t[2],
    ]


def measure_active_part(app, doc):
    """Measure CATIA solid volume (mm3) and body count without calling Quit."""
    part = doc.Part
    bodies = part.Bodies
    body_count = bodies.Count
    main_vol_mm3 = 0.0
    shape_count = 0
    try:
        spa = doc.GetWorkbench("SPAWorkbench")
        for bi in range(1, bodies.Count + 1):
            b = bodies.Item(bi)
            shape_count += b.Shapes.Count
            try:
                ref = part.CreateReferenceFromObject(b)
                m = spa.GetMeasurable(ref)
                main_vol_mm3 += m.Volume * 1e9  # CATIA Volume is m^3 -> mm^3
            except Exception:
                pass
    except Exception:
        pass
    return {
        "bodies": body_count,
        "shapes": shape_count,
        "catia_volume_mm3": round(main_vol_mm3, 2),
    }


def main():
    repo_root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    base_dir = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else os.path.join(repo_root, "exports", "porsche911")
    manifest_path = os.path.join(base_dir, "porsche_911_assembly_manifest.json")
    parts_dir = os.path.join(base_dir, "parts")
    catparts_dir = os.path.join(base_dir, "catparts")
    shots_dir = os.path.join(base_dir, "catia_shots")
    os.makedirs(catparts_dir, exist_ok=True)
    os.makedirs(shots_dir, exist_ok=True)

    with open(manifest_path, "r", encoding="utf-8") as f:
        manifest = json.load(f)

    app, _launched = connect_catia()

    aether_vol_by_step = {}
    for p in manifest["parts"]:
        if p["step_file"] not in aether_vol_by_step and "volume_mm3" in p:
            aether_vol_by_step[p["step_file"]] = float(p["volume_mm3"])

    unique_steps = sorted(set(p["step_file"] for p in manifest["parts"]))
    catpart_map = {}
    import_results = []

    print(f"Importing {len(unique_steps)} unique STEP files into CATIA V5-6R2022...")
    for stp_name in unique_steps:
        stp_path = os.path.abspath(os.path.join(parts_dir, stp_name))
        catpart_name = os.path.splitext(stp_name)[0] + ".CATPart"
        catpart_path = os.path.abspath(os.path.join(catparts_dir, catpart_name))

        t0 = time.time()
        aether_vol = aether_vol_by_step.get(stp_name, 0.0)
        rec = {"step_file": stp_name, "catpart_file": catpart_name, "aether_volume_mm3": aether_vol}
        try:
            _opened = app.Documents.Open(stp_path)
            doc = app.ActiveDocument
            stats = measure_active_part(app, doc)
            rec.update(stats)
            step_audit = audit_step_file(stp_path)
            vol_gate = evaluate_volume_gate(stats["catia_volume_mm3"], aether_vol, step_audit)
            rec.update(step_audit)
            rec.update(vol_gate)
            doc.SaveAs(catpart_path)
            doc.Close()
            catpart_map[stp_name] = catpart_path
            rec["status"] = "OK" if vol_gate["volume_pass"] else "VOLUME_MISMATCH"
            rec["elapsed_s"] = round(time.time() - t0, 2)
            print(
                f"  [{rec['status']}] {stp_name:<32} | repr={rec['step_repr_kind']} "
                f"vol={stats['catia_volume_mm3']:.1f} vs {aether_vol:.1f}mm3 "
                f"(delta={rec['volume_delta_pct']}%) ({rec['elapsed_s']}s)"
            )
        except Exception as e:
            rec["status"] = "FAIL"
            rec["error"] = str(e)[:200]
            rec["elapsed_s"] = round(time.time() - t0, 2)
            print(f"  [FAIL] {stp_name}: {rec['error']}")
            try:
                if app.Documents.Count > 0:
                    app.ActiveDocument.Close()
            except Exception:
                pass
        import_results.append(rec)

    # Assemble full Porsche 911 Product in CATIA V5
    prod_path = os.path.abspath(os.path.join(base_dir, "Porsche911_992_Assembled.CATProduct"))
    prod_doc = app.Documents.Add("Product")
    root_prod = prod_doc.Product
    root_prod.PartNumber = "PORSCHE_911_992_CARRERA"
    products = root_prod.Products

    asm_added = []
    asm_failed = []
    for p in manifest["parts"]:
        stp_name = p["step_file"]
        cp = catpart_map.get(stp_name)
        if not cp or not os.path.exists(cp):
            asm_failed.append({"instance": p["instance_name"], "reason": "missing CATPart"})
            continue
        before = products.Count
        try:
            products.AddComponentsFromFiles([cp], "All")
            if products.Count > before:
                comp = products.Item(products.Count)
                comp.Name = p["instance_name"]
                comp.Position.SetComponents(euler_matrix(p["translation_mm"], p["rotation_deg"]))
                asm_added.append(p["instance_name"])
            else:
                asm_failed.append({"instance": p["instance_name"], "reason": "AddComponentsFromFiles added 0"})
        except Exception as e:
            asm_failed.append({"instance": p["instance_name"], "reason": str(e)[:120]})

    prod_doc.SaveAs(prod_path)
    print(f"Saved CATProduct: {prod_path} ({len(asm_added)} instances)")

    # Capture Isometric, Side, and Front views in CATIA V5
    shots = {}
    try:
        win = app.ActiveWindow
        viewer = win.ActiveViewer
        cam = viewer.Viewpoint3D

        # Reframe Iso
        viewer.Reframe()
        iso_path = os.path.abspath(os.path.join(shots_dir, "porsche911_catia_iso.jpg"))
        viewer.CaptureToFile(5, iso_path)
        shots["iso"] = iso_path

        # Side profile (-Y looking toward +Y, +Z up)
        cam.PutOrigin([2260.0, -5200.0, 620.0])
        cam.PutSightDirection([0.0, 1.0, 0.0])
        cam.PutUpDirection([0.0, 0.0, 1.0])
        viewer.Reframe()
        side_path = os.path.abspath(os.path.join(shots_dir, "porsche911_catia_side.jpg"))
        viewer.CaptureToFile(5, side_path)
        shots["side"] = side_path

        # Front 3/4 view
        cam.PutOrigin([-2800.0, -3200.0, 1650.0])
        cam.PutSightDirection([0.75, 0.58, -0.25])
        cam.PutUpDirection([0.0, 0.0, 1.0])
        viewer.Reframe()
        front34_path = os.path.abspath(os.path.join(shots_dir, "porsche911_catia_front34.jpg"))
        viewer.CaptureToFile(5, front34_path)
        shots["front34"] = front34_path

        # Rear 3/4 view
        cam.PutOrigin([6800.0, -3000.0, 1650.0])
        cam.PutSightDirection([-0.75, 0.58, -0.25])
        cam.PutUpDirection([0.0, 0.0, 1.0])
        viewer.Reframe()
        rear34_path = os.path.abspath(os.path.join(shots_dir, "porsche911_catia_rear34.jpg"))
        viewer.CaptureToFile(5, rear34_path)
        shots["rear34"] = rear34_path
    except Exception as e:
        shots["error"] = str(e)[:200]

    try:
        prod_doc.Close()
    except Exception:
        pass

    # Verify opening unified multi-part AP242 RGB STEP assembly directly in CATIA V5
    unified_stp = os.path.abspath(os.path.join(base_dir, "Porsche911_992_Unified_Assembly.stp"))
    unified_res = {"path": unified_stp}
    if os.path.exists(unified_stp):
        t0 = time.time()
        try:
            _opened = app.Documents.Open(unified_stp)
            udoc = app.ActiveDocument
            try:
                uprod = udoc.Product
                unified_res["root_part_number"] = uprod.PartNumber
                unified_res["children_count"] = uprod.Products.Count
            except Exception as ue:
                unified_res["product_warn"] = str(ue)[:150]
            try:
                win = app.ActiveWindow
                viewer = win.ActiveViewer
                cam = viewer.Viewpoint3D
                cam.PutOrigin([-2800.0, -3200.0, 1650.0])
                cam.PutSightDirection([0.75, 0.58, -0.25])
                cam.PutUpDirection([0.0, 0.0, 1.0])
                viewer.Reframe()
                unified_shot = os.path.abspath(os.path.join(shots_dir, "porsche911_unified_catia.jpg"))
                viewer.CaptureToFile(5, unified_shot)
                shots["unified_asm"] = unified_shot
            except Exception as se:
                unified_res["shot_warn"] = str(se)[:150]
            udoc.Close()
            unified_res["status"] = "OK"
            unified_res["elapsed_s"] = round(time.time() - t0, 2)
            print(f"Unified Assembly STEP [OK]: children={unified_res.get('children_count')} ({unified_res['elapsed_s']}s)")
        except Exception as e:
            unified_res["status"] = "FAIL"
            unified_res["error"] = str(e)[:200]
            unified_res["elapsed_s"] = round(time.time() - t0, 2)
            print(f"Unified Assembly STEP [FAIL]: {unified_res['error']}")

    vol_deltas = [r["volume_delta_pct"] for r in import_results if r.get("volume_delta_pct") is not None]
    vol_mismatches = sum(1 for r in import_results if r.get("status") == "VOLUME_MISMATCH")
    summary = {
        "unique_parts_total": len(unique_steps),
        "unique_parts_solid_ok": sum(1 for r in import_results if r.get("status") == "OK"),
        "volume_mismatch_count": vol_mismatches,
        "max_volume_delta_pct": max(vol_deltas) if vol_deltas else None,
        "exact_step_parts": sum(1 for r in import_results if r.get("step_repr_kind") == "MANIFOLD_SOLID_BREP"),
        "faceted_step_parts": sum(1 for r in import_results if r.get("step_repr_kind") == "FACETED_BREP"),
        "catpart_imports": import_results,
        "assembled_count": len(asm_added),
        "failed_count": len(asm_failed),
        "asm_failed": asm_failed,
        "catproduct_path": prod_path,
        "unified_assembly": unified_res,
        "screenshots": shots,
    }
    out_summary = os.path.join(base_dir, "catia_import_report.json")
    with open(out_summary, "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=2, ensure_ascii=False)
    print(f"Wrote CATIA report: {out_summary}")
    if summary["unique_parts_solid_ok"] != summary["unique_parts_total"] or vol_mismatches > 0:
        sys.exit(1)


if __name__ == "__main__":
    main()
