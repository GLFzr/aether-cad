#!/usr/bin/env python
"""Independent Part-21 / AP242 census of an exported STEP file.

Counts the entity keywords that decide whether a STEP file is a usable analytic
B-Rep for a supplier, without using the CAD kernel:

  * schema (AP203/AP214/AP242) from the FILE_SCHEMA header
  * MANIFOLD_SOLID_BREP vs FACETED_BREP
  * ADVANCED_FACE / FACE_SURFACE / PLANE / CYLINDRICAL_SURFACE / PCURVE / SEAM_CURVE
  * dimensional/geometric-tolerance entities (do tolerances travel?)
  * product/file names (does the part name survive?)
  * unit declaration (SI_UNIT / CONVERSION_BASED_UNIT / MILLI)

  python step_census.py part.stp [--json out.json]
"""
import json
import re
import sys
from collections import Counter


ENTITIES = [
    "MANIFOLD_SOLID_BREP",
    "FACETED_BREP",
    "BREP_WITH_VOIDS",
    "ADVANCED_FACE",
    "FACE_SURFACE",
    "PLANE",
    "CYLINDRICAL_SURFACE",
    "CONICAL_SURFACE",
    "TOROIDAL_SURFACE",
    "B_SPLINE_SURFACE_WITH_KNOTS",
    "PCURVE",
    "SEAM_CURVE",
    "EDGE_CURVE",
    "VERTEX_POINT",
    "POLY_LOOP",
    "FACE_OUTER_BOUND",
    "CLOSED_SHELL",
    "OPEN_SHELL",
    "DIMENSIONAL_SIZE",
    "DIMENSIONAL_LOCATION",
    "GEOMETRIC_TOLERANCE",
    "POSITION_TOLERANCE",
    "FLATNESS_TOLERANCE",
    "CYLINDRICITY_TOLERANCE",
    "PLUS_MINUS_TOLERANCE",
    "TOLERANCE_ITEM",
    "SHAPE_DIMENSION_REPRESENTATION",
    "PRODUCT",
    "PRODUCT_DEFINITION",
    "NEXT_ASSEMBLY_USAGE_OCCURRENCE",
    "SHAPE_REPRESENTATION",
    "ADVANCED_BREP_SHAPE_REPRESENTATION",
    "MANIFOLD_SURFACE_SHAPE_REPRESENTATION",
    "SI_UNIT",
    "CONVERSION_BASED_UNIT",
    "UNCERTAINTY_MEASURE_WITH_UNIT",
    "COLOUR_RGB",
    "DRAUGHTING_MODEL",
    "PRESENTATION_STYLE_ASSIGNMENT",
]


def census(path):
    text = open(path, "r", encoding="utf-8", errors="replace").read()
    counts = {}
    # Entity instances appear as `#123=KEYWORD(` (possibly with whitespace).
    for ent in ENTITIES:
        counts[ent] = len(re.findall(r"=\s*" + ent + r"\s*\(", text))
    schema = re.findall(r"FILE_SCHEMA\s*\(\s*\(\s*'([^']+)'", text)
    name = re.findall(r"FILE_NAME\s*\(\s*'([^']*)'", text)
    products = re.findall(r"PRODUCT\s*\(\s*'([^']*)'", text)
    # any diameter/radius dimension-ish entities in the file at all
    all_keywords = Counter(re.findall(r"=\s*([A-Z][A-Z0-9_]*)\s*\(", text))
    return {
        "file": path,
        "bytes": len(text),
        "schema": schema,
        "file_name": name,
        "products": products,
        "counts": counts,
        "top_keywords": all_keywords.most_common(25),
        "header_ap242": ("AP242" in text[:8000]),
        "total_entities": len(re.findall(r"#\d+\s*=", text)),
        "has_step_start": text.lstrip().startswith("ISO-10303-21;"),
    }


def main():
    path = sys.argv[1]
    out = None
    if "--json" in sys.argv:
        out = sys.argv[sys.argv.index("--json") + 1]
    rep = census(path)
    print(json.dumps(rep, indent=1))
    if out:
        json.dump(rep, open(out, "w"), indent=1)


if __name__ == "__main__":
    main()
