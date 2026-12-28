"""Lead-only planning aid. Only explicit scheduling actions write the local board."""
import parallel
from datetime import datetime, timezone
import os
import argparse
import hashlib
import json
import math
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DOC = ROOT / "docs/continuation"
EVIDENCE = ROOT / "docs/evidence/continuation"
COMMON = ("gates.log", "gates.summary", "ledger.json", "fsec.log", "docs.log",
          "negative.json", "DECISION.md")
LANES = tuple(a+b for a in "ABC" for b in "123")
DECISIONS = {"W04", "W07", "W10", "W11"}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def valid_path(s):
    return bool(re.fullmatch(r"[\w./-]+", s)) and not s.startswith("/") and all(
        x not in {"", ".", ".."} for x in s.rstrip("/").split("/"))


def parse(text):
    chunks = re.split(r"^## (W\d\d) \| (.+)\n", text, flags=re.M)
    require(chunks[1::3] == [f"W{i:02}" for i in range(12)], "轮次缺失、重复或乱序")
    waves = {}
    for w, label, content in zip(chunks[1::3], chunks[2::3], chunks[3::3]):
        intro, *parts = re.split(r"^### ", content, flags=re.M)
        require(intro.startswith("输入：") and len(parts) == 3, w + " 输入或卡数异常")
        cards, owners = {}, {}
        for lane, part in zip("ABC", parts):
            header, body = part.strip().split("\n", 1)
            key, name, paths = header.split(" | ")
            require(key == w + "-" + lane and name.strip() and paths.strip(), header)
            for field in ("步骤", "交付", "反例", "验收"):
                require(len(re.findall("^" + field + "：.+", body, re.M)) == 1, key + field)
            for path in paths.split():
                require(valid_path(path), path)
                p = path.rstrip("/").casefold() + "/"
                for old, other in owners.items():
                    require(not (p.startswith(old) or old.startswith(p)), f"{key} 与 {other} 写域重叠 {path}")
                owners[p] = key
            cards[key] = part.strip()
        waves[w] = (label, intro.strip(), cards)
    return waves


def read_plan():
    return parse((DOC / "WORK.md").read_text(encoding="utf-8-sig"))


def needed(w):
    extra = ["gate_s.json"]
    if w in DECISIONS:
        extra += ["metrics.json"]
    if w == "W00":
        extra += ["legacy-21.2.md", "legacy-22.1.md", "legacy-24.1.md"]
    if w == "W11":
        extra += ["gate_s_full.json", "rollback.md"]
    return list(COMMON) + extra + [
        f"{lane}/{f}" for lane in LANES
        for f in ("proven_red.json", "REPORT.md", "REVIEW.md", "replay.log")]


def hash_file(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def draft(w, folder):
    return dict(wave=w, candidate="", decision="hold",
                agents={k: dict(author="", reviewer="", commit="", verdict="pending") for k in LANES},
                files={p: hash_file(folder/p) if (folder/p).is_file() and not (folder/p).is_symlink()
                       and (folder/p).resolve().is_relative_to(folder.resolve()) else "" for p in needed(w)})


def git(*args):
    return subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True,
                          text=True, encoding="utf-8", errors="replace")


def verify_review(folder, reviewer, commit):
    lines = (folder/"REVIEW.md").read_text(encoding="utf-8-sig").splitlines()
    for field, value in (("reviewer", reviewer), ("commit", commit), ("verdict", "accepted")):
        require([s for s in lines if s.startswith(field+"=")] == [field+"="+value],
                f"{folder.name} 复核字段缺失、重复或不符 {field}")


def verify(w, folder, receipt, check_git=True):
    require(receipt.get("wave") == w, w + " 编号不符")
    decision = receipt.get("decision")
    require(decision in ("hold", "stop", "continue", "finish"), w + " 决策无效")
    if decision in ("hold", "stop"):
        return decision
    require(decision == ("finish" if w == "W11" else "continue"), w + " 决策越界")
    candidate = receipt["candidate"]
    require(re.fullmatch("[0-9a-f]{40}", candidate), w + " 候选需完整提交号")
    if check_git:
        require(git("merge-base", "--is-ancestor", candidate, "HEAD").returncode == 0, w + " 候选不在当前历史")
    people = receipt["agents"]
    require(set(people) == set(LANES), w + " 缺少任务")
    authors = {v["author"].strip() for v in people.values()}
    require("" not in authors, w + " 实现人缺失")
    for k, v in people.items():
        require(v["reviewer"].strip() and v["reviewer"].strip() not in authors
                and v["verdict"] == "accepted", w + k + " 缺独立审查")
        require(re.fullmatch("[0-9a-f]{40}", v["commit"]), w + k + " 工作提交无效")
        if check_git:
            require(git("merge-base", "--is-ancestor", v["commit"], candidate).returncode == 0,
                    w + k + " 工作未合入")
    for rel in needed(w):
        p = folder / rel
        require(p.is_file() and p.stat().st_size and not p.is_symlink()
                and p.resolve().is_relative_to(folder.resolve()), f"{w} 缺文件或路径非法 {rel}")
        require(receipt["files"].get(rel) == hash_file(p), f"{w} 文件未锁定或已变 {rel}")
        if rel.endswith(".json"):
            content = json.loads(p.read_text(encoding="utf-8-sig"))
            require(isinstance(content, (dict, list)) and content, f"{w} 空证据 {rel}")
    for lane, v in people.items():
        verify_review(folder/lane, v["reviewer"], v["commit"])
    summary = (folder/"gates.summary").read_text(encoding="utf-8-sig").splitlines()
    for key in ("ALL_GATES", "FMT", "DOCS_GATE", "TEST_DEFAULT_OCCT", "TEST_ANALYTIC",
                "TEST_OCCT_CRATES", "CLIPPY_DEFAULT_OCCT", "CLIPPY_ANALYTIC", "GATE_S_EXIT",
                "TESTNAME_MISSING_OCCT_IN_DEFAULT", "TESTNAME_MISSING_ANALYTIC_178_IN_ANALYTIC",
                "TESTNAME_MISSING_OCCT_CRATE_63_IN_DEFAULT"):
        expected = key + ("=1" if key == "ALL_GATES" else "=0")
        require([s for s in summary if s.startswith(key+"=")] == [expected],
                f"{w} 门禁缺失、重复或未通过 {key}")
    ledger = json.loads((folder/"ledger.json").read_text(encoding="utf-8-sig"))
    require(ledger["candidate"] == candidate and ledger["missing"] == []
            and all(ledger[k] is True for k in ("three_lists_ok", "fsec_ok", "docs_ok", "negative_ok")),
            w+" 台账缺失或结论未通过")
    cases = json.loads((folder/"negative.json").read_text(encoding="utf-8-sig"))["cases"]
    require(isinstance(cases, list) and cases and all(c["case_id"] and c["detected"] is True
            and c["restored"] is True and c["log_ref"] for c in cases), w+" 负样本未检出或未恢复")
    if w in DECISIONS:
        m = json.loads((folder/"metrics.json").read_text(encoding="utf-8-sig"))
        require(type(m["pairs"]) is int and type(m["critical_false_pass"]) is int
                and m["source_rows"] and m["registered_before"], w+" 缺指标来源或事前登记")
        require(m["basis"] in ("personal", "external") and m["decision_supported"] is True
                and m["critical_false_pass"] == 0 and m["pairs"] >= (3 if m["basis"] == "personal" else 10),
                w+" 关键错误或有效配对数据不足")
        if m["basis"] == "personal":
            require(type(m["net_saved_minutes"]) in (float, int) and math.isfinite(m["net_saved_minutes"]) and m["net_saved_minutes"] > 0, w+" 个人路线未节省净工时")
        else:
            require(all(type(m[k]) is int for k in ("teams","repeat_teams","paid_intent_teams"))
                    and 3 <= m["teams"] <= m["pairs"] and 2 <= m["repeat_teams"] <= m["teams"]
                    and type(m["median_saving"]) in (float,int) and 0.30 <= m["median_saving"] <= 1
                    and 1 <= m["paid_intent_teams"] <= m["teams"], w+" 外部路线未达门槛")
    return decision


def current(waves, base=EVIDENCE, check_git=True):
    previous = None
    for w in waves:
        f = base / w / "gate.json"
        if not f.exists():
            return w, "pending"
        receipt = json.loads(f.read_text(encoding="utf-8-sig"))
        decision = verify(w, f.parent, receipt, check_git)
        if previous and check_git and decision in ("finish","continue"):
            require(git("merge-base","--is-ancestor", previous, receipt["candidate"]).returncode == 0,
                    w+" 候选缺少前一轮历史")
        previous = receipt.get("candidate")
        if decision != "continue":
            return w, decision
    raise ValueError("缺少终态")



def check_commit(rev):
    require(re.fullmatch("[0-9a-f]{40}", rev) and
            git("cat-file","-t",rev).stdout.strip() == "commit", "提交不存在或不是完整 SHA")


def audit_scope(task, base, rev):
    check_commit(base)
    check_commit(rev)
    require(base != rev and git("merge-base","--is-ancestor",base,rev).returncode == 0,
            "工作提交未从指定基线产生")
    delta = git("diff","--no-renames","--name-only","-z",base,rev)
    require(delta.returncode == 0 and delta.stdout, "缺少变更")
    prefix = f"docs/evidence/continuation/{task.wave}/{task.key[4:]}/"
    allowed = (*task.paths,prefix+"REPORT.md",prefix+"proven_red.json")
    for path in delta.stdout.rstrip("\0").split("\0"):
        require(any(path == a or (a.endswith("/") and path.startswith(a)) for a in allowed),
                f"{task.key} 越出写域 {path}")


def board_view(data, tasks, wave):
    records = data["tasks"]
    require(set(records) <= set(tasks), "未知模块")
    board = {k:v for k,v in records.items() if k[:3] >= wave}
    in_use = set()
    for key,r in board.items():
        s = r["state"]
        require(key[:3] <= parallel.limit(wave), "存在越过决策点的任务 "+key)
        require(s in ("running","blocked","submitted","reviewing","accepted"), key+" 状态未知")
        require(r["author"].strip(), key+" 缺作者")
        if s in ("reviewing","accepted"):
            require(r["reviewer"].strip() and all(v["author"] != r["reviewer"]
                    for k,v in board.items() if k[:3] == key[:3]), key+" 复核人必须独立")
        if s in parallel.ACTIVE:
            who = r["author"] if s == "running" else r["reviewer"]
            require(who not in in_use, who+" 已被占用")
            in_use.add(who)
        if s in ("submitted","reviewing","accepted"):
            require(re.fullmatch("[0-9a-f]{40}",r["commit"]), key+" 缺提交")
        for dep in tasks[key].needs:
            require(dep[:3] < wave or board.get(dep,{}).get("state") == "accepted",
                    f"{key} 前置未审 {dep}")
    return board


def update(args, tasks, wave, data, evidence=EVIDENCE):
    board = board_view(data,tasks,wave)
    k, action = args.key,args.action
    require(k in tasks and wave <= k[:3] <= parallel.limit(wave), "不在可派工作区间")
    r = dict(board.get(k,{}))
    old = r.get("state")
    active, order, _ = parallel.schedule(tasks,wave,board,args.slots)
    if action in ("claim","take"):
        require(len(active) < args.slots and args.agent and args.agent.strip(), "无空位或缺 --agent")
        require(k in order, "模块不可派，检查前置、占用或挂起状态")
        opposite = "author" if action == "take" else "reviewer"
        require(all(event.get("record",{}).get(opposite) != args.agent.strip()
                    for event in data["history"] if event["key"][:3] == k[:3]),
                "与本轮历史身份冲突，返工或重开后仍须保持独立")
    if action == "reopen":
        require(old=="accepted" and args.note, "仅已签收未封版的模块可以重开，需 --note")
        affected = {k}
        for child,task in tasks.items():
            if child in board and affected.intersection(task.needs):
                affected.add(child)
        require(not set(active).intersection(affected), "先停止并 block 受影响的在岗模块")
        prior = {name:data["tasks"].pop(name) for name in sorted(affected)}
        data["history"].append(dict(time=datetime.now(timezone.utc).isoformat(),action=action,
                                   key=k,note=args.note,invalidated=prior))
        return
    if action == "claim":
        require(old is None, "任务已存在")
        base = args.base or git("rev-parse","HEAD").stdout.strip()
        check_commit(base)
        for dep in tasks[k].needs:
            rev = (board[dep]["commit"] if dep in board else
                   json.loads((evidence/dep[:3]/"gate.json").read_text(encoding="utf-8-sig"))["candidate"])
            require(git("merge-base","--is-ancestor",rev,base).returncode == 0,
                    f"基线没有前置 {dep}，先在隔离树集成所需提交")
        r.update(state="running",author=args.agent.strip(),base=base)
    elif action == "submit":
        require(old=="running" and args.sha,"需 running 与 --sha")
        audit_scope(tasks[k],r["base"],args.sha)
        r.update(state="submitted",commit=args.sha)
    elif action == "take":
        require(old=="submitted","仅能领取待审模块")
        r.update(state="reviewing",reviewer=args.agent.strip())
    elif action == "accept":
        require(old=="reviewing" and args.sha==r["commit"],"须明确复核同一提交 --sha")
        folder = evidence/k[:3]/k[4:]
        files = [folder/n for n in ("REPORT.md","proven_red.json","REVIEW.md","replay.log")]
        require(all(f.is_file() and f.stat().st_size and not f.is_symlink()
                    and f.resolve().is_relative_to(folder.resolve()) for f in files), "四项模块证据不全")
        verify_review(folder,r["reviewer"],r["commit"])
        r.update(state="accepted",proof={f.name:hash_file(f) for f in files})
    elif action == "block":
        require(old in ("running","submitted","reviewing") and args.note,"指定 --note 写出断点")
        r.update(state="blocked",previous=old,note=args.note)
    elif action == "retry":
        require(old=="blocked" and args.note,"仅重排 blocked，--note 填恢复依据")
        if r["previous"] in ("submitted","reviewing") and not args.rework:
            r.pop("reviewer",None)
            r.update(state="submitted")
        else:
            r = {}
    else:
        raise ValueError("未知动作")
    if r:
        data["tasks"][k] = r
    else:
        del data["tasks"][k]
    board_view(data,tasks,wave)
    data["history"].append(dict(time=datetime.now(timezone.utc).isoformat(),action=action,
                               key=k,note=args.note,record=r))


def save_board(path,data):
    path.parent.mkdir(exist_ok=True,parents=True)
    tmp = path.with_suffix(".new")
    with tmp.open("x",encoding="utf-8") as stream:
        json.dump(data,stream,ensure_ascii=False,indent=2)
    os.replace(tmp,path)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    changes = ("claim","submit","take","accept","block","retry","reopen")
    cli.add_argument("action",choices=("check","next","preview","dispatch","review","draft",
                                      "status","simulate","why",*changes))
    cli.add_argument("key",nargs="?")
    cli.add_argument("--slots",type=int,default=3,help="可用子代理总数，不含总控")
    for name in ("agent","base","sha","note"):
        cli.add_argument("--"+name)
    cli.add_argument("--rework",action="store_true")
    cli.add_argument("--all",action="store_true",help="next 显示全部就绪任务")
    args=cli.parse_args()
    waves=read_plan()
    tasks=parallel.load(DOC,waves)
    action,k=args.action,args.key
    if action=="check":
        for file in ("README.md","LEAD.md","START.md","DESIGN.md","TEMPLATES.md","baseline/contract.json"):
            require((DOC/file).is_file(), "缺文件 "+file)
        print(f"{len(waves)} 轮、36 父卡、{len(tasks)} 模块。依赖、覆盖和独占写域通过。")
        return
    if action=="simulate":
        for strict in (True,False):
            rows=parallel.simulation(tasks,args.slots,strict)
            print("逐轮" if strict else "动态",len(rows),"个等长时段；不代表真实工时")
            if args.all:
                for i,row in enumerate(rows,1):
                    print(i,"  ".join(row))
        return
    if action=="preview":
        print(parallel.prompt(tasks[k],waves[k[:3]][2][k[:-1]]))
        return
    wave,state=current(waves)
    if state!="pending":
        print(wave,state,"停止派工。见 DECISION.md。")
        require(action in ("next","status"), "不可操作已暂停或结束的计划")
        return
    path=EVIDENCE/"active.json"
    data=json.loads(path.read_text(encoding="utf-8-sig")) if path.exists() else {"tasks":{},"history":[]}
    board=board_view(data,tasks,wave)
    active,order,chosen=parallel.schedule(tasks,wave,board,args.slots)
    for key,r in board.items():
        if r["state"]=="accepted" and action not in ("reopen","block","status"):
            folder = EVIDENCE/key[:3]/key[4:]
            require(set(r["proof"])=={"REPORT.md","REVIEW.md","proven_red.json","replay.log"}
                    and all((folder/n).is_file() and hash_file(folder/n)==h for n,h in r["proof"].items()),
                    key+" 证据有变，执行 status 后按手册重审")
    if action in changes:
        update(args,tasks,wave,data)
        save_board(path,data)
        print(k,data["tasks"].get(k,{}).get("state","queued"))
        if action=="reopen":
            print("已撤销签署/分配",sorted(data["history"][-1]["invalidated"]))
    elif action=="draft":
        require(k==wave,"只为当前轮生成凭据")
        out=draft(wave,EVIDENCE/wave)
        for lane in LANES:
            r=board.get(wave+"-"+lane,{})
            if r.get("state")=="accepted":
                require(all(out["files"][lane+"/"+n]==h for n,h in r["proof"].items()),
                        lane+" 签署后证据有变，需复核")
                out["agents"][lane]=dict(author=r["author"],reviewer=r["reviewer"],
                                         commit=r["commit"],verdict="accepted")
        print(json.dumps(out,ensure_ascii=False,indent=2))
    elif action in ("dispatch","review"):
        r=board.get(k,{})
        require((r.get("state")=="reviewing" if action=="review" else r.get("state")=="running")
                or (k in order and len(active)<args.slots and
                    ((action=="review")==bool(r))), "尚不可派工，先查 why")
        print(parallel.prompt(tasks[k],waves[k[:3]][2][k[:-1]],r,action=="review"))
    elif action=="why":
        t=tasks[k]
        print(k, "已封版" if t.wave<wave else "等待阶段决策" if t.wave>parallel.limit(wave)
              else board.get(k,{}).get("state","就绪" if k in order else "等待"),board.get(k,{}).get("note",""))
        print("尚缺前置",[d for d in t.needs if d[:3]>=wave and board.get(d,{}).get("state")!="accepted"])
    else:
        print("当前验收",wave,"开发上限",parallel.limit(wave),"在岗",len(active),
              "就绪含待审",len(order),"可补位",len(chosen))
        if action=="status":
            for key,r in sorted(board.items()):
                print(key,r["state"],r["author"],r.get("reviewer",""),r.get("note",""))
        for key in (order if args.all else chosen):
            print("review" if key in board else "dispatch",key,tasks[key].title)
        if all(board.get(wave+"-"+a,{}).get("state")=="accepted" for a in LANES):
            print(wave,"九项复核完成，进入候选集成与本轮门禁。")


if __name__=="__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, AttributeError, OSError) as exc:
        sys.exit(f"BLOCKED: {exc}")

