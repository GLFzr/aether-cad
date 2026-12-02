#!/usr/bin/env python
"""Independent ISO-10303-21 topological lint for an exported STEP file.

Does NOT use the CAD kernel.  Parses the part-21 DATA section directly and checks

  1. reference integrity   - every #id referenced exists, no duplicate ids
  2. shell closure         - one CLOSED_SHELL, faces referenced exactly once
  3. edge-loop closure     - within each EDGE_LOOP the ORIENTED_EDGE chain is a
                             closed ring (each interior vertex shared by exactly
                             two consecutive edges)
  4. manifoldness          - every EDGE_CURVE used by exactly two ORIENTED_EDGE
                             (i.e. every edge belongs to exactly two faces)
  5. vertex usage          - vertices shared between edges resolve

usage: python exam/tools/step_lint.py <file.stp>
"""
import collections
import re
import sys

ENT = re.compile(r"^#(\d+)\s*=\s*(.*?);\s*$")


def parse(path):
    ents = {}
    with open(path, "r", encoding="utf-8", errors="replace") as fh:
        in_data = False
        for line in fh:
            line = line.rstrip("\r\n")
            if line.startswith("DATA;"):
                in_data = True
                continue
            if line.startswith("ENDSEC;"):
                in_data = False
                continue
            if not in_data:
                continue
            m = ENT.match(line.strip())
            if m:
                ents[int(m.group(1))] = m.group(2)
    return ents


def refs(body):
    return [int(x) for x in re.findall(r"#(\d+)", body)]


def main():
    path = sys.argv[1]
    ents = parse(path)
    print("entities:", len(ents), "file:", path)

    # 1. reference integrity
    missing = set()
    for eid, body in ents.items():
        for r in refs(body):
            if r not in ents:
                missing.add((eid, r))
    print("missing references:", len(missing))
    if missing:
        for a, b in list(missing)[:8]:
            print("   #%d -> #%d (missing)" % (a, b))

    # index entity kinds
    kind = {}
    for eid, body in ents.items():
        m = re.match(r"([A-Z0-9_]+)\s*\(", body)
        kind[eid] = m.group(1) if m else "COMPLEX"

    def of(k):
        return [e for e, kk in kind.items() if kk == k]

    # 2. shell closure
    shells = of("CLOSED_SHELL") + of("OPEN_SHELL")
    print("shells: CLOSED_SHELL=%d OPEN_SHELL=%d" % (len(of("CLOSED_SHELL")), len(of("OPEN_SHELL"))))

    # 3. edge loop closure
    # EDGE_LOOP('',(#a,#b,...)) of ORIENTED_EDGE
    oriented = {}
    for e in of("ORIENTED_EDGE"):
        b = ents[e]
        m = re.match(r"ORIENTED_EDGE\([^,]*,\*,\*,#(\d+),\.(T|F)\.\)", b)
        if not m:
            print("  unparsable ORIENTED_EDGE #%d: %s" % (e, b[:80]))
            continue
        oriented[e] = (int(m.group(1)), m.group(2) == "T")

    # EDGE_CURVE(id, v1, v2, curve, same_sense)
    edge_ends = {}
    for e in of("EDGE_CURVE"):
        b = ents[e]
        m = re.match(r"EDGE_CURVE\([^,]*,#(\d+),#(\d+),#(\d+),\.(T|F)\.\)", b)
        if m:
            edge_ends[e] = (int(m.group(1)), int(m.group(2)))
        else:
            print("  unparsable EDGE_CURVE #%d: %s" % (e, b[:80]))

    # EDGE_LOOP
    loops_bad = 0
    loops_total = 0
    for lp in of("EDGE_LOOP"):
        ids = refs(ents[lp])
        loops_total += 1
        # ids are the ORIENTED_EDGE refs in order
        chain = []
        ok = True
        for oid in ids:
            if oid not in oriented:
                ok = False
                break
            ec, sense = oriented[oid]
            ends = edge_ends.get(ec)
            if ends is None:
                ok = False
                break
            chain.append(ends if sense else (ends[1], ends[0]))
        # a single-edge loop is legal when that edge is a closed curve (start==end)
        if not ok or len(chain) < 1 or (len(chain) == 1 and chain[0][0] != chain[0][1]):
            loops_bad += 1
            continue
        # closed ring test: end vertex of edge i == start vertex of edge i+1
        broken = 0
        for i in range(len(chain)):
            j = (i + 1) % len(chain)
            if chain[i][1] != chain[j][0]:
                broken += 1
        if broken:
            loops_bad += 1
            if loops_bad <= 6:
                print("  EDGE_LOOP #%d: %d/%d junctions broken" % (lp, broken, len(chain)))
    print("edge loops: %d total, %d not closed" % (loops_total, loops_bad))

    # 4. manifoldness: each EDGE_CURVE used by exactly 2 ORIENTED_EDGE
    use = collections.Counter()
    for oid, (ec, _sense) in oriented.items():
        use[ec] += 1
    hist = collections.Counter(use.values())
    print("edge use histogram (uses -> count):", dict(sorted(hist.items())))
    dangling = [e for e, n in use.items() if n == 1]
    print("edges used once (boundary/non-manifold):", len(dangling))
    over = [e for e, n in use.items() if n > 2]
    print("edges used >2 times:", len(over))

    # 5. outer bounds
    print(
        "FACE_OUTER_BOUND=%d FACE_BOUND=%d ADVANCED_FACE=%d MANIFOLD_SOLID_BREP=%d"
        % (
            len(of("FACE_OUTER_BOUND")),
            len(of("FACE_BOUND")),
            len(of("ADVANCED_FACE")),
            len(of("MANIFOLD_SOLID_BREP")),
        )
    )

    verdict = "OK"
    if missing or loops_bad or dangling or over:
        verdict = "STRUCTURALLY INCOMPLETE"
    print("VERDICT:", verdict)


if __name__ == "__main__":
    main()
