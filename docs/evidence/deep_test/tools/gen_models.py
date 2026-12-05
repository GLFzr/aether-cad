#!/usr/bin/env python
"""Generate the deep-test scenario models (polygon-heavy ones need computed coords).

Writes .aether files to G:/newcad/target/deep-c/models and copies are made into
docs/evidence/deep_test/models by the report step.
"""
import math
import os

OUT = "G:/newcad/target/deep-c/models"
os.makedirs(OUT, exist_ok=True)

def w(name, text):
    with open(os.path.join(OUT, name), "w", encoding="utf-8") as fh:
        fh.write(text)
    print("wrote", name, len(text), "B")

def poly_sketch(name, pts, close=True):
    """Emit a sketch declaration from a list of (x,y) points forming one closed loop."""
    lines = ["sketch %s {" % name]
    for i, (x, y) in enumerate(pts):
        lines.append("    point p%d = [%.6f, %.6f];" % (i, x, y))
    n = len(pts)
    for i in range(n if close else n - 1):
        lines.append("    line e%d(p%d, p%d);" % (i, i, (i + 1) % n))
    lines.append("}")
    return "\n".join(lines)

# ===========================================================================
# S1  machined turned part : stepped shaft (primary, stacked cylinders)
# ===========================================================================
shaft = """// S1  machined turned part : stepped shaft D25/D30/D35/D28, 200 long.
// Journal 1 (D25 x 30), collar (D30 x 15), journal 2 (D25 x 65),
// gear seat (D35 x 35), bearing journal (D28 x 55).
// Features: keyway 8x4x40, relief groove (D26 / width 2 at Z108),
// centre holes both ends, M8 tap-drill hole front face, end chamfers.
@param(group = "Shaft", min = 10mm, max = 20mm) param r1 = 12.5mm;
@param(group = "Shaft", min = 10mm, max = 20mm) param r2 = 15.0mm;
@param(group = "Shaft", min = 10mm, max = 20mm) param r3 = 17.5mm;
@param(group = "Shaft", min = 10mm, max = 20mm) param r4 = 14.0mm;

let c1 = cylinder(radius = r1, height = 30.0mm,  center = [0mm, 0mm, 0mm],   axis = [0mm, 0mm, 1mm]);
let c2 = cylinder(radius = r2, height = 15.0mm,  center = [0mm, 0mm, 30mm],  axis = [0mm, 0mm, 1mm]);
let c3 = cylinder(radius = r1, height = 65.0mm,  center = [0mm, 0mm, 45mm],  axis = [0mm, 0mm, 1mm]);
let c4 = cylinder(radius = r3, height = 35.0mm,  center = [0mm, 0mm, 110mm], axis = [0mm, 0mm, 1mm]);
let c5 = cylinder(radius = r4, height = 55.0mm,  center = [0mm, 0mm, 145mm], axis = [0mm, 0mm, 1mm]);

// keyway 8 wide x 4 deep x 40 long on the D25 journal (flat at y = 8.5)
let kw = extrude(width = 8.0mm, depth = 20.0mm, distance = 40.0mm,
                 origin = [-4mm, 8.5mm, 55mm], normal = [0mm, 0mm, 1mm]);

// relief groove: ring D26 outer / D22 inner, 2 wide at z = 108
let g_out = cylinder(radius = 13.0mm, height = 2.0mm, center = [0mm, 0mm, 108mm], axis = [0mm, 0mm, 1mm]);
let g_in  = cylinder(radius = 11.0mm, height = 4.0mm, center = [0mm, 0mm, 107mm], axis = [0mm, 0mm, 1mm]);
let groove = boolean_subtract(base = g_out, tool = g_in);

let shaft = boolean_union(base = c1, tool = c2)
    |> boolean_union(tool = c3)
    |> boolean_union(tool = c4)
    |> boolean_union(tool = c5)
    |> boolean_subtract(tool = kw)
    |> boolean_subtract(tool = groove)
    |> drill_hole(center = [0mm, 0mm, -1mm], diameter = 5.0mm, depth = 8mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [0mm, 0mm, 201mm], diameter = 5.0mm, depth = 8mm, axis = [0mm, 0mm, -1mm])
    |> drill_hole(center = [0mm, 0mm, -1mm], diameter = 6.8mm, depth = 14mm, axis = [0mm, 0mm, 1mm]);
"""
w("s01_shaft.aether", shaft)

# same without the taps/groove: exact-volume reference geometry
shaft_ref = """// S1b reference shaft: cylinders + keyway + relief groove only (exact volume).
let c1 = cylinder(radius = 12.5mm, height = 30.0mm,  center = [0mm, 0mm, 0mm],   axis = [0mm, 0mm, 1mm]);
let c2 = cylinder(radius = 15.0mm, height = 15.0mm,  center = [0mm, 0mm, 30mm],  axis = [0mm, 0mm, 1mm]);
let c3 = cylinder(radius = 12.5mm, height = 65.0mm,  center = [0mm, 0mm, 45mm],  axis = [0mm, 0mm, 1mm]);
let c4 = cylinder(radius = 17.5mm, height = 35.0mm,  center = [0mm, 0mm, 110mm], axis = [0mm, 0mm, 1mm]);
let c5 = cylinder(radius = 14.0mm, height = 55.0mm,  center = [0mm, 0mm, 145mm], axis = [0mm, 0mm, 1mm]);
let kw = extrude(width = 8.0mm, depth = 20.0mm, distance = 40.0mm,
                 origin = [-4mm, 8.5mm, 55mm], normal = [0mm, 0mm, 1mm]);
let g_out = cylinder(radius = 13.0mm, height = 2.0mm, center = [0mm, 0mm, 108mm], axis = [0mm, 0mm, 1mm]);
let g_in  = cylinder(radius = 11.0mm, height = 4.0mm, center = [0mm, 0mm, 107mm], axis = [0mm, 0mm, 1mm]);
let groove = boolean_subtract(base = g_out, tool = g_in);
let shaft = boolean_union(base = c1, tool = c2)
    |> boolean_union(tool = c3)
    |> boolean_union(tool = c4)
    |> boolean_union(tool = c5)
    |> boolean_subtract(tool = kw)
    |> boolean_subtract(tool = groove);
"""
w("s01b_shaft_ref.aether", shaft_ref)

# single-revolve stepped shaft (tests the revolve->STEP boundary)
prof = [(0, 0), (7, 0), (8, 1), (8, 20), (10, 20), (10, 80), (12, 80), (12, 140), (9, 140), (9, 200), (0, 200)]
w("s01c_shaft_revolve.aether",
  "// S1c stepped shaft as ONE revolved profile (the natural turned-part repr).\n"
  + poly_sketch("shaft_prof", prof) +
  "\nlet shaft = revolve(sketch = shaft_prof, angle = 360.0, axis_origin = [0mm, 0mm, 0mm], axis = [0mm, 0mm, 1mm]);\n")

# ===========================================================================
# S2  machined prismatic part : fixture plate
# ===========================================================================
bracket = """// S2 machined prismatic part : fixture plate 200 x 150 x 25 (A3 steel).
// Features: step face, closed pocket, 2 x D10 H7 dowel holes, 4 x D11 bolt
// clearance, 2 x D40 lightening holes, sharp internal pocket corners,
// 2 mm chamfer on every vertical convex edge.
@param(group = "Plate", min = 150mm, max = 250mm) param L = 200.0mm;
@param(group = "Plate", min = 100mm, max = 200mm) param W = 150.0mm;
@param(group = "Plate", min = 15mm, max = 40mm) param T = 25.0mm;
@param(group = "Pocket", min = 20mm, max = 80mm) param pk_w = 60.0mm;
@param(group = "Pocket", min = 15mm, max = 60mm) param pk_d = 40.0mm;
@param(group = "Pocket", min = 4mm, max = 20mm) param pk_t = 10.0mm;

// step: remove the top 10 mm over x > 120
let step = extrude(width = L - 120mm, depth = W, distance = 10.0mm,
                   origin = [120mm, 0mm, T - 10mm], normal = [0mm, 0mm, 1mm]);
// closed pocket
let pocket = extrude(width = pk_w, depth = pk_d, distance = pk_t + 1mm,
                     origin = [20mm, 55mm, T - pk_t], normal = [0mm, 0mm, 1mm]);
// lightening holes D40
let lh1 = cylinder(radius = 18.0mm, height = T + 2mm, center = [55mm, 25mm, -1mm], axis = [0mm, 0mm, 1mm]);
let lh2 = cylinder(radius = 18.0mm, height = T + 2mm, center = [55mm, 125mm, -1mm], axis = [0mm, 0mm, 1mm]);

let plate = box(dx = L, dy = W, dz = T)
    |> boolean_subtract(tool = step)
    |> boolean_subtract(tool = pocket)
    |> boolean_subtract(tool = lh1)
    |> boolean_subtract(tool = lh2)
    |> drill_hole(center = [150mm, 30mm, -1mm], diameter = 10.0mm, depth = T + 2mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [150mm, 120mm, -1mm], diameter = 10.0mm, depth = T + 2mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [10mm, 10mm, -1mm], diameter = 11.0mm, depth = T + 2mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [190mm, 10mm, -1mm], diameter = 11.0mm, depth = T + 2mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [10mm, 140mm, -1mm], diameter = 11.0mm, depth = T + 2mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [190mm, 140mm, -1mm], diameter = 11.0mm, depth = T + 2mm, axis = [0mm, 0mm, 1mm])
    |> chamfer(target = edges(convex && parallel(+Z)), distance = 2.0mm);
"""
w("s02_bracket.aether", bracket)

# S2b: no-chamfer exact reference
bracket_ref = bracket.replace(
    "    |> drill_hole(center = [190mm, 140mm, -1mm], diameter = 11.0mm, depth = T + 2mm, axis = [0mm, 0mm, 1mm])\n"
    "    |> chamfer(target = edges(convex && parallel(+Z)), distance = 2.0mm);",
    "    |> drill_hole(center = [190mm, 140mm, -1mm], diameter = 11.0mm, depth = T + 2mm, axis = [0mm, 0mm, 1mm]);")
w("s02b_bracket_nochamfer.aether", bracket_ref)

# ===========================================================================
# S3  casting : drafted pump housing with big radii, core, machining allowance
# ===========================================================================
cast = """// S3 sand casting : pump housing blank 200 x 150, 80 tall, 2 deg draft.
// Big R12 outer vertical radii (cast), 3 mm machining allowance on the joint
// face, cored internal cavity (sand core), machined D60 H7 bore, 4 x D13
// bolt holes through the flange, 2 x D8 dowels.
@param(group = "Casting", min = 150mm, max = 260mm) param L = 200.0mm;
@param(group = "Casting", min = 120mm, max = 200mm) param W = 150.0mm;
@param(group = "Casting", min = 50mm, max = 120mm) param H = 80.0mm;
@param(group = "Casting", min = 0.5, max = 4.0) param draft_deg = 2.0;
@param(group = "Machining", min = 2mm, max = 8mm) param allow = 3.0mm;

// rough casting: drafted prism, 3 mm extra stock on top face
let blank = extrude(width = L, depth = W, distance = H + allow, draft = draft_deg,
                    origin = [0mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm])
    |> fillet(target = edges(convex && parallel(+Z)), radius = 12.0mm);
// machining stock removed from the joint face
let stock = extrude(width = L + 20mm, depth = W + 20mm, distance = allow,
                    origin = [-10mm, -10mm, H], normal = [0mm, 0mm, 1mm]);
// sand core (internal cavity open to the bottom)
let core = extrude(width = 120.0mm, depth = 80.0mm, distance = 50.0mm,
                   origin = [40mm, 35mm, -1mm], normal = [0mm, 0mm, 1mm]);
// machined main bore D60 and bolt holes
let bore = cylinder(radius = 30.0mm, height = 90.0mm, center = [100mm, 75mm, -5mm], axis = [0mm, 0mm, 1mm]);

let housing = boolean_subtract(base = blank, tool = stock)
    |> boolean_subtract(tool = core)
    |> boolean_subtract(tool = bore)
    |> drill_hole(center = [30mm, 30mm, -1mm], diameter = 13.0mm, depth = H + 4mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [170mm, 30mm, -1mm], diameter = 13.0mm, depth = H + 4mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [30mm, 120mm, -1mm], diameter = 13.0mm, depth = H + 4mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [170mm, 120mm, -1mm], diameter = 13.0mm, depth = H + 4mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [100mm, 20mm, -1mm], diameter = 8.0mm, depth = H + 4mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [100mm, 130mm, -1mm], diameter = 8.0mm, depth = H + 4mm, axis = [0mm, 0mm, 1mm]);
"""
w("s03_cast.aether", cast)

# casting without the R12 fillet: closed-form volume reference
cast_ref = cast.replace("""let blank = extrude(width = L, depth = W, distance = H + allow, draft = draft_deg,
                    origin = [0mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm])
    |> fillet(target = edges(convex && parallel(+Z)), radius = 12.0mm);""",
"""let blank = extrude(width = L, depth = W, distance = H + allow, draft = draft_deg,
                    origin = [0mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);""")
w("s03b_cast_nofillet.aether", cast_ref)

# ===========================================================================
# S4  injection moulded part : harder than the HTC-180 reference
# ===========================================================================
inj = """// S4 injection moulded enclosure 120 x 90 x 26, PC/ABS, pull +Z.
// 1.6 mm walls, 1.5 mm floor, 1.5 deg draft both sides, 4 drafted screw
// bosses, 4 x 0.8 ribs, 2 side windows (slider shut-offs), 1 snap hook
// (undercut, needs a lifter), 4 x M3 pilot holes.
@param(group = "Envelope", min = 80mm, max = 180mm) param L = 120.0mm;
@param(group = "Envelope", min = 60mm,  max = 140mm) param W = 90.0mm;
@param(group = "Envelope", min = 15mm,  max = 45mm)  param H = 26.0mm;
@param(group = "Wall", min = 1.2mm, max = 3.0mm) param wall = 1.6mm;
@param(group = "Wall", min = 1.0mm, max = 3.0mm) param floor_t = 1.5mm;
@param(group = "Mould", min = 0.0, max = 3.0) param draft_deg = 1.5;
@param(group = "Rib", min = 0.6mm, max = 1.5mm) param rib_t = 0.8mm;
@param(group = "Rib", min = 2.0mm, max = 8.0mm) param rib_h = 4.0mm;

// drafted outer + drafted cavity (constant nominal wall)
let outer = extrude(width = L, depth = W, distance = H, draft = draft_deg,
                    origin = [0mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
let cav = extrude(width = L - 2mm * wall, depth = W - 2mm * wall,
                  distance = H - floor_t + 2mm, draft = draft_deg,
                  origin = [wall, wall, floor_t], normal = [0mm, 0mm, 1mm]);
// 4 ribs on the floor, 4.0 high, 0.8 thick, along Y
let rib1 = extrude(width = W - 8mm, depth = rib_h + 0.5mm, distance = rib_t,
                   origin = [30mm, 4mm, floor_t - 0.5mm], normal = [1mm, 0mm, 0mm]);
let rib2 = extrude(width = W - 8mm, depth = rib_h + 0.5mm, distance = rib_t,
                   origin = [45mm, 4mm, floor_t - 0.5mm], normal = [1mm, 0mm, 0mm]);
let rib3 = extrude(width = W - 8mm, depth = rib_h + 0.5mm, distance = rib_t,
                   origin = [75mm, 4mm, floor_t - 0.5mm], normal = [1mm, 0mm, 0mm]);
let rib4 = extrude(width = W - 8mm, depth = rib_h + 0.5mm, distance = rib_t,
                   origin = [90mm, 4mm, floor_t - 0.5mm], normal = [1mm, 0mm, 0mm]);
// 4 screw bosses (D6 outer frustum, D2.9 pilot) 6 high, 0.5 into the floor
let boss1 = cylinder(radius = 3.0mm, height = 6.5mm, center = [12mm, 12mm, floor_t - 0.5mm], axis = [0mm, 0mm, 1mm]);
let boss2 = cylinder(radius = 3.0mm, height = 6.5mm, center = [L - 12mm, 12mm, floor_t - 0.5mm], axis = [0mm, 0mm, 1mm]);
let boss3 = cylinder(radius = 3.0mm, height = 6.5mm, center = [12mm, W - 12mm, floor_t - 0.5mm], axis = [0mm, 0mm, 1mm]);
let boss4 = cylinder(radius = 3.0mm, height = 6.5mm, center = [L - 12mm, W - 12mm, floor_t - 0.5mm], axis = [0mm, 0mm, 1mm]);
// 2 side windows (slider shut-offs) through the long walls
let win1 = extrude(width = 30.0mm, depth = 10.0mm, distance = 10.0mm,
                   origin = [30mm, -1mm, 14mm], normal = [0mm, 1mm, 0mm]);
let win2 = extrude(width = 30.0mm, depth = 10.0mm, distance = 10.0mm,
                   origin = [60mm, W - 9mm, 14mm], normal = [0mm, 1mm, 0mm]);
// snap hook (undercut wedge on the outside of wall at +Y, needs a lifter)
let hook = extrude(width = 10.0mm, depth = 8.0mm, distance = 3.0mm,
                   origin = [90mm, W - 2mm, 16mm], normal = [0mm, 1mm, 0mm]);

// --- correct feature order: hollow the shell FIRST, then add the ribs and
// bosses that stand on the inside floor, then cut the side windows and pilots.
let shell = boolean_subtract(base = outer, tool = cav);
let housing = boolean_union(base = shell, tool = rib1)
    |> boolean_union(tool = rib2)
    |> boolean_union(tool = rib3)
    |> boolean_union(tool = rib4)
    |> boolean_union(tool = boss1)
    |> boolean_union(tool = boss2)
    |> boolean_union(tool = boss3)
    |> boolean_union(tool = boss4)
    |> boolean_union(tool = hook)
    |> boolean_subtract(tool = win1)
    |> boolean_subtract(tool = win2)
    |> drill_hole(center = [12mm, 12mm, 4mm], diameter = 2.9mm, depth = 8mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [L - 12mm, 12mm, 4mm], diameter = 2.9mm, depth = 8mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [12mm, W - 12mm, 4mm], diameter = 2.9mm, depth = 8mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [L - 12mm, W - 12mm, 4mm], diameter = 2.9mm, depth = 8mm, axis = [0mm, 0mm, 1mm]);
"""
w("s04_injection.aether", inj)

# S4b: draft-free variant (DFM draft detector must catch it)
inj_flat = inj.replace("param draft_deg = 1.5;", "param draft_deg = 0.0;")
w("s04b_injection_nodraft.aether", inj_flat)

# ===========================================================================
# S5  sheet metal
# ===========================================================================
sheet = """// S5 sheet metal bracket: 2 mm CRS, L-bend, 4 x M6 holes, 2 stiffening
// embosses.  The DSL has sheetmetal_flange(length,width,thickness) only, so
// this file first tries that primitive, then tries the documented
// unfold_dxf pipeline op on a bent solid built from plates.
let blank = sheetmetal_flange(length = 120.0mm, width = 80.0mm, thickness = 2.0mm);
// fake L-bend from two plates (a real sheet-metal modeler would keep bend
// radius / K-factor / flat pattern; here it is just two solids unioned)
let leg = box(dx = 120.0mm, dy = 2.0mm, dz = 60.0mm);
let base = extrude(width = 120.0mm, depth = 80.0mm, distance = 2.0mm,
                   origin = [0mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
let bend = extrude(width = 120.0mm, depth = 2.0mm, distance = 60.0mm,
                   origin = [0mm, 78mm, 2mm], normal = [0mm, 0mm, 1mm]);
let bent = boolean_union(base = base, tool = bend)
    |> drill_hole(center = [20mm, 20mm, -1mm], diameter = 6.6mm, depth = 4mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [100mm, 20mm, -1mm], diameter = 6.6mm, depth = 4mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [20mm, 60mm, -1mm], diameter = 6.6mm, depth = 4mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [100mm, 60mm, -1mm], diameter = 6.6mm, depth = 4mm, axis = [0mm, 0mm, 1mm])
    |> unfold_dxf();
"""
w("s05_sheetmetal.aether", sheet)

# ===========================================================================
# S6  hydraulic manifold : 3 mutually perpendicular bores + ports
# ===========================================================================
man = """// S6 hydraulic valve block 120 x 100 x 80, Al 6082-T6.
// Three mutually perpendicular D20 bores meeting at (70,30,40): X through,
// Y through, Z from the top.  Plus 2 x SAE-8 port counterbores, 2 x plug
// holes, 4 x M8 mounting tapped holes, one D8 x 70 deep cross drill (L/D 8.75).
@param(group = "Block", min = 80mm, max = 160mm) param L = 120.0mm;
@param(group = "Block", min = 60mm, max = 140mm) param W = 100.0mm;
@param(group = "Block", min = 50mm, max = 120mm) param H = 80.0mm;
@param(group = "Bores", min = 10mm, max = 30mm) param bore_r = 10.0mm;

// X bore at y = 30, z = 40
let bx = cylinder(radius = bore_r, height = L + 4mm, center = [-2mm, 30mm, 40mm], axis = [1mm, 0mm, 0mm]);
// Y bore at x = 70, z = 40
let by = cylinder(radius = bore_r, height = W + 4mm, center = [70mm, -2mm, 40mm], axis = [0mm, 1mm, 0mm]);
// Z bore at x = 70, y = 30 from the top face down into the X bore
let bz = cylinder(radius = bore_r, height = 45.0mm, center = [70mm, 30mm, 36mm], axis = [0mm, 0mm, 1mm]);
// deep D8 cross drill (L/D = 8.75) from +X face into the X bore
let block = box(dx = L, dy = W, dz = H)
    |> boolean_subtract(tool = bx)
    |> boolean_subtract(tool = by)
    |> boolean_subtract(tool = bz)
    |> drill_hole(center = [L + 1mm, 30mm, 65mm], diameter = 8.0mm, depth = 70.0mm, axis = [-1mm, 0mm, 0mm])
    |> counterbore(center = [20mm, 50mm, -1mm], cbore_diam = 30.0mm, cbore_depth = 12.0mm, bore_diam = 18.0mm, bore_depth = H + 2mm)
    |> counterbore(center = [100mm, 50mm, -1mm], cbore_diam = 30.0mm, cbore_depth = 12.0mm, bore_diam = 18.0mm, bore_depth = H + 2mm)
    |> drill_hole(center = [10mm, 10mm, -1mm], diameter = 6.8mm, depth = 25.0mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [L - 10mm, 10mm, -1mm], diameter = 6.8mm, depth = 25.0mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [10mm, W - 10mm, -1mm], diameter = 6.8mm, depth = 25.0mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [L - 10mm, W - 10mm, -1mm], diameter = 6.8mm, depth = 25.0mm, axis = [0mm, 0mm, 1mm]);
"""
w("s06_manifold.aether", man)

# manifold reference: 3 crossing bores only (closed-form volume incl. Steinmetz)
man_ref = """// S6b manifold reference: block minus three mutually perpendicular D20 bores.
let bx = cylinder(radius = 10.0mm, height = 124.0mm, center = [-2mm, 30mm, 40mm], axis = [1mm, 0mm, 0mm]);
let by = cylinder(radius = 10.0mm, height = 104.0mm, center = [70mm, -2mm, 40mm], axis = [0mm, 1mm, 0mm]);
let bz = cylinder(radius = 10.0mm, height = 45.0mm, center = [70mm, 30mm, 36mm], axis = [0mm, 0mm, 1mm]);
let block = box(dx = 120.0mm, dy = 100.0mm, dz = 80.0mm)
    |> boolean_subtract(tool = bx)
    |> boolean_subtract(tool = by)
    |> boolean_subtract(tool = bz);
"""
w("s06b_manifold_ref.aether", man_ref)
print("done")
