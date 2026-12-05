#!/usr/bin/env python
"""Feature-isolation models for the fixture plate (explicit, no helper tricks)."""
import os
OUT = "G:/newcad/target/deep-c/models"

def w(name, text):
    open(os.path.join(OUT, name), "w", encoding="utf-8").write(text)
    print("wrote", name)

HEAD = "let plate = box(dx = 200.0mm, dy = 150.0mm, dz = 25.0mm);\n"

w("iso_b0_box.aether", HEAD + "let r = box(dx = 200.0mm, dy = 150.0mm, dz = 25.0mm);\n")

w("iso_b1_step.aether", HEAD + """
let step = extrude(width = 80.0mm, depth = 150.0mm, distance = 10.0mm,
                   origin = [120mm, 0mm, 15mm], normal = [0mm, 0mm, 1mm]);
let r = boolean_subtract(base = plate, tool = step);
""")

w("iso_b7_pocket_only.aether", HEAD + """
let pocket = extrude(width = 60.0mm, depth = 40.0mm, distance = 11.0mm,
                     origin = [20mm, 55mm, 15mm], normal = [0mm, 0mm, 1mm]);
let r = boolean_subtract(base = plate, tool = pocket);
""")

w("iso_b9_lh_only.aether", HEAD + """
let lh1 = cylinder(radius = 18.0mm, height = 27.0mm, center = [55mm, 25mm, -1mm], axis = [0mm, 0mm, 1mm]);
let lh2 = cylinder(radius = 18.0mm, height = 27.0mm, center = [55mm, 125mm, -1mm], axis = [0mm, 0mm, 1mm]);
let r = boolean_subtract(base = plate, tool = lh1)
    |> boolean_subtract(tool = lh2);
""")

w("iso_b2_pocket_step.aether", HEAD + """
let step = extrude(width = 80.0mm, depth = 150.0mm, distance = 10.0mm,
                   origin = [120mm, 0mm, 15mm], normal = [0mm, 0mm, 1mm]);
let pocket = extrude(width = 60.0mm, depth = 40.0mm, distance = 11.0mm,
                     origin = [20mm, 55mm, 15mm], normal = [0mm, 0mm, 1mm]);
let r = boolean_subtract(base = plate, tool = step)
    |> boolean_subtract(tool = pocket);
""")

w("iso_b4_dowel.aether", HEAD + """
let d1 = cylinder(radius = 5.0mm, height = 27.0mm, center = [150mm, 30mm, -1mm], axis = [0mm, 0mm, 1mm]);
let d2 = cylinder(radius = 5.0mm, height = 27.0mm, center = [150mm, 120mm, -1mm], axis = [0mm, 0mm, 1mm]);
let r = boolean_subtract(base = plate, tool = d1)
    |> boolean_subtract(tool = d2);
""")

w("iso_b6_drill.aether", HEAD + """
let r = box(dx = 200.0mm, dy = 150.0mm, dz = 25.0mm)
    |> drill_hole(center = [10mm, 10mm, -1mm], diameter = 11.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [190mm, 10mm, -1mm], diameter = 11.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [10mm, 140mm, -1mm], diameter = 11.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [190mm, 140mm, -1mm], diameter = 11.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm]);
""")

w("iso_b2b_full_no_chamfer.aether", HEAD + """
let step = extrude(width = 80.0mm, depth = 150.0mm, distance = 10.0mm,
                   origin = [120mm, 0mm, 15mm], normal = [0mm, 0mm, 1mm]);
let pocket = extrude(width = 60.0mm, depth = 40.0mm, distance = 11.0mm,
                     origin = [20mm, 55mm, 15mm], normal = [0mm, 0mm, 1mm]);
let lh1 = cylinder(radius = 18.0mm, height = 27.0mm, center = [55mm, 25mm, -1mm], axis = [0mm, 0mm, 1mm]);
let lh2 = cylinder(radius = 18.0mm, height = 27.0mm, center = [55mm, 125mm, -1mm], axis = [0mm, 0mm, 1mm]);
let r = boolean_subtract(base = plate, tool = step)
    |> boolean_subtract(tool = pocket)
    |> boolean_subtract(tool = lh1)
    |> boolean_subtract(tool = lh2)
    |> drill_hole(center = [150mm, 30mm, -1mm], diameter = 10.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [150mm, 120mm, -1mm], diameter = 10.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [10mm, 10mm, -1mm], diameter = 11.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [190mm, 10mm, -1mm], diameter = 11.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [10mm, 140mm, -1mm], diameter = 11.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [190mm, 140mm, -1mm], diameter = 11.0mm, depth = 27mm, axis = [0mm, 0mm, 1mm]);
""")

# cross drill block: three perpendicular D20 bores (exact Steinmetz reference)
w("iso_cross3.aether", """
let bx = cylinder(radius = 10.0mm, height = 124.0mm, center = [-2mm, 30mm, 40mm], axis = [1mm, 0mm, 0mm]);
let by = cylinder(radius = 10.0mm, height = 104.0mm, center = [70mm, -2mm, 40mm], axis = [0mm, 1mm, 0mm]);
let bz = cylinder(radius = 10.0mm, height = 45.0mm, center = [70mm, 30mm, 36mm], axis = [0mm, 0mm, 1mm]);
let r = box(dx = 120.0mm, dy = 100.0mm, dz = 80.0mm)
    |> boolean_subtract(tool = bx)
    |> boolean_subtract(tool = by)
    |> boolean_subtract(tool = bz);
""")
print("done")
