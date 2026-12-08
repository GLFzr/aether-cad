import json
import os

OUT = r"G:\newcad\tools\ui_audit\plans"
commands = [
    "command-model.hole",
    "command-model.fillet",
    "command-model.shell",
    "command-model.chamfer",
    "command-model.mirror",
    "command-model.surface",
]
state_js = (
    "({ steps: (document.querySelector('[data-testid=status-steps]')||{}).textContent, "
    "backend: document.querySelector('[data-testid=status-pill]')?.getAttribute('data-status'), "
    "errorBanner: !!document.querySelector('[data-testid=editor-error-banner]'), "
    "treeFailure: !!document.querySelector('[data-testid=tree-failure-node]'), "
    "toasts: [...document.querySelectorAll('[data-testid=toast]')].map(t => (t.innerText||'').replace(/\\s+/g,' ').slice(0,80)) })"
)
for name in commands:
    slug = name.replace("command-", "").replace(".", "_")
    plan = {
        "url": "http://127.0.0.1:7878/?theme=light&sample=plate",
        "steps": [
            {"op": "eval", "name": "before", "js": state_js},
            {"op": "click", "testid": name, "wait": 3200},
            {"op": "eval", "name": "after", "js": state_js},
            {"op": "shot", "name": "after-" + slug},
        ],
    }
    path = os.path.join(OUT, "verify_one_" + slug + ".json")
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(plan, fh, ensure_ascii=False, indent=2)
    print("wrote", path)
