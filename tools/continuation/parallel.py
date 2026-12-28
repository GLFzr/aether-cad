"""Module-level dependency planning. No network, child processes or repository writes."""
import re
from dataclasses import dataclass
from itertools import combinations


@dataclass(frozen=True)
class Task:
    key: str
    title: str
    needs: tuple
    paths: tuple
    output: str
    check: str

    @property
    def wave(self):
        return self.key[:3]


def limit(wave):
    return next(x for x in ("W04", "W07", "W10", "W11") if wave <= x)


def expand(key):
    if re.fullmatch(r"W\d\d-[ABC]", key):
        return [key + i for i in "123"]
    return [key]


def parse_modules(text, parents):
    tasks = {}
    for line in text.splitlines():
        if not re.match(r"^\|\s*W\d", line):
            continue
        fields = [v.strip() for v in line.strip().strip("|").split("|")]
        if len(fields) != 6 or not all(fields):
            raise ValueError("模块需六列：" + line)
        key, title, deps, scope, output, check = fields
        if key in tasks or not re.fullmatch(r"W\d\d-[ABC][123]", key):
            raise ValueError("重复或非法模块：" + key)
        needs = tuple(k for d in deps.split() for k in expand(d)) if deps != "-" else ()
        for item in needs:
            if item >= key or item not in tasks:
                raise ValueError(f"{key} 前置未定义或倒序 {item}")
        paths = () if scope == "@evidence" else tuple(scope.split())
        for p in paths:
            if (not re.fullmatch(r"[\w./-]+", p) or not p.startswith(("crates/", "docs/", "tools/", "apps/"))
                    or any(seg in ("", ".", "..") for seg in p.rstrip("/").split("/"))):
                raise ValueError(f"{key} 写域无效 {p}")
        tasks[key] = Task(key, title, needs, paths, output, check)
    expected = [k+i for k in parents for i in "123"]
    if list(tasks) != expected:
        raise ValueError("模块顺序或覆盖异常 " + str(sorted(set(expected) ^ set(tasks))))
    for a,b in combinations(tasks.values(),2):
        for left in a.paths:
            for right in b.paths:
                x,y = [v.casefold().rstrip("/")+"/" for v in (left,right)]
                if x.startswith(y) or y.startswith(x):
                    raise ValueError(f"{a.key} {b.key} 路径重叠 {left} {right}")
    return tasks


def load(doc, waves):
    content = "\n".join((doc/"modules"/(name+".md")).read_text(encoding="utf-8-sig")
                        for name in ("CORE","PRODUCT","DELIVERY"))
    return parse_modules(content, [key for v in waves.values() for key in v[2]])


def ranking(tasks):
    # Estimate downstream dependency depth, not wall-clock time.
    children = {k: set() for k in tasks}
    for k,t in tasks.items():
        for dep in t.needs:
            if limit(t.wave) == limit(dep[:3]):
                children[dep].add(k)
    depth = {}
    for k in reversed(tasks):
        depth[k] = 1 + max((depth[c] for c in children[k]), default=0)
    return {k:(-depth[k], -len(children[k]), k) for k in tasks}


ACTIVE = {"running","reviewing"}


def eligible(tasks, wave, board):
    done = {k for k,t in tasks.items() if t.wave < wave or board.get(k,{}).get("state")=="accepted"}
    return {k for k,t in tasks.items() if wave <= t.wave <= limit(wave)
            and k not in board and set(t.needs) <= done}


def schedule(tasks, wave, board, slots):
    if slots < 1:
        raise ValueError("slots 只计可用的子代理总席位，至少为 1")
    active = [k for k,v in board.items() if v["state"] in ACTIVE]
    pending = eligible(tasks, wave, board)
    review = {k for k,v in board.items() if v["state"]=="submitted"}
    rank = ranking(tasks)
    # Prevent early speculative work from starving the wave being integrated.
    launch = {"W00-A1":0, "W00-B3":1, "W00-C1":2}
    ordered = sorted(pending | review, key=lambda k: (k not in review, k[:3]!=wave, launch.get(k,3), *rank[k]))
    chosen = ordered[:max(0,slots-len(active))]
    return active, ordered, chosen


def simulation(tasks, slots, strict=False):
    """Unit-length implementation and review steps. Gates carry zero cost."""
    if slots < 1:
        raise ValueError("slots 应为正数")
    board, timeline = {}, []
    while len([v for v in board.values() if v["state"]=="accepted"]) < len(tasks):
        w = min(t.wave for k,t in tasks.items() if board.get(k,{}).get("state")!="accepted")
        _, order, _ = schedule(tasks,w,board,slots)
        take = [k for k in order if not strict or k[:3]==w][:slots]
        if not take:
            raise ValueError("排程死锁 " + w)
        timeline.append([("审 " if k in board else "做 ")+k for k in take])
        for k in take:
            board[k] = {"state":"accepted" if k in board else "submitted"}
    return timeline


def prompt(t, parent, record=None, review=False, base=None):
    owner = "、".join(t.paths) or "只交本模块证据"
    rel = f"docs/evidence/continuation/{t.wave}/{t.key[4:]}"
    record = record or {}
    role = ("独立复核。先按规则推导预期，复跑提交并在临时副本注入反例和还原。"
            f"只交 {rel}/REVIEW.md 和 replay.log，禁止改实现或代签。被审提交 {record.get('commit','待填')}。"
            "报告用独立行写 reviewer=<本人准确ID>、commit=<被审完整SHA> 和 verdict=accepted 或 verdict=rework。"
            if review else
            f"实现。独占写域为 {owner}。另交 {rel}/proven_red.json 和 REPORT.md，不能代签审查。"
            "先交反例，再交实现与正反测试。")
    return (f"{t.key}　{t.title}\n{role}\n"
            f"前置模块：{' '.join(t.needs) or '无'}。起点 {record.get('base') or base or '待总控指定'}。\n"
            f"产物：{t.output}\n验收：{t.check}\n"
            f"父卡目标：{parent.splitlines()[0].split(' | ')[1]}。仅执行本行，不扩大到父卡全部文件。\n"
            "读取 docs/continuation/DESIGN.md、LEAD.md 和 WORK.md 对应父卡。先核对工作树、分支和提交。"
            "工作目录及独占测试窗口由总控补齐，未授权不得启动重型构建、桌面会话或外发。"
            "共享接口只提最小接线请求。遇阻回报可复现步骤、所需输入和已落盘路径。"
            "结束返回提交、文件清单、命令和退出码、未覆盖项、下一步。不再派子代理。")

