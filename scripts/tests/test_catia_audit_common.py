"""Unit tests for the shared STEP auditing / volume-gate helpers.

These run without CATIA, without win32com and without any STEP export on disk:
every fixture is a small synthetic STEP fragment written to a temp directory.
Run with::

    python -m unittest discover -s scripts/tests -v
"""

from __future__ import annotations

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

import catia_audit_common as audit  # noqa: E402


MANIFOLD_STEP = """
ISO-10303-21;
HEADER;
ENDSEC;
DATA;
#1=MANIFOLD_SOLID_BREP('Body',#2);
#2=PLANE('',#3);
#3=CYLINDRICAL_SURFACE('',#4,5.0);
#4=PCURVE('',#5,#6);
#5=SURFACE_CURVE('',#6,(#7),.PCURVE_S1.);
#6=SEAM_CURVE('',#7,(#8),.PCURVE_S1.);
#7=B_SPLINE_SURFACE_WITH_KNOTS('',1,1,((0.,0.)),.UNSPECIFIED.,.F.,.F.,.UNSPECIFIED.,(2,2),(0.,1.),.UNSPECIFIED.);
ENDSEC;
END-ISO-10303-21;
"""

FACETED_STEP = """
ISO-10303-21;
DATA;
#1=FACETED_BREP('FacetFallback',#2);
#2=PLANE('',#3);
ENDSEC;
END-ISO-10303-21;
"""

EMPTY_STEP = """
ISO-10303-21;
DATA;
ENDSEC;
END-ISO-10303-21;
"""


def _write(directory: str, name: str, text: str) -> str:
    path = os.path.join(directory, name)
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(text)
    return path


class AuditStepFileTests(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = self._tmp.name

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def test_manifold_step_counts_entities_and_pcurves(self) -> None:
        path = _write(self.tmp, "manifold.stp", MANIFOLD_STEP)
        result = audit.audit_step_file(path)

        self.assertEqual(result["step_repr_kind"], "MANIFOLD_SOLID_BREP")
        self.assertEqual(result["manifold_brep_count"], 1)
        self.assertEqual(result["faceted_brep_count"], 0)
        self.assertEqual(result["pcurve_count"], 1)
        self.assertEqual(result["surface_curve_count"], 1)
        self.assertEqual(result["seam_curve_count"], 1)
        self.assertEqual(result["analytical_surfaces"]["plane"], 1)
        self.assertEqual(result["analytical_surfaces"]["cylinder"], 1)
        self.assertEqual(result["analytical_surfaces"]["bspline"], 1)
        self.assertTrue(result["is_freeform"])

    def test_faceted_step_is_reported_as_faceted(self) -> None:
        path = _write(self.tmp, "faceted.stp", FACETED_STEP)
        result = audit.audit_step_file(path)

        self.assertEqual(result["step_repr_kind"], "FACETED_BREP")
        self.assertEqual(result["faceted_brep_count"], 1)
        self.assertEqual(result["manifold_brep_count"], 0)
        self.assertFalse(result["is_freeform"])

    def test_step_without_solid_is_unknown_repr(self) -> None:
        path = _write(self.tmp, "empty.stp", EMPTY_STEP)
        result = audit.audit_step_file(path)

        self.assertEqual(result["step_repr_kind"], "UNKNOWN")
        self.assertEqual(result["manifold_brep_count"], 0)
        self.assertEqual(result["faceted_brep_count"], 0)


class VolumeGateTests(unittest.TestCase):
    def test_analytic_body_uses_half_percent_tolerance(self) -> None:
        step = {"step_repr_kind": "MANIFOLD_SOLID_BREP", "is_freeform": False}
        # 0.3% delta -> passes the 0.5% analytic gate.
        gate = audit.evaluate_volume_gate(1000.0, 997.0, step)
        self.assertAlmostEqual(gate["volume_delta_pct"], 0.3, places=4)
        self.assertEqual(gate["volume_tol_pct"], 0.5)
        self.assertTrue(gate["volume_pass"])

    def test_analytic_body_fails_beyond_half_percent(self) -> None:
        step = {"step_repr_kind": "MANIFOLD_SOLID_BREP", "is_freeform": False}
        # 0.8% delta -> exceeds the analytic 0.5% budget but would pass a 1.0% budget.
        gate = audit.evaluate_volume_gate(1000.0, 992.0, step)
        self.assertAlmostEqual(gate["volume_delta_pct"], 0.8, places=4)
        self.assertFalse(gate["volume_pass"])

    def test_faceted_or_freeform_body_uses_one_percent_tolerance(self) -> None:
        faceted = {"step_repr_kind": "FACETED_BREP", "is_freeform": False}
        freeform = {"step_repr_kind": "MANIFOLD_SOLID_BREP", "is_freeform": True}

        for step in (faceted, freeform):
            gate = audit.evaluate_volume_gate(1000.0, 992.0, step)
            self.assertEqual(gate["volume_tol_pct"], 1.0)
            self.assertTrue(gate["volume_pass"])

    def test_non_positive_volumes_never_pass(self) -> None:
        step = {"step_repr_kind": "MANIFOLD_SOLID_BREP", "is_freeform": False}

        for catia_vol, aether_vol in ((0.0, 1000.0), (1000.0, 0.0), (-5.0, 1000.0)):
            gate = audit.evaluate_volume_gate(catia_vol, aether_vol, step)
            self.assertIsNone(gate["volume_delta_pct"])
            self.assertIsNone(gate["volume_tol_pct"])
            self.assertFalse(gate["volume_pass"])


if __name__ == "__main__":
    unittest.main()
