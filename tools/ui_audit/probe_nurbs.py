import json
import urllib.error
import urllib.request

SOURCES = {
    "nurbs_patch_default": (
        "let patch_1 = nurbs_patch(points = [[0mm, 0mm, 0mm], [30mm, 0mm, 6mm], [60mm, 0mm, 0mm], "
        "[0mm, 20mm, 6mm], [30mm, 20mm, 12mm], [60mm, 20mm, 6mm], "
        "[0mm, 40mm, 0mm], [30mm, 40mm, 6mm], [60mm, 40mm, 0mm]], nu = 3, nv = 3);"
    ),
}


def post(name, src):
    body = json.dumps({"source_code": src}).encode()
    req = urllib.request.Request(
        "http://127.0.0.1:7878/api/evaluate",
        data=body,
        headers={"Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(req, timeout=180) as r:
            data = json.loads(r.read().decode())
            return name, r.status, "snapshots=%s error=%s" % (
                len(data.get("snapshots") or []),
                data.get("error"),
            )
    except urllib.error.HTTPError as e:
        return name, e.code, e.read().decode()[:300]


for name, src in SOURCES.items():
    print(post(name, src))
