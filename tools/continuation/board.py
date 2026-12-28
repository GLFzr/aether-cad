"""Render the portable initial plan. Never reads the execution ledger."""
import json
from pathlib import Path

import parallel
import plan


def render():
    waves = plan.read_plan()
    tasks = parallel.load(plan.DOC, waves)
    start = (plan.DOC / "START.md").read_text(encoding="utf-8-sig")
    lead = next(line[2:] for line in start.splitlines() if line.startswith("> 你是"))
    cards = {}
    for key, task in tasks.items():
        parent = waves[task.wave][2][key[:-1]]
        cards[key] = dict(title=task.title, needs=task.needs, paths=task.paths,
                          output=task.output, check=task.check,
                          parent=parent.splitlines()[0].split(" | ")[1],
                          impl=parallel.prompt(task, parent),
                          review=parallel.prompt(task, parent, review=True))
    _, ready, _ = parallel.schedule(tasks, "W00", {}, 9)
    stats = {n: [len(parallel.simulation(tasks, n, mode)) for mode in (True,False)]
             for n in (3,6,9,12,18)}
    state = dict(lead=lead, cards=cards, ready=ready, stats=stats,
                 waves={w:v[0] for w,v in waves.items()})
    source = Path(__file__).with_suffix(".html").read_text(encoding="utf-8-sig")
    return source.replace("__PAYLOAD__",json.dumps(state,ensure_ascii=False).replace("<",r"\u003c"))


if __name__ == "__main__":
    output = plan.ROOT / "exports/AETHER-CAD-board.html"
    output.parent.mkdir(exist_ok=True)
    output.write_text(render(),encoding="utf-8")
    print(output)

