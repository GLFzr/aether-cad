"""WP-20.2: prove the removed implicit-rectangle path has no caller in the repo fixtures.

Every `extrude` / `revolve` / `sweep` call site in `docs/evidence/**/*.aether` and
`tools/gate_s/cases/*.json` must either name `sketch = ...` or state **all** of the documented
explicit dimensions. Any call site that relied on the deleted 100x80 / 10-30-40 / 12x8 defaults
would be printed below.

Run from the repository root:  python docs/evidence/waves/WP-20.2/check_no_implicit_section.py
"""
import glob
import json
import os
import re


def balanced_calls(text):
    calls = []
    for match in re.finditer(r"\b(extrude|revolve|sweep)\s*\(", text):
        i = match.end()
        depth = 1
        while i < len(text) and depth:
            if text[i] == "(":
                depth += 1
            elif text[i] == ")":
                depth -= 1
            i += 1
        calls.append((match.group(1), text[match.end():i - 1]))
    return calls


def sources(path):
    if path.endswith(".json"):
        data = json.load(open(path, encoding="utf-8"))
        cases = data if isinstance(data, list) else [data]
        out = [s.get("source", "") for c in cases for s in c.get("steps", []) if isinstance(s, dict)]
        out += [c.get("source", "") for c in cases if isinstance(c.get("source"), str)]
        return out
    return [open(path, encoding="utf-8", errors="replace").read()]


def main():
    files = sorted(set(glob.glob("docs/evidence/**/*.aether", recursive=True))
                   | set(glob.glob("tools/gate_s/cases/*.json")))
    calls = 0
    bad = []
    for path in files:
        for src in sources(path):
            clean = "\n".join(line.split("//")[0] for line in src.splitlines())
            for op, args in balanced_calls(clean):
                calls += 1
                has = lambda key: re.search(rf"\b{key}\s*=", args) is not None
                if has("sketch"):
                    continue
                need = {
                    "extrude": ["width", "depth"],
                    "revolve": ["inner_radius", "outer_radius", "height"],
                    "sweep": ["width", "height"],
                }[op]
                missing = [key for key in need if not has(key)]
                if missing:
                    bad.append((os.path.basename(path), op, missing))
    print(f"checked files={len(files)} op-calls={calls} missing-section={len(bad)}")
    for row in bad:
        print("  ", row)
    print("RESULT:", "PASS" if not bad else "FAIL")


if __name__ == "__main__":
    main()
