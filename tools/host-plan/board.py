"""Generate a portable, read-only dispatch board. No production job or approval data."""
import json
from pathlib import Path
import example,plan

def render():
    cards=plan.cards()
    observations=example.read("observations.json")
    files=example.read("files.json")
    scenarios=[]
    for item in example.read("cases.json"):
        verdict,reason=example.verdict(observations,files,*item['args'])
        if verdict!=item['expected']:raise ValueError(item['id'])
        scenarios.append(dict(args=item['args'],decision=verdict,reason=reason))
    lead=next(s[2:] for s in (plan.DOC/'LEAD.md').read_text(encoding="utf-8-sig").splitlines() if s.startswith("> 你负责"))
    data=dict(lead=lead,scenarios=scenarios,
              tasks=[dict(**vars(t),work=plan.brief(t),review=plan.brief(t,True)) for t in cards.values()])
    return Path(__file__).with_suffix('.html').read_text(encoding='utf-8-sig').replace(
        '__DATA__',json.dumps(data,ensure_ascii=False).replace('<',r'\u003c'))

if __name__=='__main__':
    dest=plan.ROOT/'exports/AETHER-host-plan.html'
    dest.parent.mkdir(exist_ok=True,parents=True)
    dest.write_text(render(),encoding='utf-8')
    print(dest)

