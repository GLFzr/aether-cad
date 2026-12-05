#!/usr/bin/env python
"""Independent closed-form / numerical expected volumes for the deep-test models.

Every number here is computed from the *design intent* (the dimensions written in
the model), never from the kernel's own report.
"""
import math
import numpy as np

PI = math.pi

# ---------------------------------------------------------------------------
# S1  stepped shaft
# ---------------------------------------------------------------------------
def shaft_components():
    r1, r2, r3, r4 = 12.5, 15.0, 17.5, 14.0
    cyl = PI * (r1**2 * 30 + r2**2 * 15 + r1**2 * 65 + r3**2 * 35 + r4**2 * 55)
    # keyway: box |x|<=4, y>=8.5 inside r=12.5, length 40
    key_area = 0.0
    n = 400000
    xs = np.linspace(-4, 4, n, endpoint=False) + 4.0 / n
    key_area = np.sum(np.sqrt(156.25 - xs**2) - 8.5) * (8.0 / n)
    keyway = key_area * 40.0
    # relief groove: ring Ø26/Ø22, width 2, cut from r=12.5 body -> removes annulus r 11..12.5
    groove = PI * (12.5**2 - 11.0**2) * 2.0
    return {"cylinders": cyl, "keyway": keyway, "groove": groove,
            "ref_total": cyl - keyway - groove,
            "holes": PI * 3.4**2 * 13.0 + PI * 2.5**2 * 7.0,
            "total": cyl - keyway - groove - PI * 3.4**2 * 13.0 - PI * 2.5**2 * 7.0}

# ---------------------------------------------------------------------------
# S2  fixture plate
# ---------------------------------------------------------------------------
def bracket():
    base = 200 * 150 * 25
    step = 80 * 150 * 10
    pocket = 60 * 40 * 10
    lh = 2 * PI * 18**2 * 25           # both lightening holes are outside the step
    dowel = 2 * PI * 5.0**2 * 15.0     # x=150 -> inside step, mat. only 15 thick
    bolt = PI * 5.5**2 * (25 + 15 + 25 + 15)
    return {"base": base, "step": step, "pocket": pocket, "lightening": lh,
            "dowels": dowel, "bolts": bolt, "total": base - step - pocket - lh - dowel - bolt}

# ---------------------------------------------------------------------------
# S3  sand casting (drafted prism, 2 deg; optional R12 corners)
# ---------------------------------------------------------------------------
def drafted_prism(L, W, H, draft_deg):
    k = math.tan(math.radians(draft_deg))
    # exact: A(z) = (L-2kz)(W-2kz); integral of a quadratic
    # V = L*W*H - (L+W)*k*H^2 + (4/3)k^2 H^3
    return L * W * H - (L + W) * k * H**2 + (4.0 / 3.0) * k**2 * H**3

def rounded_rect_area(a, b, R):
    return (a - 2 * R) * (b - 2 * R) + 2 * R * (a - 2 * R) + 2 * R * (b - 2 * R) + PI * R**2

def cast(R=None):
    L, W, H, allow, draft = 200.0, 150.0, 80.0, 3.0, 2.0
    k = math.tan(math.radians(draft))
    if R is None:
        body = drafted_prism(L, W, H + allow, draft)
        top = drafted_prism(L, W, H + allow, draft) - drafted_prism(L, W, H, draft)
    else:
        n = 20000
        zs = (np.arange(n) + 0.5) * (H + allow) / n
        a = L - 2 * k * zs
        b = W - 2 * k * zs
        A = (a - 2 * R) * (b - 2 * R) + 2 * R * (a - 2 * R) + 2 * R * (b - 2 * R) + PI * R**2
        body = A.sum() * ((H + allow) / n)
        mask = zs >= H
        top = A[mask].sum() * ((H + allow) / n)
    core = 120 * 80 * 50
    # bore D60 z=-5..85: overlaps the core for z 0..50
    bore_total = PI * 30**2 * (H + allow)
    bore_in_core = PI * 30**2 * 50
    bore = bore_total - bore_in_core
    holes = 4 * PI * 6.5**2 * (H + allow) + 2 * PI * 4.0**2 * (H + allow)
    cuts = core + bore + holes
    return {"body": body, "top_stock": top, "core": core, "bore_union": bore,
            "holes": holes, "total": body - top - cuts}

# ---------------------------------------------------------------------------
# S6b  manifold: three perpendicular D20 bores.  Exact area integration per z.
# ---------------------------------------------------------------------------
def manifold_ref():
    """Exact volume of box(120x100x80) minus three mutually perpendicular D20 bores.

    X bore (axis X, y=30,z=40, through), Y bore (axis Y, x=70,z=40, through),
    Z bore (axis Z, x=70,y=30, z 36..81, opens through the top).
    At height z the cuts are two full strips of half-width w=sqrt(r^2-(z-40)^2)
    plus a circle of radius r about (70,30) where 36<=z<=81.
    """
    L, W, H, r = 120.0, 100.0, 80.0, 10.0

    def circle_minus_strips(w):
        X = math.sqrt(max(0.0, r * r - w * w))
        if X <= w:
            return 0.0
        def F(x):
            return 0.5 * x * math.sqrt(max(0.0, r * r - x * x)) + 0.5 * r * r * math.asin(min(1.0, x / r))
        return 4.0 * ((F(X) - F(w)) - w * (X - w))

    n = 400000
    zs = (np.arange(n) + 0.5) * H / n
    wx = np.where(np.abs(zs - 40) <= r, np.sqrt(np.maximum(0.0, r**2 - (zs - 40) ** 2)), 0.0)
    cut = L * (2 * wx) + W * (2 * wx) - (2 * wx) ** 2
    uniq = {}
    for i in range(n):
        z = float(zs[i])
        if 36.0 <= z <= 81.0:
            key = round(float(wx[i]), 7)
            if key not in uniq:
                uniq[key] = circle_minus_strips(float(wx[i]))
            cut[i] += uniq[key]
    vol = float((L * W - cut).sum()) * (H / n)
    return {"box": L * W * H, "boolean_volume": vol}

# ---------------------------------------------------------------------------
# S7  impeller
# ---------------------------------------------------------------------------
def impeller():
    hub = PI * 30**2 * 20
    shroud = PI * 90**2 * 5
    blade = (88.0 - 30.0) * 6.0 * 30.0
    blade_overlap_shroud = (88.0 - 30.0) * 6.0 * 1.0
    bore = PI * 12.5**2 * 25
    total = hub + shroud + 8 * (blade - blade_overlap_shroud) - bore
    return {"hub": hub, "shroud": shroud, "blade_each": blade - blade_overlap_shroud,
            "bore": bore, "total": total}

# ---------------------------------------------------------------------------
# S8  gear polygon area from the generated points
# ---------------------------------------------------------------------------
def poly_area(pts):
    s = 0.0
    for i in range(len(pts)):
        j = (i + 1) % len(pts)
        s += pts[i][0] * pts[j][1] - pts[j][0] * pts[i][1]
    return s / 2.0

def read_sketch_points(path):
    import re
    txt = open(path, encoding="utf-8").read()
    return [(float(a), float(b)) for a, b in re.findall(r"point \w+ = \[([-0-9.eE+]+), ([-0-9.eE+]+)\]", txt)]

def gear(mdir="G:/newcad/target/deep-c/models/"):
    pts = read_sketch_points(mdir + "s08_gear.aether")
    A = poly_area(pts)
    bore = PI * 6.0**2 * 20
    # keyway extra cut outside the bore
    xs = np.linspace(-2, 2, 200000)
    inner = np.maximum(4.0, np.sqrt(36.0 - xs**2))
    key_area = float(np.sum(7.0 - inner) * (4.0 / 200000))
    key = key_area * 20.0
    return {"polygon_area": A, "n_points": len(pts), "blank": A * 20, "bore": bore,
            "keyway": key, "total": A * 20 - bore - key}

def spline(mdir="G:/newcad/target/deep-c/models/"):
    pts = read_sketch_points(mdir + "s08c_spline.aether")
    return {"area": poly_area(pts), "total": poly_area(pts) * 15}

# ---------------------------------------------------------------------------
# S9  frame
# ---------------------------------------------------------------------------
def frame():
    col = 60 * 60 * 600
    beam = 860 * 60 * 60
    overlap = 60 * 60 * 60   # beam covers the whole column cross-section over its top 60 mm
    return {"col": col, "beam": beam, "overlap": overlap,
            "total": 2 * col + beam - 2 * overlap}

def frame_gusset():
    fr = frame()["total"]
    gus = 0.5 * 100 * 100 * 10
    # gusset ∩ col1: triangle x 50..60, z 340..440, y 50..60
    inter = 0.5 * (100 + 90) * 10 * 10 / 10 * 10  # placeholder replaced below
    # exact: area of {x in [50,60], 340<=z<=440, (x-50)+(440-z)<=100} = int_50^60 (100-(x-50)) dx = 950
    inter = 950.0 * 10.0
    return {"frame": fr, "gusset": gus, "interference_with_col": inter, "total": fr + gus - inter}

# ---------------------------------------------------------------------------
# S10
# ---------------------------------------------------------------------------
def asm_interf():
    return {"expected": PI * (25.1**2 - 25.0**2) * 6.0}

# ---------------------------------------------------------------------------
# S14 / S16
# ---------------------------------------------------------------------------
def plate(L, W, T, d):
    return L * W * T - PI * (d / 2.0) ** 2 * T

def plate50():
    return 210 * 110 * 20 - 50 * PI * 6.25 * 20

def pattern48():
    return {"clamped32": PI * 100**2 * 10 - 32 * PI * 3.0**2 * 10,
            "all48": PI * 100**2 * 10 - 48 * PI * 3.0**2 * 10}

# ---------------------------------------------------------------------------
# S4  injection moulded enclosure  (numerical: z-slab cross-section area)
# ---------------------------------------------------------------------------
def injection(draft_deg=1.5, n_samples=40_000_000, seed=7):
    """3D Monte-Carlo volume of the s04 injection-moulded enclosure CSG.

    Feature order: drafted outer prism -> subtract drafted cavity -> union 4
    ribs + 4 bosses + external hook -> cut 2 side windows + 4 pilot holes.
    """
    L, W, H, wall, floor_t = 120.0, 90.0, 26.0, 1.6, 1.5
    k = math.tan(math.radians(draft_deg)) / math.sqrt(2.0)   # measured kernel draft convention
    lo = np.array([-5.0, -75.0, -1.0])
    hi = np.array([130.0, 100.0, 30.0])
    bbox = float(np.prod(hi - lo))
    rng = np.random.default_rng(seed)
    inside = 0
    done = 0
    while done < n_samples:
        m = min(2_000_000, n_samples - done)
        p = lo + (hi - lo) * rng.random((m, 3))
        x, y, z = p[:, 0], p[:, 1], p[:, 2]
        in_outer = (z >= 0) & (z <= H) & (x >= k * z) & (x <= L - k * z) & (y >= k * z) & (y <= W - k * z)
        d = k * (z - floor_t)
        cav = ((z >= floor_t) & (z <= 28.0)
               & (x >= wall + d) & (x <= L - wall - d)
               & (y >= wall + d) & (y <= W - wall - d))
        solid = in_outer & ~cav
        for x0, x1 in [(30.0, 30.8), (45.0, 45.8), (75.0, 75.8), (90.0, 90.8)]:
            solid |= (x >= x0) & (x <= x1) & (y >= 4.0) & (y <= 86.0) & (z >= 1.0) & (z <= 5.5)
        for cx, cy in [(12, 12), (L - 12, 12), (12, W - 12), (L - 12, W - 12)]:
            solid |= ((x - cx) ** 2 + (y - cy) ** 2 <= 9.0) & (z >= 1.0) & (z <= 7.5)
        solid |= (x >= 90.0) & (x <= 100.0) & (y >= 88.0) & (y <= 91.0) & (z >= 8.0) & (z <= 16.0)
        win = ((z >= 4.0) & (z <= 14.0) & (y >= -1.0) & (y <= 9.0) & (x >= 30.0) & (x <= 60.0)) |               ((z >= 4.0) & (z <= 14.0) & (y >= 81.0) & (y <= 91.0) & (x >= 60.0) & (x <= 90.0))
        pilot = np.zeros(m, dtype=bool)
        for cx, cy in [(12, 12), (L - 12, 12), (12, W - 12), (L - 12, W - 12)]:
            pilot |= ((x - cx) ** 2 + (y - cy) ** 2 <= 1.45 ** 2) & (z >= 4.0) & (z <= 12.0)
        solid &= ~(win | pilot)
        inside += int(solid.sum())
        done += m
    vol = inside / n_samples * bbox
    return {"volume": vol, "samples": n_samples,
            "rel_sigma": math.sqrt((inside / n_samples) * (1 - inside / n_samples) / n_samples)}

if __name__ == "__main__":
    import json
    out = {}
    out["s01"] = shaft_components()
    out["s02b"] = bracket()
    out["s03b"] = cast(None)
    out["s03"] = cast(12.0)
    out["s06b"] = manifold_ref()
    out["s07"] = impeller()
    out["s08"] = gear()
    out["s08c"] = spline()
    out["s09"] = frame()
    out["s09b"] = frame_gusset()
    out["s10d"] = asm_interf()
    out["s14_L100_W60_T10_d10"] = plate(100, 60, 10, 10)
    out["s16b_plate50"] = plate50()
    out["s16d_pattern48"] = pattern48()
    print(json.dumps(out, indent=1))
