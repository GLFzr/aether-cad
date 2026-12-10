#!/usr/bin/env python3
"""
AETHER-CAD Spec-to-CAD Automated Audit Gate (Zero External Dependencies).

Audits exported CAD directories (STEP AP242/AP214/AP203 files, SVG drawings, and
optional build manifest + spec_contract.json) to catch issues that clash-only BVH
checks miss:
  1. STEP representation downgrades (FACETED_BREP / DEGRADED markers on exact parts)
  2. Single-part & unified assembly STEP byte budgets
  3. Temporary/boolean-artifact PRODUCT names (*_Sub*, *_Union*, PartNNN, Symmetry)
  4. Flat vs hierarchical NEXT_ASSEMBLY_USAGE_OCCURRENCE assembly trees
  5. STEP FILE_NAME timestamp drift against current local/build date
  6. 2D SVG engineering drawing viewBox out-of-bounds clipping
  7. Section-cut SVG missing dimension text / suspicious horizontal cut plane
  8. Manifest vs spec_contract.json envelope, per-part BOM-vs-geometry mass drift,
     mixed active LODs, and missing 5D physical verification evidence

Usage:
  python audit_spec_cad.py --export-dir G:/newcad/exports/fsec_battery
  python audit_spec_cad.py --export-dir G:/newcad/exports/fsec_battery --contract spec_contract.json --strict
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import re
import sys
import xml.etree.ElementTree as ET
from dataclasses import dataclass, asdict
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple


DEFAULT_FORBIDDEN_PRODUCT_PATTERNS = [
    r"^Part\d+",
    r"^_?NPart",
    r"Symmetry",
    r"_Sub",
    r"_Union",
    r"^Bus_Union",
    r"^Cell_Plus",
    r"^EP_Sub",
    r"^Ep_Sub",
    r"^Lid_Sub",
    r"^Tray_Sub",
    r"^Fan_Union",
    r"^HV_BusU",
]

MAX_TEXT_READ_BYTES = 80 * 1024 * 1024  # 80 MB safety guard per STEP file


@dataclass
class Finding:
    severity: str  # P0, P1, P2, INFO
    category: str
    target: str
    message: str


def add_finding(
    findings: List[Finding],
    severity: str,
    category: str,
    target: str,
    message: str,
) -> None:
    findings.append(Finding(severity=severity, category=category, target=target, message=message))


def _read_text_safe(path: Path) -> str:
    size = path.stat().st_size
    if size > MAX_TEXT_READ_BYTES:
        with path.open("rb") as f:
            head = f.read(4 * 1024 * 1024)
            f.seek(max(0, size - 4 * 1024 * 1024))
            tail = f.read()
        return (head + b"\n/* TRUNCATED */\n" + tail).decode("utf-8", errors="replace")
    return path.read_text(encoding="utf-8", errors="replace")


def parse_step_file(path: Path) -> Dict[str, Any]:
    """Extract STEP header metadata, B-Rep solid counts, PRODUCT names, and NAUO hierarchy."""
    text = _read_text_safe(path)
    byte_len = path.stat().st_size

    # FILE_NAME('...', '2026-11-29T00:00:00', ...)
    file_name_match = re.search(
        r"FILE_NAME\s*\(\s*'([^']*)'\s*,\s*'([^']*)'", text, flags=re.IGNORECASE
    )
    step_header_name = file_name_match.group(1) if file_name_match else None
    step_timestamp = file_name_match.group(2) if file_name_match else None

    schema_match = re.search(
        r"FILE_SCHEMA\s*\(\s*\(\s*'([^']*)'", text, flags=re.IGNORECASE
    )
    file_schema = schema_match.group(1) if schema_match else None

    manifold_count = len(re.findall(r"=\s*MANIFOLD_SOLID_BREP\s*\(", text))
    faceted_count = len(re.findall(r"=\s*FACETED_BREP\s*\(", text))
    degraded_markers = len(re.findall(r"DEGRADED\s*:", text))

    # Map entity IDs for PRODUCT / PRODUCT_DEFINITION_FORMATION / PRODUCT_DEFINITION / NAUO
    products: Dict[str, str] = {}
    for m in re.finditer(r"(#\d+)\s*=\s*PRODUCT\s*\(\s*'([^']*)'\s*,\s*'([^']*)'", text):
        eid, pid, pname = m.group(1), m.group(2), m.group(3)
        products[eid] = pname or pid

    pdf_to_prod: Dict[str, str] = {}
    for m in re.finditer(
        r"(#\d+)\s*=\s*PRODUCT_DEFINITION_FORMATION(?:_WITH_SPECIFIED_SOURCE)?\s*\([^,]*,[^,]*,\s*(#\d+)",
        text,
    ):
        pdf_to_prod[m.group(1)] = products.get(m.group(2), m.group(2))

    pd_to_prod: Dict[str, str] = {}
    for m in re.finditer(
        r"(#\d+)\s*=\s*PRODUCT_DEFINITION\s*\([^,]*,[^,]*,\s*(#\d+)",
        text,
    ):
        pd_to_prod[m.group(1)] = pdf_to_prod.get(m.group(2), m.group(2))

    nauo_edges: List[Tuple[str, str]] = []
    for m in re.finditer(
        r"#\d+\s*=\s*NEXT_ASSEMBLY_USAGE_OCCURRENCE\s*\([^,]*,[^,]*,[^,]*,\s*(#\d+)\s*,\s*(#\d+)",
        text,
    ):
        parent_name = pd_to_prod.get(m.group(1), m.group(1))
        child_name = pd_to_prod.get(m.group(2), m.group(2))
        nauo_edges.append((parent_name, child_name))

    unique_parents = sorted({p for p, _ in nauo_edges})

    return {
        "file": str(path),
        "bytes": byte_len,
        "header_name": step_header_name,
        "timestamp": step_timestamp,
        "schema": file_schema,
        "manifold_solid_brep": manifold_count,
        "faceted_brep": faceted_count,
        "degraded_markers": degraded_markers,
        "product_count": len(products),
        "product_names": list(products.values()),
        "nauo_count": len(nauo_edges),
        "unique_nauo_parents": unique_parents,
    }


def _parse_translate(transform_attr: Optional[str]) -> Tuple[float, float]:
    """Extract cumulative translate(tx, ty) offset if present."""
    if not transform_attr:
        return 0.0, 0.0
    dx, dy = 0.0, 0.0
    for m in re.finditer(r"translate\(\s*([+-]?[\d.eE+-]+)(?:[\s,]+([+-]?[\d.eE+-]+))?\s*\)", transform_attr):
        dx += float(m.group(1))
        if m.group(2) is not None:
            dy += float(m.group(2))
    return dx, dy


def _extract_path_points(d_attr: str, dx: float, dy: float) -> List[Tuple[float, float]]:
    """Extract absolute coordinates from M/L/C/Q/S/T/A path tokens; approximates only absolute vertices cleanly."""
    pts: List[Tuple[float, float]] = []
    # Tokenize commands and numbers
    tokens = re.findall(r"[A-Za-z]|[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?", d_attr)
    cmd = ""
    i = 0
    cur_x, cur_y = 0.0, 0.0
    while i < len(tokens):
        tok = tokens[i]
        if tok.isalpha():
            cmd = tok
            i += 1
            continue
        upper = cmd.upper()
        rel = cmd.islower()
        if upper in ("M", "L", "T") and i + 1 < len(tokens):
            try:
                x, y = float(tokens[i]), float(tokens[i + 1])
            except ValueError:
                i += 1
                continue
            if rel:
                cur_x += x
                cur_y += y
            else:
                cur_x, cur_y = x, y
            pts.append((cur_x + dx, cur_y + dy))
            i += 2
            if upper == "M":
                cmd = "l" if rel else "L"
        elif upper == "H":
            x = float(tokens[i])
            cur_x = cur_x + x if rel else x
            pts.append((cur_x + dx, cur_y + dy))
            i += 1
        elif upper == "V":
            y = float(tokens[i])
            cur_y = cur_y + y if rel else y
            pts.append((cur_x + dx, cur_y + dy))
            i += 1
        elif upper in ("C", "S", "Q") and i + 1 < len(tokens):
            step = 6 if upper == "C" else 4
            if i + step - 1 < len(tokens):
                for pair_idx in range(0, step, 2):
                    px = float(tokens[i + pair_idx])
                    py = float(tokens[i + pair_idx + 1])
                    ax = cur_x + px if rel else px
                    ay = cur_y + py if rel else py
                    pts.append((ax + dx, ay + dy))
                cur_x, cur_y = pts[-1][0] - dx, pts[-1][1] - dy
                i += step
            else:
                i += 1
        elif upper == "A" and i + 6 < len(tokens):
            px, py = float(tokens[i + 5]), float(tokens[i + 6])
            cur_x = cur_x + px if rel else px
            cur_y = cur_y + py if rel else py
            pts.append((cur_x + dx, cur_y + dy))
            i += 7
        else:
            i += 1
    return pts


def audit_svg_file(path: Path, expected_vb: Optional[Tuple[float, float]] = None) -> Dict[str, Any]:
    """Check SVG viewBox geometry clipping and section-cut completeness."""
    text = _read_text_safe(path)
    root = ET.fromstring(text)

    vb_attr = root.attrib.get("viewBox")
    if vb_attr:
        parts = [float(x) for x in re.split(r"[\s,]+", vb_attr.strip()) if x]
        vb_min_x, vb_min_y, vb_w, vb_h = parts[0], parts[1], parts[2], parts[3]
    else:
        vb_min_x, vb_min_y = 0.0, 0.0
        vb_w = float(re.sub(r"[^\d.]", "", root.attrib.get("width", "420")) or 420)
        vb_h = float(re.sub(r"[^\d.]", "", root.attrib.get("height", "297")) or 297)

    vb_max_x = vb_min_x + vb_w
    vb_max_y = vb_min_y + vb_h

    min_x, min_y = float("inf"), float("inf")
    max_x, max_y = float("-inf"), float("-inf")
    oob_elements = 0
    total_primitives = 0
    texts: List[str] = []

    def walk(elem: ET.Element, dx: float, dy: float) -> None:
        nonlocal min_x, min_y, max_x, max_y, oob_elements, total_primitives
        tag = elem.tag.split("}")[-1]
        tx, ty = _parse_translate(elem.attrib.get("transform"))
        cdx, cdy = dx + tx, dy + ty

        # Ignore <defs>/<pattern> definitions
        if tag in ("defs", "pattern"):
            return

        elem_pts: List[Tuple[float, float]] = []
        if tag == "line":
            for kx, ky in (("x1", "y1"), ("x2", "y2")):
                if kx in elem.attrib and ky in elem.attrib:
                    elem_pts.append((float(elem.attrib[kx]) + cdx, float(elem.attrib[ky]) + cdy))
        elif tag == "rect":
            if all(k in elem.attrib for k in ("x", "y", "width", "height")):
                x = float(elem.attrib["x"]) + cdx
                y = float(elem.attrib["y"]) + cdy
                w = float(elem.attrib["width"])
                h = float(elem.attrib["height"])
                elem_pts.extend([(x, y), (x + w, y + h)])
        elif tag == "circle":
            if all(k in elem.attrib for k in ("cx", "cy", "r")):
                cx = float(elem.attrib["cx"]) + cdx
                cy = float(elem.attrib["cy"]) + cdy
                r = float(elem.attrib["r"])
                elem_pts.extend([(cx - r, cy - r), (cx + r, cy + r)])
        elif tag in ("polyline", "polygon"):
            nums = [float(v) for v in re.findall(r"[+-]?(?:\d+\.?\d*|\.\d+)", elem.attrib.get("points", ""))]
            for j in range(0, len(nums) - 1, 2):
                elem_pts.append((nums[j] + cdx, nums[j + 1] + cdy))
        elif tag == "path":
            elem_pts.extend(_extract_path_points(elem.attrib.get("d", ""), cdx, cdy))
        elif tag == "text":
            txt = "".join(elem.itertext()).strip()
            if txt:
                texts.append(txt)
            if "x" in elem.attrib and "y" in elem.attrib:
                elem_pts.append((float(elem.attrib["x"]) + cdx, float(elem.attrib["y"]) + cdy))

        if elem_pts:
            total_primitives += 1
            elem_oob = False
            for px, py in elem_pts:
                min_x = min(min_x, px)
                max_x = max(max_x, px)
                min_y = min(min_y, py)
                max_y = max(max_y, py)
                if px < vb_min_x - 0.1 or px > vb_max_x + 0.1 or py < vb_min_y - 0.1 or py > vb_max_y + 0.1:
                    elem_oob = True
            if elem_oob:
                oob_elements += 1

        for child in elem:
            walk(child, cdx, cdy)

    walk(root, 0.0, 0.0)

    is_section = (
        "剖面" in path.name
        or "截面" in path.name
        or "section" in path.name.lower()
    )
    has_dimension_text = False
    for t in texts:
        # Dimension text outside section header line
        if t.upper().startswith("SECTION "):
            continue
        if re.search(r"(\d+(?:\.\d+)?\s*(?:mm|±)|[±φΦØR]\s*\d)", t):
            has_dimension_text = True
            break

    section_header = next((t for t in texts if "SECTION" in t.upper()), "")
    horizontal_z_cut = bool(re.search(r"\bZ\s*=", section_header, flags=re.IGNORECASE))

    return {
        "file": path.name,
        "viewBox": [vb_min_x, vb_min_y, vb_w, vb_h],
        "expected_vb_mismatch": (
            expected_vb is not None and (abs(vb_w - expected_vb[0]) > 1.0 or abs(vb_h - expected_vb[1]) > 1.0)
            and not is_section
        ),
        "total_primitives": total_primitives,
        "oob_elements": oob_elements,
        "bbox": None if min_x == float("inf") else [round(min_x, 2), round(min_y, 2), round(max_x, 2), round(max_y, 2)],
        "is_section": is_section,
        "text_count": len(texts),
        "has_dimension_text": has_dimension_text,
        "horizontal_z_cut": horizontal_z_cut,
        "section_header": section_header,
    }


def run_audit(
    export_dir: Path,
    contract_path: Optional[Path],
    max_single_bytes: int,
    max_unified_bytes: int,
) -> Dict[str, Any]:
    findings: List[Finding] = []
    contract: Dict[str, Any] = {}
    if contract_path and contract_path.exists():
        contract = json.loads(contract_path.read_text(encoding="utf-8", errors="replace"))
        max_single_bytes = int(contract.get("max_single_step_bytes", max_single_bytes))
        max_unified_bytes = int(contract.get("max_unified_step_bytes", max_unified_bytes))

    forbid_patterns = contract.get("forbid_product_name_patterns", DEFAULT_FORBIDDEN_PRODUCT_PATTERNS)
    compiled_forbid = [re.compile(p) for p in forbid_patterns]
    exact_required_parts = set(contract.get("exact_brep_required_parts", []))
    required_subasms = contract.get("required_subassemblies", [])

    # 1. Discover & parse STEP files
    step_files = sorted(export_dir.glob("*.stp")) + sorted(export_dir.glob("*.step"))
    for sub in ("subassemblies", "parts"):
        subdir = export_dir / sub
        if subdir.is_dir():
            step_files.extend(sorted(subdir.glob("*.stp")))
            step_files.extend(sorted(subdir.glob("*.step")))

    if not step_files:
        add_finding(findings, "P0", "STEP_MISSING", str(export_dir), "No .stp/.step files found in export directory")

    step_reports: List[Dict[str, Any]] = []
    current_year = dt.datetime.now().year
    for sp in step_files:
        rel = str(sp.relative_to(export_dir)).replace("\\", "/")
        info = parse_step_file(sp)
        info["rel_path"] = rel
        step_reports.append(info)

        is_part = rel.startswith("parts/")
        is_unified = "/" not in rel

        # File size check
        if is_part and info["bytes"] > max_single_bytes:
            add_finding(
                findings,
                "P0",
                "STEP_SIZE_BUDGET",
                rel,
                f"Single part STEP is {info['bytes']:,} B (limit {max_single_bytes:,} B)",
            )
        if is_unified and info["bytes"] > max_unified_bytes:
            add_finding(
                findings,
                "P0",
                "UNIFIED_STEP_SIZE_BUDGET",
                rel,
                f"Unified STEP is {info['bytes']:,} B (limit {max_unified_bytes:,} B)",
            )

        # FACETED_BREP / DEGRADED check
        part_prefix = sp.stem.split("_")[0]
        if info["faceted_brep"] > 0 or info["degraded_markers"] > 0:
            is_fastener = part_prefix.startswith(("BAT-ROD", "BAT-NUT", "FAST-", "STD-"))
            if part_prefix in exact_required_parts or not is_fastener:
                sev = "P0" if part_prefix in exact_required_parts or "BOX-LID" in rel or "BOX-BOT" in rel or "BAT-EP" in rel else "P1"
            else:
                sev = "P1"
            add_finding(
                findings,
                sev,
                "FACETED_BREP_DEGRADATION",
                rel,
                f"Contains FACETED_BREP={info['faceted_brep']}, DEGRADED={info['degraded_markers']} (exact MANIFOLD_SOLID_BREP={info['manifold_solid_brep']})",
            )

        # PRODUCT name pattern check
        bad_products = [
            pname
            for pname in info["product_names"]
            if any(rx.search(pname) for rx in compiled_forbid)
        ]
        if bad_products:
            uniq_bad = sorted(set(bad_products))
            add_finding(
                findings,
                "P1",
                "BAD_PRODUCT_NAME",
                rel,
                f"{len(uniq_bad)} temporary/forbidden PRODUCT name(s): {', '.join(uniq_bad[:8])}"
                + (" ..." if len(uniq_bad) > 8 else ""),
            )

        # Timestamp check
        ts = info["timestamp"]
        if ts:
            m_year = re.match(r"^(\d{4})-", ts)
            if m_year:
                ts_year = int(m_year.group(1))
                mtime_year = dt.datetime.fromtimestamp(sp.stat().st_mtime).year
                # Flag clear stale/hardcoded date mismatch against filesystem mtime if > 7 days off
                try:
                    ts_date = dt.date.fromisoformat(ts[:10])
                    m_date = dt.date.fromtimestamp(sp.stat().st_mtime)
                    if abs((m_date - ts_date).days) > 3:
                        add_finding(
                            findings,
                            "P2",
                            "STALE_STEP_TIMESTAMP",
                            rel,
                            f"FILE_NAME timestamp '{ts}' differs from file mtime '{m_date.isoformat()}'",
                        )
                except ValueError:
                    if ts_year != mtime_year and ts_year != current_year:
                        add_finding(findings, "P2", "STEP_TIMESTAMP_INVALID", rel, f"Timestamp '{ts}'")

        # Unified assembly tree flatness check
        if is_unified and info["nauo_count"] > 10:
            parents = info["unique_nauo_parents"]
            if len(parents) <= 1:
                add_finding(
                    findings,
                    "P1",
                    "FLAT_ASSEMBLY_TREE",
                    rel,
                    f"All {info['nauo_count']} NAUO instances share only {len(parents)} parent ({parents[0] if parents else 'none'}); no L1 subassembly hierarchy",
                )
            for req_sub in required_subasms:
                if req_sub not in parents and req_sub not in info["product_names"]:
                    add_finding(
                        findings,
                        "P1",
                        "MISSING_SUBASSEMBLY_NODE",
                        rel,
                        f"Required subassembly '{req_sub}' missing from unified STEP PRODUCT/NAUO tree",
                    )

    # 2. Audit SVG drawings
    drawings_dir = export_dir / "drawings"
    svg_reports: List[Dict[str, Any]] = []
    expected_vb = tuple(contract["required_drawing_viewbox"]) if "required_drawing_viewbox" in contract else None
    if drawings_dir.is_dir():
        for svg in sorted(drawings_dir.glob("*.svg")):
            sinfo = audit_svg_file(svg, expected_vb)
            svg_reports.append(sinfo)
            if sinfo["oob_elements"] > 0:
                add_finding(
                    findings,
                    "P0" if sinfo["oob_elements"] >= 10 else "P1",
                    "SVG_OUT_OF_VIEWBOX",
                    f"drawings/{svg.name}",
                    f"{sinfo['oob_elements']}/{sinfo['total_primitives']} primitives outside viewBox {sinfo['viewBox']} (bbox={sinfo['bbox']})",
                )
            if sinfo["is_section"] and not sinfo["has_dimension_text"]:
                add_finding(
                    findings,
                    "P1",
                    "SECTION_MISSING_DIMENSIONS",
                    f"drawings/{svg.name}",
                    f"Section SVG has no dimension/tolerance annotations (texts={sinfo['text_count']}, header='{sinfo['section_header']}')",
                )
            if sinfo["is_section"] and sinfo["horizontal_z_cut"] and (
                "槽" in svg.name or "翅片" in svg.name or "耳" in svg.name
            ):
                add_finding(
                    findings,
                    "P1",
                    "SECTION_WRONG_CUT_AXIS",
                    f"drawings/{svg.name}",
                    f"Feature requires vertical/normal cut to show depth/profile, got horizontal '{sinfo['section_header']}'",
                )

    # 3. Audit manifest JSON (if present)
    manifest_files = sorted(export_dir.glob("*_manifest.json"))
    manifest_summary: Optional[Dict[str, Any]] = None
    if manifest_files:
        mpath = manifest_files[0]
        mdata = json.loads(mpath.read_text(encoding="utf-8", errors="replace"))
        spec = mdata.get("spec", {})
        env = mdata.get("box_envelope_mm")

        # Envelope vs contract
        if env and "nominal_envelope_mm" in contract:
            nom = contract["nominal_envelope_mm"]
            tol = float(contract.get("envelope_tolerance_mm", 0.5))
            deltas = [round(env[i] - nom[i], 3) for i in range(3)]
            if any(abs(d) > tol for d in deltas):
                add_finding(
                    findings,
                    "P0",
                    "ENVELOPE_DRIFT",
                    mpath.name,
                    f"box_envelope_mm={env} vs contract nominal={nom} (delta={deltas} mm, tol=±{tol})",
                )

        # Total mass check
        bom_mass = mdata.get("total_bom_mass_kg")
        geom_mass = mdata.get("total_geom_mass_kg")
        if bom_mass is not None and "mass_budget_kg" in contract:
            budget = contract["mass_budget_kg"]
            target = float(budget["target"])
            tol = float(budget.get("tolerance", 1.5))
            if abs(float(bom_mass) - target) > tol:
                add_finding(
                    findings,
                    "P1",
                    "MASS_BUDGET_MISMATCH",
                    mpath.name,
                    f"total_bom_mass_kg={bom_mass:.2f} vs contract target={target:.2f}±{tol:.2f} (geom={geom_mass:.2f} kg)",
                )

        # Active part checks: mass drift, LOD mix, faceted masters
        parts = mdata.get("parts", [])
        active_lods = set()
        mass_drift_parts: List[str] = []
        max_pct = float(contract.get("mass_budget_kg", {}).get("geom_vs_bom_max_pct", 5.0))
        for p in parts:
            pn = p.get("part_number", "?")
            qty = p.get("qty_in_pack", 0)
            if qty and qty > 0:
                if p.get("lod"):
                    active_lods.add(p["lod"])
                ug = float(p.get("unit_mass_geom_kg", 0.0))
                ub = float(p.get("unit_mass_bom_kg", 0.0))
                if ub > 1e-6:
                    pct = abs(ug - ub) / ub * 100.0
                    if pct > max_pct:
                        mass_drift_parts.append(f"{pn}(geom={ug:.3f} vs bom={ub:.3f}, {pct:.0f}%)")
                if not p.get("is_watertight", True):
                    add_finding(findings, "P0", "NON_WATERTIGHT_PART", pn, "Manifest reports is_watertight=false")

        if len(active_lods) > 1:
            add_finding(
                findings,
                "P1",
                "MIXED_ACTIVE_LOD",
                mpath.name,
                f"Active pack instances mix multiple LOD levels: {sorted(active_lods)}",
            )
        if mass_drift_parts:
            add_finding(
                findings,
                "P1",
                "PART_MASS_DRIFT",
                mpath.name,
                f"{len(mass_drift_parts)} active parts exceed {max_pct:.0f}% geom-vs-BOM mass diff: "
                + "; ".join(mass_drift_parts[:6])
                + (" ..." if len(mass_drift_parts) > 6 else ""),
            )

        # 5D verification coverage warning
        has_antifloat = "anti_float_report" in mdata
        has_circuit = "circuit_topology_report" in mdata
        if not has_antifloat or not has_circuit:
            missing = []
            if not has_antifloat:
                missing.append("anti_float_report")
            if not has_circuit:
                missing.append("circuit_topology_report")
            add_finding(
                findings,
                "INFO",
                "UNVERIFIED_5D_PHYSICS",
                mpath.name,
                f"Manifest checks clash only; missing quantitative physics proofs: {', '.join(missing)}",
            )

        manifest_summary = {
            "file": mpath.name,
            "pack_name": mdata.get("pack_name"),
            "box_envelope_mm": env,
            "total_pack_instances": mdata.get("total_pack_instances"),
            "exact_brep_masters": mdata.get("exact_brep_masters"),
            "faceted_brep_masters": mdata.get("faceted_brep_masters"),
            "total_bom_mass_kg": bom_mass,
            "total_geom_mass_kg": geom_mass,
            "fin_heat_exchange_area_m2": mdata.get("fin_heat_exchange_area_m2"),
        }

    counts = {
        "P0": sum(1 for f in findings if f.severity == "P0"),
        "P1": sum(1 for f in findings if f.severity == "P1"),
        "P2": sum(1 for f in findings if f.severity == "P2"),
        "INFO": sum(1 for f in findings if f.severity == "INFO"),
    }

    return {
        "export_dir": str(export_dir),
        "contract_file": str(contract_path) if contract_path else None,
        "summary": counts,
        "step_file_count": len(step_reports),
        "svg_file_count": len(svg_reports),
        "manifest": manifest_summary,
        "findings": [asdict(f) for f in findings],
        "svg_details": svg_reports,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="AETHER-CAD Spec-to-CAD Automated Audit Gate")
    parser.add_argument("--export-dir", required=True, help="Directory with exported STEP/SVG/manifest")
    parser.add_argument("--contract", help="Optional spec_contract.json path")
    parser.add_argument("--max-single-bytes", type=int, default=5 * 1024 * 1024)
    parser.add_argument("--max-unified-bytes", type=int, default=40 * 1024 * 1024)
    parser.add_argument("--json", action="store_true", help="Print JSON output")
    parser.add_argument("--output", help="Write JSON report to file")
    parser.add_argument("--strict", action="store_true", help="Exit 1 if any P0 findings exist")
    args = parser.parse_args()

    export_dir = Path(args.export_dir)
    if not export_dir.is_dir():
        print(f"ERROR: export-dir not found: {export_dir}", file=sys.stderr)
        return 2

    contract_path = Path(args.contract) if args.contract else None
    report = run_audit(export_dir, contract_path, args.max_single_bytes, args.max_unified_bytes)

    if args.output:
        out_p = Path(args.output)
        out_p.parent.mkdir(parents=True, exist_ok=True)
        out_p.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")

    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        s = report["summary"]
        print(f"=== AETHER-CAD Spec Audit: {export_dir} ===")
        print(
            f"Scanned STEP={report['step_file_count']}, SVG={report['svg_file_count']} | "
            f"P0={s['P0']}  P1={s['P1']}  P2={s['P2']}  INFO={s['INFO']}"
        )
        for f in report["findings"]:
            print(f"[{f['severity']}][{f['category']}] {f['target']}: {f['message']}")

    if args.strict and report["summary"]["P0"] > 0:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
