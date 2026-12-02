"""Shared STEP representation & volume-gate auditing helpers for CATIA V5 COM verification scripts."""

from __future__ import annotations


def audit_step_file(stp_path: str) -> dict:
    """Count AP242/AP214 B-Rep, PCurve, and analytical surface entities in a .stp file."""
    with open(stp_path, "r", encoding="utf-8", errors="replace") as f:
        text = f.read()

    manifold = text.count("MANIFOLD_SOLID_BREP(")
    faceted = text.count("FACETED_BREP(")
    planes = text.count("PLANE(")
    cylinders = text.count("CYLINDRICAL_SURFACE(")
    cones = text.count("CONICAL_SURFACE(")
    spheres = text.count("SPHERICAL_SURFACE(")
    tori = text.count("TOROIDAL_SURFACE(")
    bsplines = text.count("B_SPLINE_SURFACE")
    pcurves = text.count("PCURVE(")
    surface_curves = text.count("SURFACE_CURVE(")
    seam_curves = text.count("SEAM_CURVE(")

    repr_kind = "FACETED_BREP" if (faceted > 0 and manifold == 0) else (
        "MANIFOLD_SOLID_BREP" if manifold > 0 else "UNKNOWN"
    )
    return {
        "step_repr_kind": repr_kind,
        "manifold_brep_count": manifold,
        "faceted_brep_count": faceted,
        "pcurve_count": pcurves,
        "surface_curve_count": surface_curves,
        "seam_curve_count": seam_curves,
        "analytical_surfaces": {
            "plane": planes,
            "cylinder": cylinders,
            "cone": cones,
            "sphere": spheres,
            "torus": tori,
            "bspline": bsplines,
        },
        "is_freeform": bsplines > 0,
    }


def empty_step_audit() -> dict:
    """Return a zeroed audit record with the same shape as :func:`audit_step_file`.

    Used when the STEP file cannot be audited (missing file after a CATIA failure)
    or for a part that the timeout watchdog killed before the audit ran: keeping
    the record shape stable means downstream consumers never hit a ``KeyError``.
    """
    return {
        "step_repr_kind": "UNKNOWN",
        "manifold_brep_count": 0,
        "faceted_brep_count": 0,
        "pcurve_count": 0,
        "surface_curve_count": 0,
        "seam_curve_count": 0,
        "analytical_surfaces": {
            "plane": 0,
            "cylinder": 0,
            "cone": 0,
            "sphere": 0,
            "torus": 0,
            "bspline": 0,
        },
        "is_freeform": False,
    }


def evaluate_volume_gate(
    catia_vol_mm3: float,
    aether_vol_mm3: float,
    step_audit: dict,
    analytic_tol_pct: float = 0.5,
    freeform_tol_pct: float = 1.0,
) -> dict:
    """Compare CATIA SPAWorkbench volume against AETHER kernel volume with hard thresholds."""
    if catia_vol_mm3 <= 0.0 or aether_vol_mm3 <= 0.0:
        return {
            "volume_delta_pct": None,
            "volume_tol_pct": None,
            "volume_pass": False,
        }
    delta_pct = abs(catia_vol_mm3 - aether_vol_mm3) / catia_vol_mm3 * 100.0
    is_analytic = (
        step_audit.get("step_repr_kind") == "MANIFOLD_SOLID_BREP"
        and not step_audit.get("is_freeform", False)
    )
    tol_pct = analytic_tol_pct if is_analytic else freeform_tol_pct
    return {
        "volume_delta_pct": round(delta_pct, 4),
        "volume_tol_pct": tol_pct,
        "volume_pass": delta_pct <= tol_pct,
    }
