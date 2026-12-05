#!/usr/bin/env python
"""Generate S7..S10 + boundary probe models."""
import math
import os

OUT = "G:/newcad/target/deep-c/models"
os.makedirs(OUT, exist_ok=True)


def w(name, text):
    with open(os.path.join(OUT, name), "w", encoding="utf-8") as fh:
        fh.write(text)
    print("wrote", name, len(text), "B")


def poly_sketch(name, pts, close=True):
    lines = ["sketch %s {" % name]
    for i, (x, y) in enumerate(pts):
        lines.append("    point p%d = [%.6f, %.6f];" % (i, x, y))
    n = len(pts)
    for i in range(n if close else n - 1):
        lines.append("    line e%d(p%d, p%d);" % (i, i, (i + 1) % n))
    lines.append("}")
    return "\n".join(lines)


# ===========================================================================
# S7  rotating machinery : semi-open impeller, 8 straight radial blades
# ===========================================================================
NBLADE = 8
r1, r2, tb = 30.0, 88.0, 3.0   # blade root / tip radius, half thickness
z0, z1 = 24.0, 54.0            # blade axial span (24 embeds 1 mm into the shroud)

blade_sketches = []
blade_lets = []
union_ops = []
for k in range(NBLADE):
    phi = 2.0 * math.pi * k / NBLADE
    c, s = math.cos(phi), math.sin(phi)
    # tangential unit vector
    tx, ty = -s, c
    pts = []
    for rr in (r1, r2):
        for tt in (-tb, tb):
            pts.append((rr * c + tt * tx, rr * s + tt * ty))
    # order: (r1,-t),(r2,-t),(r2,+t),(r1,+t) -> needs explicit order
    pts = [(r1 * c - tb * tx, r1 * s - tb * ty),
           (r2 * c - tb * tx, r2 * s - tb * ty),
           (r2 * c + tb * tx, r2 * s + tb * ty),
           (r1 * c + tb * tx, r1 * s + tb * ty)]
    blade_sketches.append(poly_sketch("blade%d" % k, pts))
    blade_lets.append("let bl%d = extrude(sketch = blade%d, distance = %.3fmm,\n"
                      "                  origin = [0mm, 0mm, %.3fmm], normal = [0mm, 0mm, 1mm]);"
                      % (k, k, z1 - z0, z0))

imp = """// S7 rotating machinery : semi-open impeller D176, 8 straight radial blades.
// hub D60 x 20 + back shroud D180 x 5 + 8 blades 58 long x 6 thick x 30 high
// + D25 through bore.  Blade flanks here are FLAT (no twist, no airfoil, no
// shroud surface of revolution): the DSL has no twisted-sweep/section-rotation
// primitive and the kernel's twisted_airfoil_blade_brep is not reachable from
// .aether source.
let hub = cylinder(radius = 30.0mm, height = 20.0mm, center = [0mm, 0mm, 0mm], axis = [0mm, 0mm, 1mm]);
let shroud = cylinder(radius = 90.0mm, height = 5.0mm, center = [0mm, 0mm, 20mm], axis = [0mm, 0mm, 1mm]);
""" + "\n".join(blade_sketches) + "\n" + "\n".join(blade_lets) + """
let imp0 = boolean_union(base = hub, tool = shroud);
""" + "\n".join("let imp%d = boolean_union(base = imp%d, tool = bl%d);" % (k + 1, k, k) for k in range(NBLADE)) + """
let bore = cylinder(radius = 12.5mm, height = 40.0mm, center = [0mm, 0mm, -5mm], axis = [0mm, 0mm, 1mm]);
let impeller = boolean_subtract(base = imp%d, tool = bore);
""" % NBLADE
w("s07_impeller.aether", imp)

# S7b : loft attempt for a twisted/tapered blade (the only free-form primitive)
w("s07b_loft_blade.aether", """// S7b free-form blade attempt with the only loft primitive available:
// loft_g3(width, depth, height, taper) -> three FIXED rectangle sections;
// no section list, no guide curves, no twist angle, no rotation of sections.
let blade = loft_g3(width = 120.0mm, depth = 40.0mm, height = 60.0mm, taper = 0.55);
""")

# S7c : the kernel has twisted_airfoil_blade_brep / build_exact_blisk_brep but is
# there a DSL entry point?  Probe an op name that would be the natural spelling.
w("s07c_airfoil_op.aether", """// S7c probe: is there any DSL op for a twisted airfoil / blisk?
let blade = twisted_airfoil_blade(length = 120.0mm, chord = 40.0mm, twist_deg = 30.0);
""")

# ===========================================================================
# S8  gears / splines / threads
# ===========================================================================
def involute_gear_poly(m=2.0, z=20, alpha_deg=20.0, npts=6, ntip=1):
    """Polygon approximation of an involute spur gear outline (single closed loop)."""
    rp = m * z / 2.0
    ra = rp + m
    rf = rp - 1.25 * m
    rb = rp * math.cos(math.radians(alpha_deg))
    inv = lambda a: math.tan(a) - a
    inv_a = inv(math.radians(alpha_deg))
    # half tooth angular width at pitch circle
    half = math.pi / (2.0 * z)
    pts = []
    for k in range(z):
        phi = 2.0 * math.pi * k / z
        # negative-angle flank, root -> tip  (keeps the traversal CCW overall)
        for i in range(npts + 1):
            r = rb + (ra - rb) * i / npts
            a = math.acos(min(1.0, rb / r))
            th = half + inv_a - inv(a)
            if i == 0:
                r = rf
                th = half + inv_a - inv(math.acos(min(1.0, rb / rf))) if rf > rb else half + inv_a
            pts.append((r * math.cos(phi - th), r * math.sin(phi - th)))
        # positive-angle flank, tip -> root
        for i in range(npts, -1, -1):
            r = rb + (ra - rb) * i / npts
            a = math.acos(min(1.0, rb / r))
            th = half + inv_a - inv(a)
            if i == 0:
                r = rf
                th = half + inv_a - inv(math.acos(min(1.0, rb / rf))) if rf > rb else half + inv_a
            pts.append((r * math.cos(phi + th), r * math.sin(phi + th)))
    return pts


gear_pts = involute_gear_poly()
gear = """// S8 involute spur gear m=2 z=20 (pitch D40, tip D44, root D35), 20 wide,
// D12 bore, 4x2 keyway.  The tooth flanks are a %d-point polyline: the DSL has
// NO involute primitive, so this is a chordal approximation of the involute.
""" % len(gear_pts) + poly_sketch("gear_prof", gear_pts) + """
let blank = extrude(sketch = gear_prof, distance = 20.0mm, origin = [0mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
let bore = cylinder(radius = 6.0mm, height = 24.0mm, center = [0mm, 0mm, -2mm], axis = [0mm, 0mm, 1mm]);
let kw = extrude(width = 4.0mm, depth = 3.0mm, distance = 24.0mm,
                 origin = [-2mm, 4.0mm, -2mm], normal = [0mm, 0mm, 1mm]);
let gear = boolean_subtract(base = blank, tool = bore) |> boolean_subtract(tool = kw);
"""
w("s08_gear.aether", gear)

# S8b : thread probe - drill_hole(thread="M8")
w("s08b_thread.aether", """// S8b thread probe: drill_hole(thread="M8") on a 20 mm plate.
// The documented primitive takes a thread size; the question is whether any
// helical thread geometry (or even the correct tap-drill D6.8) comes out.
let plate = box(dx = 60.0mm, dy = 60.0mm, dz = 20.0mm)
    |> drill_hole(center = [20mm, 30mm, -1mm], thread = "M8", depth = 22mm, axis = [0mm, 0mm, 1mm])
    |> drill_hole(center = [40mm, 30mm, -1mm], diameter = 6.8mm, depth = 22mm, axis = [0mm, 0mm, 1mm]);
""")

# S8c : straight-sided spline (shaft hub interface), polygon
sp_pts = []
NS = 8
for k in range(NS):
    a = 2 * math.pi * k / NS
    for (rr, da) in ((15.0, -0.09), (18.0, -0.055), (18.0, 0.055), (15.0, 0.09)):
        sp_pts.append((rr * math.cos(a + da), rr * math.sin(a + da)))
spl = """// S8c straight-sided spline 8 x D30/D36, 15 long (polygon, no true spline op).
""" + poly_sketch("spline_prof", sp_pts) + """
let spline = extrude(sketch = spline_prof, distance = 15.0mm, origin = [0mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
"""
w("s08c_spline.aether", spl)

# ===========================================================================
# S9  profile frame / weldment
# ===========================================================================
w("s09_tube_rhs.aether", """// S9 profile tube: RHS 40 x 40 x 2, 1000 long (a real weldment library item).
let outer = box(dx = 40.0mm, dy = 40.0mm, dz = 1000.0mm);
let inner = box(dx = 36.0mm, dy = 36.0mm, dz = 1002.0mm);
let tube = boolean_subtract(base = outer, tool = inner);
""")
w("s09_frame.aether", """// S9 welded portal frame: 2 x RHS 60x60x600 columns + 1 RHS 860x60x60 beam.
// (Overlaps of 30 mm are deliberate so the union has material to fuse.)
let col1 = box(dx = 60.0mm, dy = 60.0mm, dz = 600.0mm);
let col2 = box(dx = 60.0mm, dy = 60.0mm, dz = 600.0mm);
// ---------------------------------------------------------------- placed by
// extrusion because the DSL has no translate/rotate transform
let beam = extrude(width = 60.0mm, depth = 60.0mm, distance = 860.0mm,
                   origin = [-30mm, 0mm, 540mm], normal = [1mm, 0mm, 0mm]);
let col2p = extrude(width = 60.0mm, depth = 60.0mm, distance = 600.0mm,
                    origin = [740mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
let frame = boolean_union(base = col1, tool = beam)
    |> boolean_union(tool = col2p);
""")
w("s09_frame_gusset.aether", """// S9b frame with triangular gusset plates (real weldment detail).
let col1 = box(dx = 60.0mm, dy = 60.0mm, dz = 600.0mm);
let col2p = extrude(width = 60.0mm, depth = 60.0mm, distance = 600.0mm,
                    origin = [740mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
let beam = extrude(width = 60.0mm, depth = 60.0mm, distance = 860.0mm,
                   origin = [-30mm, 0mm, 540mm], normal = [1mm, 0mm, 0mm]);
sketch gusset {
    point g0 = [0.0, 0.0];
    point g1 = [100.0, 0.0];
    point g2 = [0.0, 100.0];
    line e0(g0, g1);
    line e1(g1, g2);
    line e2(g2, g0);
}
let gus = extrude(sketch = gusset, distance = 10.0mm, origin = [50mm, 50mm, 440mm], normal = [0mm, 1mm, 0mm]);
let frame = boolean_union(base = col1, tool = beam)
    |> boolean_union(tool = col2p)
    |> boolean_union(tool = gus);
""")

# ===========================================================================
# S10 assembly
# ===========================================================================
w("s10a_multibody.aether", """// S10a multi-body probe: two disjoint parts declared independently.
// Which one does the export channel see?  Is there any body tree?
let part_a = box(dx = 40.0mm, dy = 40.0mm, dz = 40.0mm);
let part_b = extrude(width = 40.0mm, depth = 40.0mm, distance = 40.0mm,
                     origin = [100mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
""")
w("s10b_union_disjoint.aether", """// S10b two disjoint solids merged by a union (the only way to keep 2 volumes).
let a = box(dx = 40.0mm, dy = 40.0mm, dz = 40.0mm);
let b = extrude(width = 40.0mm, depth = 40.0mm, distance = 40.0mm,
                origin = [100mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
let both = boolean_union(base = a, tool = b);
""")
w("s10c_asm_clearance.aether", """// S10c 3-part assembly with NOMINAL clearances, modelled in one source file.
// housing: block 120x100x60 with a D50 H7 bore
// cover:   plate 120x100x8 with D49.8 spigot (0.2 diametral clearance)
// shaft:   D49.6 (0.2 clearance in the housing bore)
let housing = box(dx = 120.0mm, dy = 100.0mm, dz = 60.0mm);
let h_bore = cylinder(radius = 25.0mm, height = 64.0mm, center = [60mm, 50mm, -2mm], axis = [0mm, 0mm, 1mm]);
let h = boolean_subtract(base = housing, tool = h_bore);
let cover = extrude(width = 120.0mm, depth = 100.0mm, distance = 8.0mm,
                    origin = [0mm, 0mm, 60mm], normal = [0mm, 0mm, 1mm]);
let spigot = cylinder(radius = 24.9mm, height = 6.0mm, center = [60mm, 50mm, 54mm], axis = [0mm, 0mm, 1mm]);
let c = boolean_union(base = cover, tool = spigot);
let shaft = cylinder(radius = 24.8mm, height = 90.0mm, center = [60mm, 50mm, 20mm], axis = [0mm, 0mm, 1mm]);
// interference check in the only way the DSL offers: boolean intersection
let i_housing_spigot = boolean_intersect(base = h, tool = c);
""")
w("s10d_asm_interf.aether", """// S10d same assembly but the spigot is OVERSIZE by 0.2 mm -> real interference
// of pi*(25.1^2-25^2)*6 = 189.0 mm^3 expected.
let housing = box(dx = 120.0mm, dy = 100.0mm, dz = 60.0mm);
let h_bore = cylinder(radius = 25.0mm, height = 64.0mm, center = [60mm, 50mm, -2mm], axis = [0mm, 0mm, 1mm]);
let h = boolean_subtract(base = housing, tool = h_bore);
let cover = extrude(width = 120.0mm, depth = 100.0mm, distance = 8.0mm,
                    origin = [0mm, 0mm, 60mm], normal = [0mm, 0mm, 1mm]);
let spigot = cylinder(radius = 25.1mm, height = 6.0mm, center = [60mm, 50mm, 54mm], axis = [0mm, 0mm, 1mm]);
let c = boolean_union(base = cover, tool = spigot);
let inter = boolean_intersect(base = h, tool = c);
""")

# ===========================================================================
# S14 param sweep : simple plate with 3 independent params (exact volume)
# ===========================================================================
w("s14_plate.aether", """// S14 parametric plate: closed-form volume V = L*W*T - pi*r^2*T
@param(group = "Plate", min = 80mm, max = 200mm) param L = 100.0mm;
@param(group = "Plate", min = 50mm, max = 150mm) param W = 60.0mm;
@param(group = "Plate", min = 5mm, max = 30mm) param T = 10.0mm;
@param(group = "Hole", min = 3mm, max = 20mm) param hole_d = 10.0mm;
let plate = box(dx = L, dy = W, dz = T)
    |> drill_hole(center = [L * 0.5, W * 0.5, -1mm], diameter = hole_d, depth = T + 2mm, axis = [0mm, 0mm, 1mm]);
""")

# ===========================================================================
# S16 scale models
# ===========================================================================
holes = "\n".join(
    "    |> drill_hole(center = [%.2fmm, %.2fmm, -1mm], diameter = 5.0mm, depth = 22mm, axis = [0mm, 0mm, 1mm])"
    % (10 + 20 * (i % 10), 10 + 20 * (i // 10)) for i in range(50))
w("s16_plate50.aether", """// S16 50-hole plate via 50 explicit drill_hole steps.
let plate = box(dx = 210.0mm, dy = 110.0mm, dz = 20.0mm)
""" + holes + ";\n")
w("s16_pattern50.aether", """// S16 50 holes via linear_pattern (10 x 5) - tests the pattern op path.
let plate = box(dx = 210.0mm, dy = 110.0mm, dz = 20.0mm)
    |> linear_pattern(count_x = 10, count_y = 5, spacing_x = 20.0mm, spacing_y = 20.0mm,
                      hole_diam = 5.0mm, origin = [10mm, 10mm, -1mm], depth = 22mm);
""")
w("s16_pattern48_circ.aether", """// S16 circular pattern with count = 48: does it clamp to 32?
let disc = cylinder(radius = 100.0mm, height = 10.0mm, center = [0mm, 0mm, 0mm], axis = [0mm, 0mm, 1mm])
    |> pattern_circular(count = 48, pcd = 160.0mm, hole_diam = 6.0mm,
                        center = [0mm, 0mm, -1mm], depth = 12.0mm);
""")
NL = chr(10)
rib_defs = NL.join(
    "let rib%d = extrude(width = 90.0mm, depth = 8.0mm, distance = 1.2mm," % i
    + NL + "                  origin = [%.2fmm, 5mm, 3mm], normal = [1mm, 0mm, 0mm]);" % (5 + 4.0 * i)
    for i in range(20))
rib_ops = "".join(NL + "    |> boolean_union(tool = rib%d)" % i for i in range(20))
w("s16_ribs20.aether", "// S16 20 ribs on a plate (20 explicit union features)." + NL
  + "let plate = box(dx = 100.0mm, dy = 100.0mm, dz = 3.0mm);" + NL
  + rib_defs + NL + "let r = plate" + rib_ops + ";" + NL)
steps = NL.join(
    "    |> drill_hole(center = [%.2fmm, %.2fmm, -1mm], diameter = 6.0mm, depth = 52mm, axis = [0mm, 0mm, 1mm])"
    % (10 + 15 * (i % 8), 10 + 15 * (i // 8)) for i in range(28))
w("s16_box29.aether", """// S16 29-step box (28 holes + box) - response-size reference.
let b = box(dx = 200.0mm, dy = 150.0mm, dz = 50.0mm)
""" + steps + ";\n")

print("done2")
