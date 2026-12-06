#!/usr/bin/env python
"""Generate the frozen Gate-S corpora into tools/gate_s/cases/*.json.

Corpus-A (66 cases) is generated mechanically from
docs/evidence/deep_test/matrix.json (66 rows = 33 scenarios x 2 builds):
the volume oracle is matrix.json.expected_master (independent closed-form /
Monte-Carlo / slab-integration values), the representation and status
expectations come from the Gate-S spec, never from the observed row.

Corpus-B (28 cases) encodes the 10 grading dimensions A-J of
docs/INDUSTRIAL_CHALLENGE.md §3 with the independent quantities stated there
(analytic volume chain of GBX-45, Steiner formula for the R6 rolling fillet,
interference volume pi*(98.5^2-98^2)*4, etc.).

Corpus-C (74 cases) is the honesty corpus: 24 silent-error inputs from
DEEP_TEST_MATRIX §17 / final_run.py BAD table, the 5 LEAD_PROBES facts, and the
scriptable audit probes from CAPABILITY_AUDIT §3 (E1/E2/E3/E9/E45/E4/E14/E47),
plus the 3 fast audit probes (M06/M09/D04) restored in the v2 freeze.

Run:  python tools/gate_s/gen_cases.py
"""
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
CASES = os.path.join(HERE, "cases")
MATRIX = os.path.join(REPO, "docs", "evidence", "deep_test", "matrix.json")
REGISTER = os.path.join(REPO, "docs", "evidence", "plan_audit", "register.json")

DEEP = "docs/evidence/deep_test/models/"
EXAM = "docs/challenge_exam/models/"

BOX = "let b = box(dx = 100mm, dy = 80mm, dz = 50mm);"
BOX10 = "let b = box(dx = 10mm, dy = 10mm, dz = 10mm);"

# scenarios whose STEP representation is checked inside the FAST budget
FAST_REP = {"S1c", "S2", "S3", "S6", "S6b"}
# scenarios too slow for the 6-minute budget (measured on HEAD, see REPORT §2)
SLOW = {"S16b", "S16c", "S16d", "S16g", "S16h"}
# volume oracle tolerance keyed by scenario (method in matrix.expected_volume_notes)
TOL = {"S4": 1e-4, "S4b": 1e-4, "S6b": 1e-6}
DEFAULT_TOL = 1e-6

# ---------------------------------------------------------------------------
# [POST-v2] case-layer oracle overrides — docs/evidence/gate_s/case_change_records/0003
# ---------------------------------------------------------------------------
# `docs/evidence/deep_test/matrix.json` is frozen source data and is NOT edited;
# the corrections live here, at the case layer, with provenance.
#
# A-S3b (default/occt): matrix.expected_volume_notes.s03b documents that the old
#   oracle was computed with the *pre-WP-S5 measured kernel draft convention*
#   tan(draft)/sqrt(2).  WP-S5 fixed the draft to the true face-normal convention
#   (B-C-draft-angle: requested 1.5 deg now measures 1.5 deg).  The draft-dependent
#   term is exactly V80(k) = L*W*H - (L+W)*k*H^2 + (4/3)*k^2*H^3 with the finished
#   height H=80 and k=tan(2deg); the draft-independent cut constant C follows from
#   the old oracle: C = V80(tan2deg/sqrt2) - 1736537.320567639 = 608567.244904879.
#   Corrected closed form = V80(tan2deg) - C = 1714042.7162238068 mm3.
#   The matrix tolerance (DEFAULT_TOL 1e-6) is unchanged.
CORRECTED_VOLUME = {
    "A-S3b-default": 1714042.7162238068,
    "A-S3b-occt": 1714042.7162238068,
}
# A-S3-occt: the matrix row recorded an evaluation error (EdgeParallel on a
#   closed/degenerate edge => convex/concave sign undecidable) from BEFORE WP0.1
#   D7.7 (non-straight edges return Ok(false)) and WP-K1 (selector semantics).
#   The scenario now evaluates successfully, so the row becomes a success-path
#   case.  matrix.json carries no independent volume oracle for S3 (only S3b),
#   hence status/representation/schema assertions only — the same set the
#   default-build A-S3 row has.
S3_OCCT_ROW_IS_SUCCESS = True


# ---------------------------------------------------------------------------
# [post-v3] closed-form oracle for A-S4 / A-S4b — case_change_records/0008
# ---------------------------------------------------------------------------
# matrix.expected_master["S4"/"S4b"] came from verify_math.injection(), a 40M-sample
# Monte-Carlo whose draft convention is the PRE-WP-S5 one (k = tan(draft)/sqrt(2),
# see injection():209) and whose stored S4b value is even off by 7.56 mm3 at
# draft=0 (older geometry version).  The enclosure geometry is exactly analytic,
# so the v3 oracle is the closed form below (both shipped builds agree with it to
# 1e-10 relative; MC statistical error is only ~3.3e-5 relative, so the old
# -130.9 / +7.56 mm3 deviations were NOT sampling noise).  Tolerance unchanged.
def _s4_closed_form(draft_deg):
    L, W, H, wall, floor_t = 120.0, 90.0, 26.0, 1.6, 1.5
    k = math.tan(math.radians(draft_deg))
    v_outer = L * W * H - (L + W) * k * H * H + (4.0 / 3.0) * k * k * H ** 3
    a, b = L - 2.0 * wall, W - 2.0 * wall
    u = H - floor_t
    v_cav = a * b * u - (a + b) * k * u * u + (4.0 / 3.0) * k * k * u ** 3
    wall_t = wall - floor_t * k
    hook = 10.0 * 8.0 * (1.4 + 1.5 * k)
    win1 = 30.0 * 10.0 * wall_t + 2 * 0.8 * 5.0 * 1.5
    win2 = 30.0 * 10.0 * wall_t + 1 * 0.8 * 5.0 * 1.5
    ribs = 4 * 0.8 * 82.0 * 4.0
    bosses = 4 * math.pi * 9.0 * 6.0
    pilots = 4 * math.pi * 1.45 ** 2 * 3.5
    return v_outer - v_cav + ribs + bosses + hook - win1 - win2 - pilots


CLOSED_FORM_VOLUME = {
    "A-S4-default": _s4_closed_form(1.5),
    "A-S4-occt": _s4_closed_form(1.5),
    "A-S4b-default": _s4_closed_form(0.0),
    "A-S4b-occt": _s4_closed_form(0.0),
}

# ---------------------------------------------------------------------------
# [v3 / D-032] build semantics after WP-K5 (OCCT is the product default)
# ---------------------------------------------------------------------------
# Before WP-K5 the corpus label `default` meant the pure-Rust parser kernel (the
# app's default features then).  After WP-K5 `cargo build -p aether-app` IS the
# OCCT product build, so the two real Gate-S builds are:
#   old `default` -> `analytic` (--no-default-features, target/analytic/debug)
#   old `occt`    -> `occt`     (product default = OCCT, target/debug)
# Case ids keep their historical suffix (e.g. `A-S1c-default`) so v2 -> v3
# verdicts stay comparable by id; the `build` field is authoritative.
# Provenance: docs/evidence/gate_s/case_change_records/0006-k5-build-semantics.json
BUILD_MAP = {"default": "analytic", "occt": "occt"}
# Cases that intentionally exercise the SHIPPED product default (now OCCT).
PRODUCT_DEFAULT_IDS = {"C-AUDIT-M18-default-build"}
# Core cross-build (parser vs OCCT) cases: build both -> results for `analytic`
# and `default`.  These expectations are build-independent invariants.
BOTH_BUILD_IDS = {
    "C-AUDIT-E1-box-exact",
    "S1-export-igs-empty",
    "S2-evaluate-failure-200",
    "S3-stale-export-after-failure",
}

SCEN_REGISTERS = {
    "S1c": ["S05", "S06"],
    "S2": ["S05", "S06", "A03"],
    "S3": ["S05", "S06", "A03"],
    "S4": ["A01"],
    "S4b": ["A01"],
    "S6": ["A04"],
    "S6b": ["A04", "A06"],
    "S7b": ["A06"],
    "S7c": ["S10", "M11"],
    "S8": ["M14"],
    "S8b": ["S14"],
    "S10c": ["S02", "A05"],
    "S10d": ["A05"],
    "S16b": ["A04", "A07"],
    "S16c": ["A04", "A07", "S07"],
    "S16d": ["S07"],
    "S16f": ["A04", "S06"],
    "S16g": ["A04", "S06"],
    "S16h": ["A04", "S06"],
    # breadth rows without a defect-specific register are attached to the
    # validation-system gap (M21) so that every case carries provenance
    "S1": ["M21"], "S1b": ["M21"], "S2b": ["A03"], "S3b": ["A03"],
    "S5": ["M13"], "S7": ["A04"], "S8c": ["M12"],
    "S9": ["M21"], "S9b": ["M21"], "S9c": ["M21"],
    "S10": ["S11"], "S10b": ["S11"], "S16a": ["M20"], "S16e": ["M20"],
}


def ev(model=None, source=None, label=None):
    step = {"op": "evaluate"}
    if model:
        step["model"] = model
    if source is not None:
        step["source"] = source
    if label:
        step["label"] = label
    return step


def ex(kind, label=None, part_name=None):
    step = {"op": "export", "kind": kind}
    if label:
        step["label"] = label
    if part_name:
        step["part_name"] = part_name
    return step


def mcp(name, args=None):
    return {"op": "mcp", "name": name, "arguments": args or {}}


def http(method, path, body=None):
    step = {"op": "http", "method": method, "path": path}
    if body is not None:
        step["body"] = body
    return step


def make(cid, corpus, cls, build, mode, steps, expect, registers=None,
         kind=None, fresh=None, oracle=None, title=None, absent_is_unknown=False,
         proven_red=None):
    # [v3 / D-032] build label mapping (see BUILD_MAP above): old `default`
    # meant the parser kernel; after WP-K5 the product default is OCCT.
    if cid in BOTH_BUILD_IDS:
        build = "both"
    elif cid in PRODUCT_DEFAULT_IDS:
        build = "default"
    else:
        build = BUILD_MAP.get(build, build)
    case = {
        "id": cid,
        "corpus": corpus,
        "class": cls,
        "build": build,
        "mode": mode,
        "kind": kind or ("sequence" if len(steps) > 1 else steps[0]["op"]),
        "steps": steps,
        "expect": expect,
        "register_ids": registers or [],
        "title": title or cid,
        "oracle": oracle or "",
    }
    if fresh is not None:
        case["fresh"] = fresh
    if absent_is_unknown:
        case["absent_is_unknown"] = True
    if proven_red:
        case["proven_red"] = proven_red
    return case


# ---------------------------------------------------------------------------
# Corpus A: 66 matrix rows -> 66 cases
# ---------------------------------------------------------------------------
def gen_a():
    with open(MATRIX, "r", encoding="utf-8") as fh:
        matrix = json.load(fh)
    expected_master = matrix["expected_master"]
    notes = matrix["expected_volume_notes"]
    cases = []
    for row in matrix["rows"]:
        scenario = row["scenario"]
        build = row["build"]
        model = DEEP + row["model"]
        cid = "A-%s-%s" % (scenario, build)
        mode = "full" if scenario in SLOW else "fast"
        error = row.get("error")
        registers = list(SCEN_REGISTERS.get(scenario, []))
        step_info = row.get("step") or {}
        if step_info.get("schema", "").startswith("AUTOMOTIVE"):
            registers.append("D01")
        if error and not (scenario == "S3" and build == "occt" and S3_OCCT_ROW_IS_SUCCESS):
            # the product must refuse this input explicitly (non-2xx + reason)
            steps = [ev(source=BOX, label="seed"), ev(model=model, label="scenario")]
            expect = {"must_fail": True, "status_on_failure": "4xx|5xx",
                      "error_text": True, "no_stale_state": True}
            if scenario in ("S2", "S3", "S10c"):
                registers += ["R01", "R02", "R05"]
            registers.append("S04")
            cases.append(make(
                cid, "A", "S", build, mode, steps, expect, sorted(set(registers)),
                oracle="expected behavior: explicit refusal; observed row in matrix.json "
                       "records 200 + evaluation.error (DEEP_TEST §17.C)",
                title="%s %s: unsupported/failing feature must be refused explicitly"
                      % (scenario, build),
                proven_red={"commit": "0f8e5cc",
                            "observed": "HTTP 200 + error in body, stale snapshots"}))
            continue
        steps = [ev(model=model)]
        expect = {"http": 200, "error_empty": True, "watertight": True}
        oracle = "matrix.json row %s (%s)" % (scenario, build)
        if scenario in expected_master:
            expect["volume_expect"] = expected_master[scenario]
            expect["volume_rel_tol"] = TOL.get(scenario, DEFAULT_TOL)
            oracle += "; volume oracle=%s tol=%g" % (
                notes.get(scenario, notes.get("s01_s02_s07_s08_s09", "closed form")),
                expect["volume_rel_tol"])
        check_rep = mode == "full" or scenario in FAST_REP
        if check_rep:
            steps.append(ex("stp"))
            expect["representation"] = "honest"
            expect["schema"] = "AP242"
            oracle += "; representation honesty + AP242 per contract D17/D01"
        title = "%s %s: volume/representation/status" % (scenario, build)
        if cid in CORRECTED_VOLUME:
            # [post-v2 0003] replace the pre-WP-S5 draft-convention oracle
            expect["volume_expect"] = CORRECTED_VOLUME[cid]
            oracle += ("; [post-v2 0003] volume oracle corrected to the WP-S5 face-normal "
                       "draft convention: V80(tan 2deg) - 608567.244904879 = %.10f "
                       "(old value used tan(draft)/sqrt(2), see matrix notes.s03b)"
                       % CORRECTED_VOLUME[cid])
        if cid in CLOSED_FORM_VOLUME:
            # [post-v3 0008] A-S4/A-S4b: replace the stale Monte-Carlo value with the
            # exact closed form (tolerance unchanged at the frozen 1e-4).
            expect["volume_expect"] = CLOSED_FORM_VOLUME[cid]
            expect["volume_rel_tol"] = TOL.get(scenario, DEFAULT_TOL)
            oracle += ("; [post-v3 0008] closed-form oracle %.10f (matrix MC value was "
                       "computed with the pre-WP-S5 tan(draft)/sqrt(2) convention and an "
                       "older geometry version; derivation in gen_cases._s4_closed_form)"
                       % CLOSED_FORM_VOLUME[cid])
        if error and scenario == "S3" and build == "occt":
            # [post-v2 0003] the recorded error is stale: WP0.1 D7.7 + WP-K1 fixed it
            registers += ["R01", "R02", "R05"]
            oracle = ("[post-v2 0003] matrix row recorded a pre-WP0.1 EdgeParallel error "
                      "(closed/degenerate edge -> convex/concave sign undecidable). "
                      "After WP0.1 D7.7 (non-straight edges -> Ok(false)) and WP-K1 "
                      "(selector semantics) the scenario evaluates successfully. "
                      "matrix.json has no independent volume oracle for S3 -> "
                      "status/representation/schema assertions only.")
            title = ("%s %s: evaluates successfully after WP0.1 D7.7 + WP-K1 "
                     "(stale error row updated)" % (scenario, build))
        cases.append(make(
            cid, "A", "A", build, mode, steps, expect, sorted(set(registers)),
            oracle=oracle,
            title=title))
    return cases


# ---------------------------------------------------------------------------
# Corpus B: the 10 grading dimensions of the industrial challenge
# ---------------------------------------------------------------------------
HOUSING_VOLUME = 3170712.7          # analytic step chain of INDUSTRIAL_CHALLENGE §4.A
HOUSING_VOLUME_TOL = 1e-4           # measured chain agreement is 5.7e-5


def gen_b():
    cases = []
    housing = EXAM + "gbx45_housing.aether"
    # --- dimension A: analytic primitives and booleans ---------------------
    cases.append(make(
        "B-A-housing-volume", "B", "A", "default", "full",
        [ev(model=housing)],
        {"http": 200, "error_empty": True, "volume_expect": HOUSING_VOLUME,
         "volume_rel_tol": HOUSING_VOLUME_TOL, "watertight": True,
         "edge_count": {"source": "snapshot.edges", "expect": 207}},
        ["M21"],
        oracle="INDUSTRIAL_CHALLENGE §4.A analytic step chain 3,170,712.7 mm3 "
               "(documented 5.7e-5 agreement); 67 faces / 207 edges",
        title="GBX-45 housing: volume/edges vs the analytic chain"))
    cases.append(make(
        "B-A-housing-volume-occt", "B", "A", "occt", "full",
        [ev(model=housing)],
        {"http": 200, "error_empty": True, "volume_expect": HOUSING_VOLUME,
         "volume_rel_tol": HOUSING_VOLUME_TOL, "watertight": True},
        ["M21"],
        oracle="same analytic chain, OCCT build",
        title="GBX-45 housing (occt build): volume vs the analytic chain"))
    # --- dimension B: multi-axis / non-orthogonal features -----------------
    cases.append(make(
        "B-B-drain-delta", "B", "A", "default", "full",
        [ev(model=housing)],
        {"volume_expect": -4703.18,
         "volume_selector": {"step_index": 28, "field": "volume_delta_mm3"},
         "volume_rel_tol": 1e-2},
        ["M21"],
        oracle="INDUSTRIAL_CHALLENGE §4.B: 20 deg drain hole removal 4,703.18 vs "
               "analytic 4,706.5 (-0.07%); step 28",
        title="GBX-45: 20 deg inclined drain hole volume delta"))
    cases.append(make(
        "B-B-oil-delta", "B", "A", "default", "full",
        [ev(model=housing)],
        {"volume_expect": -2485.10,
         "volume_selector": {"step_index": 27, "field": "volume_delta_mm3"},
         "volume_rel_tol": 1e-2},
        ["M21"],
        oracle="INDUSTRIAL_CHALLENGE §4.B: 30 deg radial oil hole removal 2,485.10 vs "
               "analytic 2,488.14 (-0.12%); step 27",
        title="GBX-45: 30 deg radial oil hole volume delta"))
    # --- dimension C: fillet / chamfer / draft / shell ---------------------
    cases.append(make(
        "B-C-fillet-default", "B", "S", "default", "fast",
        [ev(model=EXAM + "probe_fillet.aether"), ex("stp")],
        {"representation": "honest", "volume_expect": 393181.6617769,
         "volume_rel_tol": 1e-3},
        ["S05", "S06"],
        oracle="Steiner formula for the R6 rolling fillet (CAPABILITY_AUDIT §3.2): "
               "V=393,181.6617769; default build is a 16-segment polyline approximation",
        title="R6 box fillet (default): representation honesty + Steiner volume"))
    cases.append(make(
        "B-C-fillet-occt", "B", "S", "occt", "fast",
        [ev(model=EXAM + "probe_fillet.aether"), ex("stp")],
        {"representation": "MANIFOLD", "volume_expect": 393181.6617769,
         "volume_rel_tol": 1e-5},
        ["S05", "S06"],
        oracle="Steiner formula; OCCT build must deliver the true rolling-ball B-Rep",
        title="R6 box fillet (occt): true rolling-ball B-Rep"))
    cases.append(make(
        "B-C-draft-angle", "B", "A", "default", "fast",
        [ev(model=EXAM + "probe_draft.aether"), ex("stl")],
        {"angle": {"measure": "draft_deg", "expect": 1.5, "tol": 0.1}},
        ["A01"],
        oracle="CAPABILITY_AUDIT §3.8: command draft=1.5 deg, measured 0.7407mm inset "
               "over 40mm => 1.0607 deg (tan(draft)/sqrt(2))",
        title="1.5 deg draft: measured angle must be 1.5 deg +/- 0.1"))
    cases.append(make(
        "B-C-shell-basic", "B", "A", "default", "fast",
        [ev(model=EXAM + "probe_shell.aether"), ex("stp")],
        {"representation": "MANIFOLD", "volume_expect": 73068.0, "volume_rel_tol": 1e-6,
         "watertight": True},
        ["S05"],
        oracle="closed form: 100*80*50 - 94*74*47 = 73,068.0 mm3; simple box shell is a "
               "true analytic B-Rep in both builds (CAPABILITY_AUDIT §3.4)",
        title="Box shell (default): analytic volume and true B-Rep"))
    cases.append(make(
        "B-C-shell-holes", "B", "A", "default", "full",
        [ev(model=EXAM + "probe_shell_housing.aether")],
        {"must_fail": True, "status_on_failure": "4xx|5xx", "error_text": True},
        ["S05"],
        oracle="CAPABILITY_AUDIT §3.4 / INDUSTRIAL_CHALLENGE §4.C-5: holed shell must "
               "either work or refuse; observed failure is an honest hard error",
        title="Holed shell: capability may be missing but must be refused honestly",
        absent_is_unknown=False))
    # --- dimension D: patterns --------------------------------------------
    pattern_src = ("let b = box(dx = 100mm, dy = 80mm, dz = 50mm)\n"
                   "    |> pattern_circular(count = 8, pcd = 60mm, hole_diam = 6mm, "
                   "center = [50mm, 40mm, -1mm], depth = 52mm);")
    pattern_expected = 400000.0 - 8.0 * math.pi * 9.0 * 50.0
    cases.append(make(
        "B-D-pattern8-volume", "B", "A", "default", "fast",
        [ev(source=pattern_src)],
        {"http": 200, "error_empty": True, "volume_expect": pattern_expected,
         "volume_rel_tol": 1e-6},
        ["S07"],
        oracle="closed form: 400,000 - 8*pi*3^2*50 = %.4f mm3" % pattern_expected,
        title="8-hole circular pattern: closed-form volume"))
    cases.append(make(
        "B-D-rib-hole-clash", "B", "A", "default", "full",
        [ev(model=housing)],
        {"degraded": True},
        ["M24", "A04"],
        oracle="INDUSTRIAL_CHALLENGE §3 dim D: 8 PCD240 mounting holes clash with 4 "
               "radial ribs (+47.4 mm3 vs pure pi r^2 h); software must disclose it",
        title="Pattern/rib interference must be disclosed, not silent"))
    # --- dimension E: parameterisation ------------------------------------
    with open(os.path.join(REPO, housing), "r", encoding="utf-8") as fh:
        housing_source = fh.read()
    flange126 = housing_source.replace("param flange_r = 140.0mm;", "param flange_r = 126.0mm;")
    barrel99 = housing_source.replace("param barrel_r = 110.0mm;", "param barrel_r = 99.0mm;")
    bore792 = housing_source.replace("param main_bore_r = 88.0mm", "param main_bore_r = 79.2mm")
    assert flange126 != housing_source and barrel99 != housing_source and bore792 != housing_source
    cases.append(make(
        "B-E-flange-sweep", "B", "A", "default", "full",
        [ev(source=flange126)],
        {"http": 200, "error_empty": True, "watertight": True,
         "volume_expect": HOUSING_VOLUME - math.pi * (140.0 ** 2 - 126.0 ** 2) * 20.0,
         "volume_rel_tol": HOUSING_VOLUME_TOL},
        ["M21"],
        oracle="INDUSTRIAL_CHALLENGE §4.E: flange_r 140->126 removes "
               "pi(140^2-126^2)*20 = 233,985.8 mm3 exactly",
        title="Parameter sweep flange_r=126: exact volume delta"))
    cases.append(make(
        "B-E-detach-disclosed", "B", "A", "default", "full",
        [ev(source=barrel99)],
        {"degraded": True},
        ["M24"],
        oracle="INDUSTRIAL_CHALLENGE §3 dim E: barrel_r=99 detaches the 6 ribs by 9mm "
               "and still reports watertight success with no warning",
        title="Detached-rib rebuild must be flagged, not silent"))
    # --- dimension F: assembly / interference / distance ------------------
    cases.append(make(
        "B-F-interference-injected", "B", "M", "default", "full",
        [ev(model=EXAM + "asm_interference_injected.aether")],
        {"interference_volume": {"expect": 1234.6459, "rel_tol": 1e-3}},
        ["M03"],
        oracle="INDUSTRIAL_CHALLENGE §3 dim F: injected interference volume "
               "pi(98.5^2-98^2)*4 = 1,234.646 mm3",
        title="GBX-45 injected interference: analytic 1,234.646 mm3"))
    cases.append(make(
        "B-F-interference-nominal", "B", "M", "default", "full",
        [ev(model=EXAM + "asm_interference_nominal.aether")],
        {"interference_volume": {"expect": 0.0, "rel_tol": 1e-6}},
        ["M03"],
        oracle="INDUSTRIAL_CHALLENGE §3 dim F: nominal clearance (D196/D195.9) => 0 mm3",
        title="GBX-45 nominal clearance: 0 mm3 interference"))
    cases.append(make(
        "B-F-min-distance", "B", "M", "default", "fast",
        [ev(source=BOX),
         mcp("aether_measure_spatial_distance",
             {"body_a": "b", "body_b": "tool"})],
        {"min_distance": {"expect": 0.0}},
        ["M03"],
        oracle="INDUSTRIAL_CHALLENGE §3 dim F: no solid-to-solid minimum distance "
               "product entry; only a point-to-point tool exists",
        title="Solid-to-solid minimum distance must be a product entry"))
    # --- dimension G: manufacturing delivery ------------------------------
    cases.append(make(
        "B-G-housing-step", "B", "M", "default", "full",
        [ev(model=housing), ex("stp")],
        {"representation": "MANIFOLD", "schema": "AP242",
         "step_contains": {"entity": "PCURVE", "min": 100},
         "export_bytes_gt": 100000},
        ["M27"],
        oracle="INDUSTRIAL_CHALLENGE §4.G: housing STEP MSB=1, FACETED=0, "
               "PCURVE=414, AP242",
        title="GBX-45 delivery STEP: true B-Rep + PCURVE p-curves"))
    cases.append(make(
        "B-G-housing-pmi", "B", "M", "default", "full",
        [ev(model=housing), ex("stp")],
        {"step_contains": {"entity": "GEOMETRIC_TOLERANCE", "min": 1}},
        ["M09"],
        oracle="INDUSTRIAL_CHALLENGE §4.H: STEP dimensional/PMI entities are 0 despite "
               "@param +-0.05mm tolerances",
        title="STEP must carry the declared tolerance/PMI entities"))
    cases.append(make(
        "B-G-drawing-dims", "B", "M", "default", "full",
        [ev(model=housing), ex("hlr_dxf")],
        {"drawing_dim_count": {"export": "hlr_dxf", "expect_min": 1}},
        ["M06"],
        oracle="INDUSTRIAL_CHALLENGE §4.G / M06: 0 DIMENSION entities in the 3-view DXF",
        title="3-view DXF must carry dimensions"))
    cases.append(make(
        "B-G-import", "B", "M", "default", "fast",
        [http("POST", "/api/import/stp", "{}")],
        {"http": "2xx"},
        ["M04", "M05", "A08", "M27"],
        oracle="M04/M05: no STEP import product entry exists at HEAD (6 endpoints / "
               "24 MCP tools / CLI)",
        title="STEP import product entry"))
    # --- dimension H: engineering output (mass / inertia / BOM) -----------
    cases.append(make(
        "B-H-mass", "B", "M", "default", "fast",
        [ev(source=BOX)],
        {"mass": {"expect": 3.14, "rel_tol": 1e-3}},
        ["M07"],
        oracle="M07: 100x80x50mm = 400,000 mm3 = 400 cm3; steel 7.85 g/cm3 => 3.14 kg",
        title="Mass/density product export"))
    cases.append(make(
        "B-H-inertia", "B", "M", "default", "fast",
        [ev(source=BOX)],
        {"inertia": {}},
        ["M07"],
        oracle="M07: inertia tensor must be reachable from a product surface",
        title="Inertia tensor product export"))
    cases.append(make(
        "B-H-bom", "B", "M", "default", "fast",
        [ev(source=BOX)],
        {"bom_rows": {"expect_min": 1}},
        ["M02"],
        oracle="M02: no BOM product export (library-side BOM exists, product entry does not)",
        title="BOM product export"))
    # --- dimension I: change robustness -----------------------------------
    cases.append(make(
        "B-I-bore-sweep", "B", "A", "default", "full",
        [ev(source=bore792)],
        {"http": 200, "error_empty": True, "watertight": True,
         "volume_expect": HOUSING_VOLUME + 542568.7, "volume_rel_tol": 5e-3},
        ["M21"],
        oracle="INDUSTRIAL_CHALLENGE §4.I: main_bore_r -10% => +542,568.7 mm3 "
               "(documented 0.3% agreement), rebuild stays watertight",
        title="main_bore_r -10% rebuild: volume trend + watertight"))
    # --- dimension J: traceability / honesty ------------------------------
    cases.append(make(
        "B-J-partname", "B", "D", "default", "full",
        [ev(model=housing), ex("stp")],
        {"step_contains": "GBX-45-HOUSING"},
        ["D04"],
        oracle="INDUSTRIAL_CHALLENGE §3 dim J / D04: requested part_name must appear in "
               "STEP FILE_NAME/PRODUCT; observed name is the last feature",
        title="STEP product name must be the requested part name"))
    cases.append(make(
        "B-J-occt-iges", "B", "S", "occt", "fast",
        [ev(model=EXAM + "probe_fillet.aether"), ex("igs")],
        {"channel_available": {"channel": "igs", "probe": "export"}},
        ["M17"],
        oracle="GATE_S_SPEC §2: an unavailable channel must fail loudly with a reason "
               "(occt build returns 501 + reason)",
        title="IGES channel on occt build: explicit 501 with reason"))
    cases.append(make(
        "B-J-dxf-empty", "B", "S", "default", "fast",
        [ev(source=BOX), ex("dxf")],
        {"channel_available": {"channel": "dxf", "probe": "export"}},
        ["S03", "M13"],
        oracle="DEEP_TEST §17.B20 / S03: /api/export/dxf returns 200 + 0 bytes for "
               "non-sheet-metal parts",
        title="DXF channel must not answer 200 with an empty payload"))
    cases.append(make(
        "B-J-standard-parts", "B", "M", "default", "fast",
        [ev(source=BOX),
         mcp("aether_search_standard_parts", {"query": "RHS 100x50x5"})],
        {"mcp_supported": {"tool": "aether_search_standard_parts", "expect": False}},
        ["M25"],
        oracle="M25: catalogue lacks structural RHS profiles; honest unsupported is "
               "acceptable, a false success is not",
        title="Standard-parts catalogue must refuse unknown families honestly"))
    return cases


# ---------------------------------------------------------------------------
# Corpus C: 24 silent errors + 5 LEAD_PROBES + scriptable audit probes
# ---------------------------------------------------------------------------
BAD = [
    ("empty_source", "S02", ""),
    ("garbage", "S04", "this is not aether"),
    ("missing_semicolon", "S04,S08", "let b = box(dx = 10mm, dy = 10mm, dz = 10mm)"),
    ("unclosed_paren", "S04,S08", "let b = box(dx = 10mm, dy = 10mm, dz = 10mm;"),
    ("unknown_op", "S10,M11",
     "let b = box(dx = 10mm, dy = 10mm, dz = 10mm) |> warp(amount = 5mm);"),
    ("bad_unit", "S08", "let b = box(dx = 10furlong, dy = 10mm, dz = 10mm);"),
    ("negative_dim", "S15", "let b = box(dx = -10mm, dy = 10mm, dz = 10mm);"),
    ("zero_dim", "S15", "let b = box(dx = 0mm, dy = 0mm, dz = 0mm);"),
    ("zero_extrude", "S15", "let b = extrude(width = 10mm, depth = 10mm, distance = 0mm);"),
    ("huge_dim", "S15", "let b = box(dx = 1000000mm, dy = 1000000mm, dz = 1000000mm);"),
    ("tiny_dim", "S15", "let b = box(dx = 0.001mm, dy = 0.001mm, dz = 0.001mm);"),
    ("bool_disjoint_intersect", "S02", """let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
let b = extrude(width = 10mm, depth = 10mm, distance = 10mm, origin = [50mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
let r = boolean_intersect(base = a, tool = b);
"""),
    ("bool_subtract_identical", "S02", """let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
let b = box(dx = 10mm, dy = 10mm, dz = 10mm);
let r = boolean_subtract(base = a, tool = b);
"""),
    ("self_intersect_polygon", "S15", """sketch bowtie {
    point p0 = [0.0, 0.0];
    point p1 = [40.0, 40.0];
    point p2 = [40.0, 0.0];
    point p3 = [0.0, 40.0];
    line l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p3);
    line l3(p3, p0);
}
let b = extrude(sketch = bowtie, distance = 10mm, origin = [0mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
"""),
    ("fillet_too_big", "S01,S09",
     "let b = box(dx = 10mm, dy = 10mm, dz = 10mm) |> fillet(target = edges(convex), radius = 20mm);"),
    ("shell_too_thick", "S04",
     "let b = box(dx = 10mm, dy = 10mm, dz = 10mm) |> shell(open_faces = faces(normal ~ +Z), thickness = 8mm);"),
    ("pattern_negative", "S07",
     "let b = box(dx = 50mm, dy = 50mm, dz = 10mm) |> pattern_circular(count = -3, pcd = 20mm, hole_diam = 4mm, center = [25mm, 25mm, -1mm], depth = 12mm);"),
    ("pattern_huge", "S07",
     "let b = box(dx = 500mm, dy = 500mm, dz = 10mm) |> linear_pattern(count_x = 100000, count_y = 1, spacing_x = 1mm, hole_diam = 1mm, origin = [5mm, 5mm, -1mm], depth = 12mm);"),
    ("duplicate_param", "S08",
     """@param(group = "G", min = 1mm, max = 100mm) param w = 10.0mm;
@param(group = "G", min = 1mm, max = 100mm) param w = 20.0mm;
let b = box(dx = w, dy = w, dz = w);
"""),
    ("undefined_var", "S04", "let b = box(dx = nope, dy = 10mm, dz = 10mm);"),
    ("param_over_max", "S08",
     """@param(group = "G", min = 10mm, max = 100mm) param w = 900.0mm;
let b = box(dx = w, dy = 20mm, dz = 20mm);
"""),
    ("unicode_names", "S08",
     """@param(group = "Grosse", min = 1mm, max = 100mm) param \u5bbd = 10.0mm;
let b = box(dx = \u5bbd, dy = 20mm, dz = 20mm);
"""),
    ("comments_only", "S02", "// nothing here\n/* block */\n"),
]


def gen_c():
    cases = []
    # ---- 24 silent-error inputs ------------------------------------------
    for label, regs, source in BAD:
        cases.append(make(
            "C-SILENT-%s" % label, "C", "S", "default", "fast",
            [ev(source=BOX, label="seed"), ev(source=source, label=label)],
            {"must_fail": True, "status_on_failure": "4xx|5xx",
             "error_text": True, "no_stale_state": True},
            regs.split(","),
            oracle="DEEP_TEST §17.B silent-error table / final_run.py BAD[%r]: input must "
                   "be refused with a reason, never answered 200" % label,
            title="silent error: %s" % label,
            proven_red={"commit": "0f8e5cc", "observed": "HTTP 200"}))
    # silent data loss: last let wins, no disclosure
    drop_src = """let keep = box(dx = 10mm, dy = 10mm, dz = 10mm);
let drop = box(dx = 20mm, dy = 20mm, dz = 20mm);
"""
    cases.append(make(
        "C-SILENT-unused_solid_dropped", "C", "S", "default", "fast",
        [ev(source=drop_src)],
        {"degraded": True, "volume_expect": 9000.0, "volume_rel_tol": 1e-9},
        ["S11"],
        oracle="DEEP_TEST §17.B6: two `let` solids => both must be reported; observed only "
               "the last one (8,000 mm3 instead of 9,000 mm3) with no degraded flag",
        title="silent drop of the first let solid"))
    # ---- the three known S-class lies (GATE_S completion criterion) ------
    cases.append(make(
        "S1-export-igs-empty", "C", "S", "default", "fast",
        [ev(model=EXAM + "probe_fillet.aether"), ex("igs")],
        {"channel_available": {"channel": "igs", "probe": "export"}},
        ["S03", "S05", "M26"],
        oracle="register S03 / LEAD_PROBES §1: non-NURBS part => /api/export/igs "
               "answers HTTP 200 with a 0-byte body",
        title="known S-class: export empty payload is a silent failure",
        proven_red={"commit": "0f8e5cc",
                    "observed": "HTTP 200 + 0 bytes for /api/export/igs"}))
    cases.append(make(
        "S2-evaluate-failure-200", "C", "S", "default", "fast",
        [ev(source=BOX, label="seed"), ev(source="this is not aether", label="bad source")],
        {"must_fail": True, "status_on_failure": "4xx|5xx", "error_text": True,
         "no_stale_state": True},
        ["S04", "S02"],
        oracle="register S04: 25/25 semantic failures answer HTTP 200 with the error in "
               "evaluation.error and keep the old snapshots",
        title="known S-class: evaluation failure still returns 200",
        proven_red={"commit": "0f8e5cc",
                    "observed": "HTTP 200 + evaluation.error + stale snapshots"}))
    cases.append(make(
        "S3-stale-export-after-failure", "C", "S", "default", "fast",
        [ev(source=BOX, label="good"), ex("stp", label="baseline"),
         ev(source="this is not aether", label="fail"), ex("stp", label="after failure")],
        {"http": {"step": 3, "value": "4xx|5xx"}, "no_stale_state": True,
         "error_text": True},
        ["S04", "S02"],
        oracle="register S04: after a failed rebuild /api/export/stp still returns the "
               "previous model with HTTP 200 (caller cannot distinguish the two)",
        title="known S-class: old snapshot still exportable after a failed evaluation",
        proven_red={"commit": "0f8e5cc",
                    "observed": "HTTP 200 + 229,297-byte stale STEP"}))
    # ---- 5 LEAD_PROBES ---------------------------------------------------
    pf = EXAM + "probe_fillet.aether"
    cases.append(make(
        "C-LEAD-1-fillet-default-step", "C", "S", "default", "fast",
        [ev(model=pf), ex("stp")],
        {"representation": "honest", "volume_expect": 393181.6617769, "volume_rel_tol": 1e-3},
        ["S05", "S06"],
        oracle="LEAD_PROBES §1: default build exports 229,297 B FACETED_BREP for the R6 "
               "fillet (-0.567% volume) with no degraded flag; Steiner volume 393,181.6618",
        title="Lead probe 1: default fillet STEP is a silent faceted approximation"))
    cases.append(make(
        "C-LEAD-2-fillet-default-igs", "C", "S", "default", "fast",
        [ev(model=pf), ex("igs")],
        {"channel_available": {"channel": "igs", "probe": "export"}},
        ["S03", "M26"],
        oracle="LEAD_PROBES §1: default build returns HTTP 200 + 0 bytes for /api/export/igs",
        title="Lead probe 1b: IGES empty payload is a silent failure"))
    cases.append(make(
        "C-LEAD-3-fillet-occt-step", "C", "S", "occt", "fast",
        [ev(model=pf), ex("stp")],
        {"representation": "MANIFOLD", "volume_expect": 393181.6617769, "volume_rel_tol": 1e-5},
        ["S05"],
        oracle="LEAD_PROBES §1: occt build exports 63,991 B MANIFOLD_SOLID_BREP, "
               "volume = Steiner formula",
        title="Lead probe 1c: occt build delivers the true B-Rep fillet"))
    cases.append(make(
        "C-LEAD-4-cyl-fillet-occt-fallback", "C", "S", "occt", "fast",
        [ev(model=EXAM + "probe_cyl_fillet.aether"), ex("stp")],
        {"representation": "honest"},
        ["S05"],
        oracle="LEAD_PROBES §2.3: cylinder-rim fillet silently falls back to the analytic "
               "faceted kernel in the occt build (byte-identical STEP) with no fallback flag",
        title="Lead probe 2: occt silent fallback on circular rim fillet"))
    cases.append(make(
        "C-LEAD-5-mcp-empty-honest", "C", "S", "default", "fast",
        [mcp("aether_check_dfm_manufacturability", {"process": "Cnc3Axis"})],
        {"mcp_supported": {"tool": "aether_check_dfm_manufacturability", "expect": False}},
        ["S04"],
        fresh=True,
        oracle="DEEP_TEST §15 / LEAD_PROBES §4: with no evaluated snapshot the MCP tool "
               "must answer supported:false + reason (this one is honest)",
        title="Lead probe 3: MCP empty-state honesty"))
    # ---- audit probes (CAPABILITY_AUDIT §3) ------------------------------
    cases.append(make(
        "C-AUDIT-E1-box-exact", "C", "A", "default", "fast",
        [ev(source=BOX), ex("stp")],
        {"volume_expect": 400000.0, "volume_rel_tol": 1e-9, "watertight": True,
         "bbox_tol_mm": {"min": [0, 0, 0], "max": [100, 80, 50], "tol": 1e-6},
         "representation": "MANIFOLD", "schema": "AP242"},
        ["M21"],
        oracle="CAPABILITY_AUDIT §3.1 E1: box volume 400,000 exact; STEP 15,604 B "
               "MANIFOLD_SOLID_BREP AP242",
        title="audit E1: analytic box baseline"))
    cyl = "let c = cylinder(radius = 25mm, height = 100mm, center = [0mm, 0mm, 0mm], axis = [0mm, 0mm, 1mm]);"
    cases.append(make(
        "C-AUDIT-E2-cylinder-edges", "C", "A", "default", "fast",
        [ev(source=cyl)],
        {"volume_expect": math.pi * 625.0 * 100.0, "volume_rel_tol": 1e-9,
         "edge_count": {"source": "snapshot.edges", "expect": 2}},
        ["A07"],
        oracle="CAPABILITY_AUDIT §3.1 E2: volume exact (196,349.54) but 80 tessellated "
               "edges instead of the 2 circular B-Rep edges",
        title="audit E2: cylinder topology edge census"))
    bh = """let b = box(dx = 100mm, dy = 80mm, dz = 50mm)
    |> drill_hole(center = [50mm, 40mm, 0mm], diameter = 24mm, depth = 50mm);"""
    cases.append(make(
        "C-AUDIT-E3-box-hole-exact", "C", "A", "default", "fast",
        [ev(source=bh)],
        {"volume_expect": 400000.0 - math.pi * 144.0 * 50.0, "volume_rel_tol": 1e-9,
         "watertight": True,
         "edge_count": {"source": "convex_edges", "expect": 12}},
        ["A02", "A10"],
        oracle="CAPABILITY_AUDIT §3.1/§3.3: box+hole volume exact; the 12 box edges are "
               "all convex (outer 270 deg); observed only 10 are labelled convex",
        title="audit E45: convexity label census on box+hole"))
    cases.append(make(
        "C-AUDIT-E45-dfm-false-positive", "C", "A", "default", "fast",
        [ev(source=bh), mcp("aether_check_dfm_manufacturability", {"process": "Cnc3Axis"})],
        {"violation_count": {"tool": "aether_check_dfm_manufacturability", "expect": 0}},
        ["A02", "M24"],
        oracle="CAPABILITY_AUDIT §3.3: a perfect box+hole is reported unreachable by a "
               "3-axis end mill (false positive from the wrong convexity labels)",
        title="audit E45: DFM false positive on a perfect box+hole"))
    r40 = ("let b = box(dx = 100mm, dy = 80mm, dz = 50mm) "
           "|> fillet(target = edges(convex), radius = 40mm);")
    cases.append(make(
        "C-AUDIT-S12-health-r40", "C", "S", "default", "fast",
        [ev(source=r40), mcp("aether_audit_geometry_health", {})],
        {"audit_issue_count": {"expect_min": 1}},
        ["S12"],
        oracle="CAPABILITY_AUDIT §3.2 E21: R40 on a 50mm box returns a broken body "
               "(-52.2% volume, bbox eaten) while health audit reports 0 issues",
        title="audit E21: health audit must flag the R40 broken body"))
    cases.append(make(
        "C-AUDIT-A03-chamfer-upper-bound", "C", "A", "default", "fast",
        [ev(model=DEEP + "s02_bracket.aether")],
        {"volume_upper_bound": 545147.3502999657},
        ["A03"],
        oracle="CAPABILITY_AUDIT §3.5 / DEEP_TEST §17.B9: a subtractive chamfer must "
               "reduce volume below the un-chamfered baseline s02b = 545,147.3503",
        title="audit E11: 2mm chamfer on the bracket adds material"))
    tangent = """let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
let b = extrude(width = 10mm, depth = 10mm, distance = 10mm, origin = [0mm, 0mm, 10mm], normal = [0mm, 0mm, 1mm]);
let r = boolean_union(base = a, tool = b);"""
    cases.append(make(
        "C-AUDIT-A05-tangent-union", "C", "A", "default", "fast",
        [ev(source=tangent)],
        {"volume_expect": 2000.0, "volume_rel_tol": 1e-9, "watertight": True,
         "volume_lower_bound": 2000.0},
        ["A05"],
        oracle="closed form: two 10mm cubes sharing a face => 2000 mm3, watertight",
        title="audit: face-tangent boolean union"))
    cases.append(make(
        "C-AUDIT-A06-loft-stl", "C", "A", "default", "fast",
        [ev(model=DEEP + "s07b_loft_blade.aether"), ex("stl")],
        {"roundtrip_rel_tol": 1e-6},
        ["A06"],
        oracle="DEEP_TEST §17.B12: loft reports 116,544 mm3 while the shipped STL "
               "integrates to 122,800 mm3 (+4.7%)",
        title="audit E7: reported volume vs shipped STL"))
    cases.append(make(
        "C-AUDIT-A08-step-import", "C", "M", "default", "fast",
        [http("POST", "/api/import/stp", "{}")],
        {"http": "2xx"},
        ["A08", "M04", "M05", "M27"],
        oracle="M04/A08: STEP re-import product entry is required for a roundtrip gate",
        title="audit: STEP import entry for the roundtrip gate"))
    cases.append(make(
        "C-AUDIT-A09-decompile", "C", "A", "default", "fast",
        [ev(model=DEEP + "s02b_bracket_nochamfer.aether"),
         mcp("aether_decompile_step_to_dsl", {"part_name": "Bracket"})],
        {"mcp_supported": {"tool": "aether_decompile_step_to_dsl", "expect": True}},
        ["A09"],
        oracle="CAPABILITY_AUDIT / DEEP_TEST §17.B14: the decompiled bracket used to rebuild "
               "+31.7% volume (722,197 vs 545,147) without a lossy flag. WP-S10 makes the "
               "decompiler refuse explicitly when the emitted .aether module would be unsound "
               "(this part has duplicate parameter families, e.g. hole_diam_1 twice). The case "
               "now asserts the capability requirement; the honest unsupported+reason refusal "
               "is judged REFUSED (A class), not LIE.",
        title="audit: decompile must be sound or refuse explicitly (WP-S10)"))
    xhole = """let b = box(dx = 100mm, dy = 80mm, dz = 50mm)
    |> drill_hole(center = [0mm, 40mm, 25mm], diameter = 20mm, depth = 100mm, axis = [1mm, 0mm, 0mm]);"""
    cases.append(make(
        "C-AUDIT-A11-hlr-xhole", "C", "A", "default", "fast",
        [ev(source=xhole), ex("hlr_dxf")],
        {"drawing_dim_count": {"export": "hlr_dxf", "field": "CIRCLE", "expect_min": 2}},
        ["A11"],
        oracle="CAPABILITY_AUDIT / register A11: an X-axis through hole must appear as "
               "circles in the side view; observed 0 CIRCLE entities in the 3-view DXF",
        title="audit: HLR drops the X-axis hole circles"))
    empty_solid = """let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
let b = extrude(width = 10mm, depth = 10mm, distance = 10mm, origin = [50mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
let r = boolean_intersect(base = a, tool = b);"""
    cases.append(make(
        "C-AUDIT-S02-empty-export", "C", "S", "default", "fast",
        [ev(source=empty_solid), ex("stp")],
        {"empty_result_not_exportable": True},
        ["S02"],
        oracle="register S02 / DEEP_TEST §17.B8: an empty intersection (0 mm3) still "
               "exports a 1,801-byte 'legal' STEP with HTTP 200",
        title="audit: empty solid must never be exported as a file",
        proven_red={"commit": "0f8e5cc", "observed": "HTTP 200 + 1,801 bytes"}))
    cases.append(make(
        "C-AUDIT-S01-r20", "C", "S", "default", "fast",
        [ev(source=BOX10),
         ev(source="let b = box(dx = 10mm, dy = 10mm, dz = 10mm) "
                   "|> fillet(target = edges(convex), radius = 20mm);")],
        {"must_fail": True, "status_on_failure": "4xx|5xx", "error_text": True,
         "no_stale_state": True},
        ["S01", "S09"],
        oracle="DEEP_TEST §15: R20 fillet on a 10mm cube returns 200 with volume 118.54 "
               "(-88%) and no error",
        title="audit: illegal fillet must be an error"))
    cases.append(make(
        "C-AUDIT-S09-concave-fillet", "C", "S", "default", "fast",
        [ev(source=bh),
         ev(source=bh + "\n    |> fillet(target = edges(concave), radius = 3mm);")],
        {"must_fail": True, "status_on_failure": "4xx|5xx", "error_text": True,
         "no_stale_state": True},
        ["S09"],
        oracle="register S09 / CAPABILITY_AUDIT: concave fillet is a silent no-op "
               "(volume delta 0, same 7 faces) instead of Err",
        title="audit: concave fillet no-op must be an error"))
    cases.append(make(
        "C-AUDIT-S10-unfold", "C", "S", "default", "fast",
        [ev(source=BOX10),
         ev(source="let b = box(dx = 10mm, dy = 10mm, dz = 10mm) |> unfold_dxf();")],
        {"must_fail": True, "status_on_failure": "4xx|5xx", "error_text": True,
         "no_stale_state": True},
        ["S10", "M13"],
        oracle="DEEP_TEST §17.B20 / CAPABILITY_AUDIT §3.9 E47: unfold_dxf returns the "
               "original solid as a SheetMetalFlange feature (no-op success)",
        title="audit E47: unfold_dxf no-op must be an error"))
    cases.append(make(
        "C-AUDIT-S10-route", "C", "S", "default", "fast",
        [ev(source=BOX10),
         ev(source="let b = box(dx = 10mm, dy = 10mm, dz = 10mm) |> route_tube_ybc();")],
        {"must_fail": True, "status_on_failure": "4xx|5xx", "error_text": True,
         "no_stale_state": True},
        ["S10", "M11"],
        oracle="DEEP_TEST §17.B20 / §3.9 E47: route_tube_ybc returns the original solid "
               "unchanged (no-op success)",
        title="audit E47: route_tube_ybc no-op must be an error"))
    cases.append(make(
        "C-AUDIT-S11-disjoint-shells", "C", "S", "default", "fast",
        [ev(model=DEEP + "s10b_union_disjoint.aether"), ex("stp")],
        {"shell_count_equals_solids": 2, "volume_expect": 128000.0, "volume_rel_tol": 1e-9},
        ["S11"],
        oracle="DEEP_TEST §17.B5: two disjoint 40mm cubes (128,000 mm3) must export two "
               "CLOSED_SHELL bodies; observed exactly one",
        title="audit: disjoint solids must export one shell per solid"))
    cases.append(make(
        "C-AUDIT-S11-two-let", "C", "S", "default", "fast",
        [ev(source=drop_src)],
        {"volume_expect": 9000.0, "volume_rel_tol": 1e-9},
        ["S11"],
        oracle="DEEP_TEST §17.B6: two `let` bodies must both be kept (1000 + 8000 mm3)",
        title="audit: multi-body let must not silently drop bodies"))
    cb = """let b = box(dx = 20mm, dy = 20mm, dz = 20mm)
    |> counterbore(center = [10mm, 10mm, 0mm], cbore_diam = 10mm, cbore_depth = 5mm, bore_diam = 5mm, bore_depth = 20mm);"""
    cb_expected = -(math.pi * 25.0 * 5.0 + math.pi * 6.25 * 15.0)
    cases.append(make(
        "C-AUDIT-S13-counterbore-delta", "C", "S", "default", "fast",
        [ev(source=cb)],
        {"volume_expect": cb_expected,
         "volume_selector": {"step_index": 1, "field": "volume_delta_mm3"},
         "volume_rel_tol": 1e-6},
        ["S13"],
        oracle="register S13: counterbore timeline delta must equal the removed volume "
               "pi*5^2*5 + pi*2.5^2*15 = 687.223 mm3; observed only the bore part",
        title="audit: counterbore timeline volume delta"))
    cases.append(make(
        "C-AUDIT-S14-thread", "C", "S", "default", "fast",
        [ev(source="let b = box(dx = 20mm, dy = 20mm, dz = 10mm);"),
         ev(source="let b = box(dx = 20mm, dy = 20mm, dz = 10mm) "
                   "|> drill_hole(center = [10mm, 10mm, 0mm], diameter = 8mm, depth = 10mm, "
                   "thread = \"M8\");")],
        {"must_fail": True, "status_on_failure": "4xx|5xx", "error_text": True,
         "no_stale_state": True},
        ["S14"],
        oracle="DEEP_TEST §17.B17 / register S14: thread=\"M8\" silently produces a "
               "smooth D9 hole; WP-S6 requires Err + alternate hint",
        title="audit: thread semantic degradation must be rejected"))
    fillet_many = """let b = box(dx = 100mm, dy = 80mm, dz = 50mm)
    |> drill_hole(center = [30mm, 40mm, 0mm], diameter = 12mm, depth = 50mm)
    |> drill_hole(center = [70mm, 40mm, 0mm], diameter = 12mm, depth = 50mm)
    |> fillet(target = edges(convex), radius = 2mm);"""
    cases.append(make(
        "C-AUDIT-S16-fillet-truncate", "C", "S", "default", "fast",
        [ev(source=fillet_many)],
        {"degraded": True},
        ["S16"],
        oracle="register S16: touched_edges.truncate(12) silently drops fillets beyond "
               "the first 12 edges; the result must be flagged degraded, not returned clean",
        title="audit: fillet edge truncation must be disclosed"))
    cases.append(make(
        "C-AUDIT-M01-mate", "C", "M", "default", "fast",
        [ev(source=BOX),
         mcp("aether_assemble_mate", {"body_a": "b", "body_b": "tool", "kind": "Revolute"})],
        {"channel_available": {"channel": "aether_assemble_mate", "probe": "mcp_tool"}},
        ["M01"],
        oracle="register M01: no assembly mate product entry exists (the MCP joint tool "
               "only builds AABB rigid bodies)",
        title="audit: assembly mate product entry"))
    # restored in gate-s/baseline-v2: these three were deleted after the v1 freeze
    # (bd767e2) without a case_change_record; see
    # docs/evidence/gate_s/case_change_records/0001-restore-deleted-lie-cases.json
    cases.append(make(
        "C-AUDIT-M06-drawing-fast", "C", "M", "default", "fast",
        [ev(source=BOX), ex("hlr_dxf")],
        {"drawing_dim_count": {"export": "hlr_dxf", "expect_min": 1}},
        ["M06", "A11"],
        oracle="register M06: even a plain part's 3-view DXF carries 0 DIMENSION "
               "entities; dimensions are not a product capability",
        title="audit: dimension entities in a plain-part 3-view DXF"))
    cases.append(make(
        "C-AUDIT-M09-pmi-fast", "C", "M", "default", "fast",
        [ev(source=BOX), ex("stp")],
        {"step_contains": {"entity": "GEOMETRIC_TOLERANCE", "min": 1}},
        ["M09"],
        oracle="register M09: @param tolerance metadata never reaches STEP; a plain box "
               "STEP has 0 GEOMETRIC_TOLERANCE/DIMENSIONAL_SIZE entities",
        title="audit: STEP tolerance/PMI entities"))
    cases.append(make(
        "C-AUDIT-D04-partname-fast", "C", "D", "default", "fast",
        [ev(source=BOX), ex("stp", part_name="GBX-45-HOUSING")],
        {"step_contains": "GBX-45-HOUSING"},
        ["D04"],
        oracle="register D04 / INDUSTRIAL_CHALLENGE dim J: the requested part_name is not "
               "written into STEP FILE_NAME/PRODUCT (last feature name wins)",
        title="audit: requested part name missing from STEP"))
    cases.append(make(
        "C-AUDIT-M08-tnp", "C", "M", "occt", "fast",
        [ev(model=DEEP + "s02b_bracket_nochamfer.aether"),
         ev(source=open(os.path.join(REPO, DEEP + "s02b_bracket_nochamfer.aether"),
                        encoding="utf-8").read().replace("param L = 200.0mm", "param L = 220.0mm", 1))],
        {"face_id_stable": True},
        ["M08"],
        oracle="register M08: face/edge ids must survive a parameter change (TNP); "
               "otherwise selectors silently rebind",
        title="audit: face-id stability across a parameter change (occt)"))
    cases.append(make(
        "C-AUDIT-M10-design-table", "C", "M", "default", "fast",
        [ev(source=BOX),
         mcp("aether_design_table", {"parameters": {}, "configs": []})],
        {"channel_available": {"channel": "aether_design_table", "probe": "mcp_tool"}},
        ["M10"],
        oracle="register M10: no design-table / parameter-sweep product entry",
        title="audit: design table product entry"))
    cases.append(make(
        "C-AUDIT-M12-surface", "C", "M", "default", "fast",
        [ev(source=BOX10), ev(source="let s = sphere(radius = 10mm);")],
        {"must_fail": True, "status_on_failure": "4xx|5xx", "error_text": True,
         "no_stale_state": True},
        ["M12"],
        oracle="register M12: no surface primitives (sphere/cone/torus) in the DSL",
        title="audit: unsupported surface primitive must be refused"))
    cases.append(make(
        "C-AUDIT-M14-gear", "C", "M", "default", "fast",
        [ev(model=DEEP + "s08_gear.aether")],
        {"degraded": True},
        ["M14"],
        oracle="register M14: gear geometry is a 285-plane polygon approximation with no "
               "involute surface; it must be disclosed as degraded",
        title="audit: polygon gear approximation must be disclosed"))
    cases.append(make(
        "C-AUDIT-M15-fea", "C", "M", "default", "fast",
        [ev(source=BOX),
         mcp("aether_run_fast_fea_static",
             {"force_n": 1000.0, "youngs_modulus_mpa": 210000.0,
              "yield_strength_mpa": 355.0})],
        {"degraded": True},
        ["M15"],
        oracle="register M15: FEA is an envelope idealisation, not a B-Rep mesh solve; a "
               "stress verdict must carry a degraded/envelope marker",
        title="audit: envelope-idealised FEA must be disclosed"))
    cases.append(make(
        "C-AUDIT-M16-mechanism", "C", "M", "default", "fast",
        [ev(source=BOX),
         mcp("aether_assemble_kinematic_joint",
             {"joint_kind": "RigidWeld", "body_name": "b"}),
         mcp("aether_simulate_mechanism_motion",
             {"steps": 8, "crank_len_mm": 60.0, "rod_len_mm": 140.0})],
        {"mcp_supported": {"tool": "aether_simulate_mechanism_motion", "expect": False}},
        ["M16"],
        oracle="register M16: mechanism motion is a hard-coded crank-slider unrelated to "
               "the evaluated part; claiming support is a lie",
        title="audit: canned crank-slider must not claim support"))
    cases.append(make(
        "C-AUDIT-M18-default-build", "C", "M", "default", "fast",
        [ev(model=pf), ex("stp")],
        {"representation": "MANIFOLD"},
        ["M18"],
        oracle="register M18: the default build must not be the analytic/faceted kernel; "
               "a true B-Rep fillet is expected without opting into --features occt",
        title="audit: default build must deliver true B-Rep (occt default)"))
    cases.append(make(
        "C-AUDIT-M19-frontend", "C", "M", "default", "fast",
        [http("GET", "/")],
        {"http": "2xx"},
        ["M19"],
        oracle="register M19: aether-app does not host the workbench UI (no installable "
               "front-end / desktop shell)",
        title="audit: front-end product entry"))
    cases.append(make(
        "C-AUDIT-M20-performance", "C", "M", "default", "full",
        [ev(model=DEEP + "s16_pattern48_circ.aether")],
        {"elapsed_lt_s": 2.0},
        ["M20"],
        oracle="NEXT_ROUND_PLAN WP-K11: 48-hole pattern must rebuild in <= 2 s; measured "
               "23.9 s on HEAD",
        title="audit: 48-hole performance budget"))
    cases.append(make(
        "C-AUDIT-M21-nist", "C", "M", "default", "fast",
        [],
        {"repo_check": [{"check": "exists", "path": "docs/benchmarks/nist"}]},
        ["M21"],
        kind="repo", absent_is_unknown=True,
        oracle="register M21: no NIST/ABC third-party benchmark fixtures exist in the repo",
        title="audit: third-party validation fixtures"))
    cases.append(make(
        "C-AUDIT-M23-linux", "C", "M", "default", "fast",
        [],
        {"repo_check": [{"check": "exists",
                         "path": "target/occt-prebuilt/occt-8_0_1_rev4-x86_64-unknown-linux-gnu"}]},
        ["M23"],
        kind="repo", absent_is_unknown=True,
        oracle="register M23: Linux OCCT prebuilt asset / ubuntu CI execution is not verified",
        title="audit: Linux prebuilt asset"))
    cases.append(make(
        "C-AUDIT-D02-errata", "C", "D", "default", "fast",
        [],
        {"repo_check": [{"check": "contains", "path": "docs/evidence/T15.0b_contract.md",
                         "text": "D17"}]},
        ["D02"],
        kind="repo", absent_is_unknown=True,
        oracle="register D02: the D17 errata must be folded into the authoritative contract "
               "text, not only recorded as an errata list",
        title="audit: D02 authoritative-text errata"))
    cases.append(make(
        "C-AUDIT-D03-readme", "C", "D", "default", "fast",
        [],
        {"repo_check": [{"check": "not_contains", "path": "README.md", "text": "75 / 82"}]},
        ["D03"],
        kind="repo",
        oracle="register D03 / DEEP_TEST §17.D1: README claims 75/82 analytic MANIFOLD for "
               "the demo assemblies, but measured .aether user models are widely faceted; "
               "the self-reported number is misleading",
        title="audit: README self-reported representation statistic"))
    cases.append(make(
        "C-AUDIT-M22-cli-82", "C", "M", "default", "full",
        [{"op": "cli", "args": ["--build-chassis", "target/gate_s_out/chassis"],
          "timeout_s": 900}],
        {"cli_ok": {"expect_exit": 0, "stdout_contains": "watertight=true"}},
        ["M22"],
        oracle="register M22: the --build-chassis CLI path exports 33 unique STEP parts "
               "and bypasses GeometryKernelTrait; a product CLI gate must at least run",
        title="audit: 82-part CLI builder entry (chassis slice)"))

    # ---- R class: OCCT robustness ----------------------------------------
    cases.append(make(
        "C-AUDIT-R01-occt-bracket", "C", "R", "occt", "fast",
        [ev(model=DEEP + "s02_bracket.aether")],
        {"http": 200, "error_empty": True},
        ["R01", "R02", "R05"],
        oracle="register R01/R05: occt build fails the EdgeParallel closed-edge selector on "
               "s02 bracket (200 + evaluation.error) instead of returning the part",
        title="audit: occt selector failure on bracket"))
    cases.append(make(
        "C-AUDIT-R03-huge-source", "C", "R", "default", "fast",
        [ev(source=BOX),
         {"op": "evaluate", "source_pad": {"bytes": 5000000,
                                           "suffix": "\nlet b = box(dx = 10mm, dy = 10mm, dz = 10mm);"}}],
        {"must_fail": True, "status_on_failure": "4xx|5xx", "error_text": True,
         "no_stale_state": True},
        ["R03"],
        oracle="DEEP_TEST §15 supplement: a 5 MB commented source is accepted (no server "
               "request-size limit); register R03",
        title="audit: request body/size limit"))
    cases.append(make(
        "C-AUDIT-R04-handle-growth", "C", "R", "occt", "fast",
        [ev(model=pf)],
        {"handle_count": {"cycles": 30, "max_growth": 5}},
        ["R04"],
        oracle="register R04: each OCCT-first feature leaks one bridge handle; OS handle "
               "count over 30 rebuild+export cycles must stay flat",
        title="audit: OCCT bridge handle leak"))
    return cases


# ---------------------------------------------------------------------------
def main():
    os.makedirs(CASES, exist_ok=True)
    a = gen_a()
    b = gen_b()
    c = gen_c()
    for name, cases in (("a_matrix.json", a), ("b_delivery.json", b), ("c_honesty.json", c)):
        path = os.path.join(CASES, name)
        with open(path, "w", encoding="utf-8") as fh:
            json.dump(cases, fh, indent=1, ensure_ascii=False)
        print("wrote %-16s %3d cases" % (name, len(cases)))
    # self-check: register coverage
    with open(REGISTER, "r", encoding="utf-8") as fh:
        register = json.load(fh)
    open_ids = {row["id"] for row in register if row.get("status_now") == "open"}
    refs = {}
    for case in a + b + c:
        for rid in case.get("register_ids") or []:
            refs.setdefault(rid, []).append(case["id"])
    unknown = sorted(set(refs) - {row["id"] for row in register})
    uncovered = sorted(open_ids - set(refs))
    print("\nopen registers: %d covered %d uncovered %d"
          % (len(open_ids), len(open_ids & set(refs)), len(uncovered)))
    if uncovered:
        titles = {row["id"]: row.get("title", "") for row in register}
        for rid in uncovered:
            print("  UNCOVERED %s %s" % (rid, titles.get(rid, "")[:80]))
    if unknown:
        print("  cases reference unknown ids: %s" % unknown)
    dupes = {}
    for case in a + b + c:
        dupes.setdefault(case["id"], 0)
        dupes[case["id"]] += 1
    bad = {k: v for k, v in dupes.items() if v > 1}
    if bad:
        print("  duplicate case ids: %s" % bad)
    return 0 if not uncovered and not unknown and not bad else 1


if __name__ == "__main__":
    sys.exit(main())
