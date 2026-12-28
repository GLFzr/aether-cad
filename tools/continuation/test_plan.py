import csv
import json
import math
import statistics
import tempfile
import unittest
from pathlib import Path

import plan
import parallel


class PlanTests(unittest.TestCase):
    def setUp(self):
        self.waves = plan.read_plan()
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name)

    def make(self, w):
        sub = self.base/w
        sub.mkdir()
        for f in plan.needed(w):
            p = sub/f
            p.parent.mkdir(exist_ok=True)
            p.write_text('{"fixture":true}', encoding="utf8")
        keys = ("FMT DOCS_GATE TEST_DEFAULT_OCCT TEST_ANALYTIC TEST_OCCT_CRATES "
                "CLIPPY_DEFAULT_OCCT CLIPPY_ANALYTIC GATE_S_EXIT "
                "TESTNAME_MISSING_OCCT_IN_DEFAULT TESTNAME_MISSING_ANALYTIC_178_IN_ANALYTIC "
                "TESTNAME_MISSING_OCCT_CRATE_63_IN_DEFAULT")
        (sub/"gates.summary").write_text("ALL_GATES=1\n" + "".join(key+"=0\n" for key in keys.split()))
        (sub/"ledger.json").write_text(json.dumps(dict(candidate="d"*40, missing=[],
            three_lists_ok=True, fsec_ok=True, docs_ok=True, negative_ok=True)))
        (sub/"negative.json").write_text(json.dumps(dict(cases=[
            dict(case_id="X", detected=True, restored=True, log_ref="example")])) )
        if w in plan.DECISIONS:
            (sub/"metrics.json").write_text(json.dumps(dict(basis="personal",
                pairs=3, net_saved_minutes=30, source_rows="pairs.csv", registered_before="test", decision_supported=True, critical_false_pass=0)))
        r = plan.draft(w, sub)
        r.update(candidate="d"*40, decision="finish" if w == "W11" else "continue")
        for k in plan.LANES:
            r["agents"][k].update(author=k, reviewer="new"+k, commit=k[0].lower()*40, verdict="accepted")
            p = sub/k/"REVIEW.md"
            p.write_text("reviewer=new"+k+"\ncommit="+k[0].lower()*40+"\nverdict=accepted\n",encoding="utf8")
            r["files"][k+"/REVIEW.md"] = plan.hash_file(p)
        (sub/"gate.json").write_text(json.dumps(r))
        return sub, r

    def test_sequence_and_prompts(self):
        for w, (_, _, cards) in self.waves.items():
            self.assertEqual(plan.current(self.waves, self.base, False), (w, "pending"))
            for k in cards:
                t = parallel.load(plan.DOC,self.waves)[k+"1"]
                self.assertIn("实现", parallel.prompt(t,cards[k]))
                self.assertIn("独立复核", parallel.prompt(t,cards[k],review=True))
            self.make(w)
        self.assertEqual(plan.current(self.waves, self.base, False), ("W11", "finish"))

    def test_invalid_order_and_scope(self):
        src = (plan.DOC/"WORK.md").read_text(encoding="utf8")
        for bad in (src.replace("W00-A", "W00-Z", 1),
                    src.replace("tools/cad_trials/archive/", "tools/lead_gate/sub/"),
                    src.replace("tools/lead_gate/", "../tools/"),
                    src.replace("反例：", "其它：", 1)):
            with self.assertRaises(ValueError):
                plan.parse(bad)

    def test_missing_dirty_or_unreviewed(self):
        folder, r = self.make("W00")
        r["agents"]["A1"]["reviewer"] = "A1"
        with self.assertRaises(ValueError):
            plan.verify("W00", folder, r, False)
        r["agents"]["A1"]["reviewer"] = "QA"
        (folder/"gates.log").write_text("changed")
        with self.assertRaises(ValueError):
            plan.verify("W00", folder, r, False)
        (folder/"gates.log").unlink()
        with self.assertRaises(ValueError):
            plan.verify("W00", folder, r, False)

    def test_block_false_green(self):
        folder, r = self.make("W00")
        (folder/"gates.summary").write_text("ALL_GATES=1\n")
        r["files"] = plan.draft("W00", folder)["files"]
        with self.assertRaises(ValueError):
            plan.verify("W00", folder, r, False)

    def test_no_skipping_or_passing_holds(self):
        self.make("W01")
        self.assertEqual(plan.current(self.waves, self.base, False), ("W00", "pending"))
        folder, _ = self.make("W00")
        for state in ["hold", "stop"]:
            (folder/"gate.json").write_text(json.dumps(dict(wave="W00",decision=state)))
            self.assertEqual(plan.current(self.waves, self.base, False), ("W00", state))

    def test_incomplete_negative(self):
        folder, r = self.make("W00")
        (folder/"negative.json").write_text(json.dumps(dict(cases=[dict(case_id="X",detected=False)])))
        r["files"] = plan.draft("W00", folder)["files"]
        with self.assertRaises(ValueError):
            plan.verify("W00", folder, r, False)

    def test_market_gate(self):
        folder, r = self.make("W04")
        m = dict(basis="external", teams=3, pairs=10, repeat_teams=2, paid_intent_teams=1,
                 source_rows="pairs.csv", registered_before="test", decision_supported=True, critical_false_pass=0, median_saving=.30)
        for key, value in [("teams", 2), ("pairs", 9), ("repeat_teams", 1), ("median_saving", .29),
                           ("critical_false_pass", 1), ("paid_intent_teams", 0), ("teams", 3)]:
            (folder/"metrics.json").write_text(json.dumps({**m, key:value}))
            r["files"] = plan.draft("W04", folder)["files"]
            if (key,value) == ("teams", 3):
                self.assertEqual(plan.verify("W04", folder, r, False), "continue")
            else:
                with self.assertRaises(ValueError):
                    plan.verify("W04", folder, r, False)

    def test_historical_inputs(self):
        b = plan.DOC/"baseline"
        def load_csv(name):
            with (b/name).open(encoding="utf-8-sig") as f:
                return list(csv.reader(f))[1:]
        for row in load_csv("timing.csv"):
            self.assertAlmostEqual(statistics.median(map(float,row[2:5])), float(row[5]))
        spec = json.loads((b/"contract.json").read_text(encoding="utf8"))
        for key, x, y, z, sw, err in load_csv("centroid.csv"):
            l,w,t,e,h,d,o,db,depth = spec["tasks"]["D" if key=="E" else key]
            center = math.pi/4*(d*d*t+(db*db-d*d)*depth)
            volume = l*w*t-math.pi*h*h*t-center
            if key == "E":
                volume -= (4-math.pi)*64*t
            self.assertAlmostEqual(l/2-o*center/volume, float(x), places=8)
            self.assertAlmostEqual(float(err), 1000*(float(y)-float(x)))
            self.assertIn("drill_hole", (b/f"PLATE-{key}.aether").read_text())
        for s in ("sw","ae"):
            r = json.loads((b/f"negative-{s}.json").read_text())
            self.assertFalse(r["ok"])
            self.assertAlmostEqual(r["max_hole_measurement_error_mm"], 6.0)
            self.assertLess(r["relative_volume_error"], 1e-5)


if __name__ == "__main__":
    unittest.main()

