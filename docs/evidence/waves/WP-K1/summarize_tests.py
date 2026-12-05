import re, sys

def summarize(path, label):
    passed = failed = ignored = binaries = 0
    failed_names = []
    try:
        text = open(path, encoding="utf-8", errors="replace").read()
    except OSError as exc:
        print(f"[{label}] MISSING: {exc}")
        return
    for line in text.splitlines():
        match = re.match(r"test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored", line)
        if match:
            binaries += 1
            passed += int(match.group(2))
            failed += int(match.group(3))
            ignored += int(match.group(4))
        if line.startswith("test ") and line.endswith(" FAILED"):
            failed_names.append(line.strip())
    print(f"[{label}] binaries={binaries} passed={passed} failed={failed} ignored={ignored}")
    for name in failed_names:
        print(f"[{label}]   {name}")

for spec in sys.argv[1:]:
    label, path = spec.split("=", 1)
    summarize(path, label)
