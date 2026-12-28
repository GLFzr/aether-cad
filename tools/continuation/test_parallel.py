import argparse
import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import parallel
import plan


class Scheduling(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tasks = parallel.load(plan.DOC,plan.read_plan())

    def test_expand_all(self):
        self.assertEqual(len(self.tasks),108)
        self.assertTrue(all(d < k for k,t in self.tasks.items() for d in t.needs))
        roots=parallel.eligible(self.tasks,"W00",{})
        self.assertEqual(len(roots),18)
        self.assertEqual(parallel.schedule(self.tasks,"W00",{},3)[2],["W00-A1","W00-B3","W00-C1"])
        self.assertIn("W01-A1",roots)
        self.assertNotIn("W05-B1",roots)
        self.assertIn("W05-B1",parallel.eligible(self.tasks,"W05",{}))
        self.assertFalse(any(t.startswith("W08") for t in parallel.eligible(self.tasks,"W07",{})))

    def test_simulation_is_legal(self):
        for slots in (1,3,6,9,12,18):
            timeline=parallel.simulation(self.tasks,slots)
            started=set()
            done=set()
            for row in timeline:
                self.assertLessEqual(len(row),slots)
                for action in row:
                    kind,k=action.split()
                    if kind=="做":
                        self.assertNotIn(k,started)
                        self.assertTrue(set(self.tasks[k].needs) <= done)
                        started.add(k)
                    else:
                        self.assertIn(k,started)
                        self.assertNotIn(k,done)
                        done.add(k)
            self.assertEqual(done,set(self.tasks))
            self.assertEqual(sum(map(len,timeline)),216)

    def test_invalid_scope_forward_cycle(self):
        text="| W00-A1 | title | - | tools/x/a.py | out | test |\n"
        text+="| W00-A2 | title | - | tools/y/b.py | out | test |\n"
        text+="| W00-A3 | title | W00-A1 | @evidence | out | test |"
        self.assertEqual(len(parallel.parse_modules(text,["W00-A"])),3)
        for bad in (text.replace("tools/y/b.py","tools/X/"),text.replace("tools/y/b.py","tools/../tmp"),
                    text.replace("W00-A1 | @","W00-A3 | @"),text.replace("W00-A1 | @","W09-A3 | @")):
            with self.assertRaises(ValueError):
                parallel.parse_modules(bad,["W00-A"])

    def test_async_and_pause(self):
        b={"W00-A1":dict(state="blocked",author="x"),"W00-A2":dict(state="submitted",author="y"),
           "W00-A3":dict(state="running",author="z")}
        active,order,chosen=parallel.schedule(self.tasks,"W00",b,3)
        self.assertEqual(active,["W00-A3"])
        self.assertEqual(len(chosen),2)
        self.assertEqual(chosen[0],"W00-A2")
        self.assertNotIn("W00-A1",order)
        self.assertIn("W01-A1",order)
        self.assertNotIn("W01-A3",order)
        self.assertEqual(parallel.schedule(self.tasks,"W00",b,1)[2],[])

    def test_real_git_claim_review_recover(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(plan,"ROOT",Path(tmp)):
            base=Path(tmp)
            def git(*args):
                return subprocess.check_output(["git","-C",tmp,*args], text=True).strip()
            git("init","-q")
            git("config","user.name","Test")
            git("config","user.email","test@example.invalid")
            git("commit","-qm","base","--allow-empty")
            data={"tasks":{},"history":[]}
            def op(action,key="W00-A1",agent="one",sha=None,slots=3,**kw):
                args=argparse.Namespace(action=action,key=key,agent=agent,slots=slots,sha=sha,
                                        base=None,note="checkpoint",rework=kw.get("rework",False))
                snapshot=json.loads(json.dumps(data))
                plan.update(args,self.tasks,"W00",snapshot,base)
                plan.save_board(base/"active.json",snapshot)
                data.update(json.loads((base/"active.json").read_text(encoding="utf8")))
            op("claim")
            for args in ({"key":"W00-A2"},{"key":"W00-A2","slots":1,"agent":"two"},
                         {"key":"W01-A3","agent":"two"},{"key":"W05-B1","agent":"two"}):
                with self.assertRaises(ValueError):op("claim",**args)
            op("block")
            op("retry")
            op("claim",agent="replacement")
            p=base/"tools/lead_gate/gates.sh"
            p.parent.mkdir(parents=True)
            p.write_text("echo 1\n")
            git("add","tools")
            git("commit","-qm","module")
            rev=git("rev-parse","HEAD")
            op("submit",sha=rev)
            with self.assertRaises(ValueError):op("take",agent="replacement")
            with self.assertRaises(ValueError):op("take",agent="one")
            op("take",agent="qc")
            op("block")
            op("retry")
            self.assertEqual(data["tasks"]["W00-A1"]["state"],"submitted")
            op("take",agent="qc2")
            with self.assertRaises(ValueError):op("accept",sha=rev)
            ev=base/"W00"/"A1"
            ev.mkdir(parents=True)
            for name in ("REPORT.md","replay.log","proven_red.json"):
                (ev/name).write_text('{"fixture": true}')
            (ev/"REVIEW.md").write_text("reviewer=qc2\ncommit="+rev+"\nverdict=accepted\n")
            op("accept",sha=rev)
            self.assertEqual(data["tasks"]["W00-A1"]["state"],"accepted")
            op("claim","W00-A2",agent="two")
            p.write_text("unexpected")
            git("commit","-qam","scope violation")
            with self.assertRaises(ValueError):op("submit","W00-A2",sha=git("rev-parse","HEAD"))

    def test_reopen_stops_active_then_cascades(self):
        def signed():
            return dict(state="accepted",author="a",reviewer="q",commit="a"*40)
        data={"tasks":{"W01-A1":signed(),"W01-A2":signed(),"W01-A3":signed(),
                       "W02-A1":dict(state="running",author="b")},"history":[]}
        args=argparse.Namespace(action="reopen",key="W01-A1",slots=3,note="changed")
        with self.assertRaises(ValueError):
            plan.update(args,self.tasks,"W01",data)
        self.assertEqual(len(data["tasks"]),4)
        data["tasks"]["W02-A1"]["state"]="blocked"
        plan.update(args,self.tasks,"W01",data)
        self.assertEqual(set(data["tasks"]),{"W01-A2"})
        self.assertEqual(set(data["history"][-1]["invalidated"]),{"W01-A1","W01-A3","W02-A1"})

    def test_review_tied_to_identity_and_single_verdict(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder=Path(tmp)
            report=folder/"REVIEW.md"
            good="reviewer=james1\ncommit="+"a"*40+"\nverdict=accepted\n"
            report.write_text(good)
            with self.assertRaises(ValueError):plan.verify_review(folder,"james","a"*40)
            report.write_text(good+"verdict=rework\n")
            with self.assertRaises(ValueError):plan.verify_review(folder,"james1","a"*40)

    def test_no_incomplete_approval(self):
        with tempfile.TemporaryDirectory() as tmp:
            from test_plan import PlanTests
            t=PlanTests();t.base=Path(tmp)
            folder,r=t.make("W00")
            del r["agents"]["B3"]
            with self.assertRaises(ValueError):plan.verify("W00",folder,r,False)


if __name__ == "__main__":
    unittest.main()

