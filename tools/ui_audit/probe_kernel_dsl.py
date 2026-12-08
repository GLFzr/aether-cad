import json
import urllib.request
import urllib.error


def post(name, src):
    body = json.dumps({"source_code": src}).encode()
    req = urllib.request.Request(
        "http://127.0.0.1:7878/api/evaluate",
        data=body,
        headers={"Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            data = json.loads(r.read().decode())
            return name, r.status, "steps=%s error=%s" % (len(data.get("snapshots") or data.get("steps") or []), data.get("error"))
    except urllib.error.HTTPError as e:
        return name, e.code, e.read().decode()[:300]


A = (
    "let a = box(dx = 20mm, dy = 20mm, dz = 20mm);\n"
    "let b = a |> drill_hole(center = [10mm, 10mm, 0mm], diameter = 4mm, depth = 20mm);"
)
B = (
    "let a = box(dx = 20mm, dy = 20mm, dz = 20mm)\n"
    "    |> drill_hole(center = [10mm, 10mm, 0mm], diameter = 4mm, depth = 20mm);"
)
print(post("A_form_named_pipe", A))
print(post("B_form_appended_step", B))
