"""Independent re-measurement of the WP-21.2 exported documents.

Shares no code with the Rust writer: it re-parses the DXF group codes and the SVG elements and prints
the quantities the report quotes, so a reader can check the numbers without trusting either the
writer or the test.
"""

import json
import math
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

RAW = Path(__file__).resolve().parent


def read_entities(path):
    """(entity type, code -> [values]) for the ENTITIES and BLOCKS sections."""
    lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    out = []
    in_section = False
    i = 0
    while i + 1 < len(lines):
        code = lines[i].strip()
        value = lines[i + 1]
        if code == "0" and value == "SECTION":
            i += 2
            if i + 1 < len(lines) and lines[i].strip() == "2":
                in_section = lines[i + 1] in ("ENTITIES", "BLOCKS")
            i += 2
            continue
        if code == "0" and value == "ENDSEC":
            in_section = False
            i += 2
            continue
        if in_section and code == "0":
            out.append((value, defaultdict(list)))
            i += 2
            continue
        if in_section and out:
            try:
                code_num = int(code)
            except ValueError:
                i += 2
                continue
            out[-1][1][code_num].append(value)
        i += 2
    return out


def num(groups, code, index=0):
    try:
        return float(groups[code][index])
    except (KeyError, IndexError, ValueError):
        return None


def layer(groups):
    return (groups.get(8) or [""])[0]


def glyphs(text):
    return len(re.sub(r"%%[cpd]", "x", text))


def text_box(anchor, text, height, rotation):
    advance = glyphs(text) * height * 0.75
    x, y = anchor
    if abs(math.cos(math.radians(rotation))) >= 0.5:
        return (x, y, x + advance, y + height)
    if math.sin(math.radians(rotation)) > 0:
        return (x - height, y, x, y + advance)
    return (x, y - advance, x + height, y)


def overlap(a, b):
    return a[0] < b[2] - 1e-9 and b[0] < a[2] - 1e-9 and a[1] < b[3] - 1e-9 and b[1] < a[3] - 1e-9


def main():
    dxf = RAW / "wp_21_2_annotation.dxf"
    svg = RAW / "wp_21_2_annotation.svg"
    entities = read_entities(dxf)
    census = Counter(kind for kind, _ in entities)
    per_layer = Counter(layer(groups) for kind, groups in entities if kind in ("LINE", "TEXT", "ARC"))
    print("== DXF census ==")
    print("bytes:", dxf.stat().st_size)
    for kind in sorted(census):
        print(f"  {kind:10s} {census[kind]}")
    print("  layer census:", dict(sorted(per_layer.items())))

    # --- frame -------------------------------------------------------------------------------
    frame_lines = [g for k, g in entities if k == "LINE" and layer(g) == "FRAME"]
    xs = [v for g in frame_lines for v in (num(g, 10), num(g, 11))]
    ys = [v for g in frame_lines for v in (num(g, 20), num(g, 21))]
    print("== frame ==")
    print(f"  {len(frame_lines)} LINE on FRAME, bbox=({min(xs):.3f},{min(ys):.3f})..({max(xs):.3f},{max(ys):.3f})")

    # --- title block -------------------------------------------------------------------------
    title = [(g[1][0], num(g, 10), num(g, 20), num(g, 40)) for k, g in entities if k == "TEXT" and layer(g) == "TITLE_BLOCK"]
    print("== title block ==")
    for text, x, y, h in title:
        print(f"  ({x:8.3f},{y:7.3f}) h={h:.2f} {text}")

    # --- BOM ---------------------------------------------------------------------------------
    bom_lines = [g for k, g in entities if k == "LINE" and layer(g) == "BOM"]
    bom_text = [(g[1][0], num(g, 10), num(g, 20)) for k, g in entities if k == "TEXT" and layer(g) == "BOM"]
    bx = [v for g in bom_lines for v in (num(g, 10), num(g, 11))]
    by = [v for g in bom_lines for v in (num(g, 20), num(g, 21))]
    print("== BOM ==")
    print(f"  {len(bom_lines)} LINE, bbox=({min(bx):.3f},{min(by):.3f})..({max(bx):.3f},{max(by):.3f}) height={max(by)-min(by):.3f}")
    print("  texts:", [(t, round(x, 2), round(y, 2)) for t, x, y in bom_text])

    # --- GD&T frame --------------------------------------------------------------------------
    gdt_lines = [g for k, g in entities if k == "LINE" and layer(g) == "GD_T"]
    gdt_text = [(g[1][0], num(g, 10), num(g, 20)) for k, g in entities if k == "TEXT" and layer(g) == "GD_T"]
    gx = [v for g in gdt_lines for v in (num(g, 10), num(g, 11))]
    gy = [v for g in gdt_lines for v in (num(g, 20), num(g, 21))]
    print("== GD&T ==")
    print(f"  {len(gdt_lines)} LINE, bbox=({min(gx):.3f},{min(gy):.3f})..({max(gx):.3f},{max(gy):.3f}) height={max(gy)-min(gy):.3f}")
    print("  cells:", [t for t, _, _ in gdt_text])

    # --- surface texture ---------------------------------------------------------------------
    sf = [g for k, g in entities if k == "LINE" and layer(g) == "SURFACE_FINISH"]
    sf_text = [(g[1][0], num(g, 10), num(g, 20)) for k, g in entities if k == "TEXT" and layer(g) == "SURFACE_FINISH"]
    print("== surface texture ==")
    print("  texts:", [t for t, _, _ in sf_text])
    # The two strokes that meet at the symbol vertex (the anchor the caller asked for, y = 100).
    ends = [((num(g, 10), num(g, 20)), (num(g, 11), num(g, 21))) for g in sf]
    counts = Counter(p for seg in ends for p in seg)
    # the symbol vertex is the lowest point shared by two strokes
    vertex = min((p for p, c in counts.items() if c == 2), key=lambda p: (p[1], p[0]))
    legs = []
    for a, b in ends:
        if a == vertex or b == vertex:
            other = b if a == vertex else a
            legs.append((other[0] - vertex[0], other[1] - vertex[1]))
    u, v = legs[0], legs[1]
    dot = u[0] * v[0] + u[1] * v[1]
    angle = math.degrees(math.acos(max(-1.0, min(1.0, dot / (math.hypot(*u) * math.hypot(*v))))))
    ratio = max(math.hypot(*u), math.hypot(*v)) / min(math.hypot(*u), math.hypot(*v))
    print(f"  vertex=({vertex[0]:.3f},{vertex[1]:.3f}) strokes {math.hypot(*u):.6f}/{math.hypot(*v):.6f} mm")
    print(f"  included angle {angle:.6f} deg, long/short ratio {ratio:.6f}")
    print(f"  segments on SURFACE_FINISH: {len(sf)} (3 = material removal closes the strokes)")

    # --- annotations -------------------------------------------------------------------------
    ann = [(g[1][0], num(g, 10), num(g, 20)) for k, g in entities if k == "TEXT" and layer(g) == "ANNOTATIONS"]
    print("== annotations ==")
    print("  texts:", [t for t, _, _ in ann])

    # --- dimension texts ---------------------------------------------------------------------
    dims = [(g[1][0], num(g, 10), num(g, 20), num(g, 40) or 3.0, num(g, 50) or 0.0) for k, g in entities if k == "TEXT" and layer(g) == "DIMENSIONS"]
    boxes = [(text, text_box((x, y), text, h, r)) for text, x, y, h, r in dims]
    pairs = 0
    for i in range(len(boxes)):
        for j in range(i + 1, len(boxes)):
            if overlap(boxes[i][1], boxes[j][1]):
                pairs += 1
    print("== dimension texts ==")
    for text, box in boxes:
        print(f"  {text!r:24s} box=({box[0]:.3f},{box[1]:.3f})..({box[2]:.3f},{box[3]:.3f})")
    print(f"  overlapping pairs: {pairs}")
    dim_entities = [g for k, g in entities if k == "DIMENSION"]
    print(f"  DIMENSION entities: {len(dim_entities)}; measurements(42) = {[num(g, 42) for g in dim_entities]}")

    # --- SVG ---------------------------------------------------------------------------------
    svg_text = svg.read_text(encoding="utf-8")
    texts = re.findall(r"<text[^>]*>([^<]*)</text>", svg_text)
    print("== SVG ==")
    print("  bytes:", len(svg_text))
    print("  viewBox:", re.search(r'viewBox="([^"]*)"', svg_text).group(1))
    for want in ["ASME Y14.1 A2", "Ra 1.6", "24 H7 (+0.021/0)", "HOUSING", "FLT", "\u23e5"]:
        print(f"  contains {want!r}: {want in svg_text}")
    print("  text elements:", len(texts))
    print("  saw flatness glyph:", "\u23e5" in svg_text)


if __name__ == "__main__":
    sys.exit(main())
