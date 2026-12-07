#!/usr/bin/env python
"""Regenerate the WP-D6 DXF / IGES import fixtures and print their analytic expectations.

Run from the repository root:

    python docs/evidence/waves/WP-D6/fixtures/generate.py

Every fixture is *constructed* (no third-party drawing was downloaded for this WP), so this script
is its provenance: the expected loop counts and areas printed at the end are the closed-form values
the kernel tests assert. Keep the two in sync when editing a fixture; the tests pin the numbers, not
this script.

Why constructed and not "a real drawing from somewhere": register M05 asks for third-party *STEP*
benchmarks (WP-D5 delivered five NIST samples). For 2-D DXF/IGES the point is the reader's refusal
behaviour (WP-D6's acceptance criteria are all about explicit errors), so the fixtures deliberately
include the pathological drawings — an open chain, a self-intersecting bow-tie, a surface-only IGES —
next to the two well-formed ones.
"""

import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))

HEADER_MM = (
    "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1027\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n"
    "0\nSECTION\n2\nENTITIES\n"
)
FOOTER = "0\nENDSEC\n0\nEOF\n"


def line(x1, y1, x2, y2, layer="OUTLINE"):
    return (
        f"0\nLINE\n8\n{layer}\n10\n{x1}\n20\n{y1}\n30\n0.0\n"
        f"11\n{x2}\n21\n{y2}\n31\n0.0\n"
    )


def circle(cx, cy, r, layer="OUTLINE"):
    return f"0\nCIRCLE\n8\n{layer}\n10\n{cx}\n20\n{cy}\n30\n0.0\n40\n{r}\n"


def arc(cx, cy, r, start_deg, end_deg, layer="OUTLINE"):
    return (
        f"0\nARC\n8\n{layer}\n10\n{cx}\n20\n{cy}\n30\n0.0\n40\n{r}\n"
        f"50\n{start_deg}\n51\n{end_deg}\n"
    )


def lwpolyline(vertices, closed=True, layer="OUTLINE"):
    out = f"0\nLWPOLYLINE\n8\n{layer}\n90\n{len(vertices)}\n70\n{1 if closed else 0}\n"
    for x, y in vertices:
        out += f"10\n{x}\n20\n{y}\n"
    return out


def write(name, text):
    path = os.path.join(HERE, name)
    with open(path, "w", newline="\n") as handle:
        handle.write(text)
    print(f"wrote {name} ({len(text)} bytes)")


# ---------------------------------------------------------------------------
# DXF fixtures
# ---------------------------------------------------------------------------
def dxf_plate_with_hole():
    """100 x 80 mm plate with a 10 mm-radius hole: 2 loops, 1 region, 1 hole."""
    body = (
        line(0, 0, 100, 0)
        + line(100, 0, 100, 80)
        + line(100, 80, 0, 80)
        + line(0, 80, 0, 0)
        + circle(50, 40, 10)
    )
    write("plate_with_hole.dxf", HEADER_MM + body + FOOTER)


def dxf_half_disc():
    """R20 semicircle closed by its diameter: 1 loop, exact area 200*pi."""
    body = arc(0, 0, 20, 0, 180) + line(-20, 0, 20, 0)
    write("half_disc.dxf", HEADER_MM + body + FOOTER)


def dxf_l_shape():
    """L-shaped closed LWPOLYLINE (6 vertices): exact area 1600 mm^2."""
    body = lwpolyline([(0, 0), (50, 0), (50, 20), (20, 20), (20, 50), (0, 50)])
    write("l_shape.dxf", HEADER_MM + body + FOOTER)


def dxf_open_chain():
    """Three of a rectangle's four sides: must be refused with the measured gap (80 mm)."""
    body = line(0, 0, 100, 0) + line(100, 0, 100, 80) + line(100, 80, 0, 80)
    write("open_chain.dxf", HEADER_MM + body + FOOTER)


def dxf_bowtie():
    """A closed but self-intersecting bow-tie: must be refused with the crossing point."""
    body = (
        line(0, 0, 10, 10)
        + line(10, 10, 10, 0)
        + line(10, 0, 0, 10)
        + line(0, 10, 0, 0)
    )
    write("bowtie.dxf", HEADER_MM + body + FOOTER)


def dxf_garbage():
    write("garbage.dxf", "this is not a DXF drawing\nit has no group codes at all\n")


# ---------------------------------------------------------------------------
# IGES fixtures
# ---------------------------------------------------------------------------
def iges_record(data, section, sequence):
    field = data[:72]
    return f"{field:<72}{section}{sequence:07d}\n"


class IgesBuilder:
    def __init__(self):
        self.entities = []

    def add(self, entity_type, parameters, transform=0):
        self.entities.append((entity_type, [str(value) for value in parameters], transform))

    def build(self):
        directory = []
        parameter_lines = []
        pointer = 1
        start_pointers = []
        for entity_type, parameters, transform in self.entities:
            data = f"{entity_type}," + ",".join(parameters) + ";"
            chunks = [data[i : i + 64] for i in range(0, len(data), 64)]
            start_pointers.append(pointer)
            de = len(start_pointers)
            for chunk in chunks:
                parameter_lines.append(f"{chunk:<64} {de:7d}P{pointer:07d}\n")
                pointer += 1
            # The two directory records of one entity must be consecutive (their sequence numbers
            # interleave), so the pair is emitted together instead of in two column-wise passes.
            directory.append(
                f"{entity_type:>8}{start_pointers[-1]:>8}{0:>8}{0:>8}{0:>8}{0:>8}{transform:>8}{0:>8}{0:>8}"
                f"D{de * 2 - 1:07d}\n"
            )
            directory.append(
                f"{entity_type:>8}{0:>8}{0:>8}{len(chunks):>8}{0:>8}{0:>8}{0:>8}{'':>8}{0:>8}"
                f"D{de * 2:07d}\n"
            )
        out = iges_record("WP-D6 fixture", "S", 1)
        out += iges_record(
            "1H,,1H;,2HFI,4HFILE,17HAETHER-KERNEL-1.0,32,38,6,308,15,2HFI,1.0,2,2HMM,1",
            "G",
            1,
        )
        out += "".join(directory)
        out += "".join(parameter_lines)
        out += iges_record(
            f"S{1:07d}G{1:07d}D{len(self.entities) * 2:07d}P{pointer - 1:07d}", "T", 1
        )
        return out


def iges_rect_and_circle():
    """Two 100 x 80 rectangles (one placed by a 124 matrix) plus a circle from two type-100 arcs.

    Entity layout (1-based directory pointers):
      1   124 translation (200, 0, 0)
      2..5  110 lines of the origin rectangle
      6..9  110 lines of the translated rectangle (transform 1)
      10,11 100 semicircular arcs of an R10 circle centred at (0, 200)
    """
    builder = IgesBuilder()
    builder.add(
        124,
        ["1.0", "0.0", "0.0", 200.0, "0.0", "1.0", "0.0", 0.0, "0.0", "0.0", "1.0", 0.0],
    )
    rect = [(0, 0, 100, 0), (100, 0, 100, 80), (100, 80, 0, 80), (0, 80, 0, 0)]
    for x1, y1, x2, y2 in rect:
        builder.add(110, [x1, y1, 0.0, x2, y2, 0.0])
    for x1, y1, x2, y2 in rect:
        builder.add(110, [x1, y1, 0.0, x2, y2, 0.0], transform=1)
    # Type 100: ZT, X1, Y1 (centre), X2, Y2 (start), X3, Y3 (end) -- counter clockwise.
    builder.add(100, [0.0, 0.0, 200.0, 10.0, 200.0, -10.0, 200.0])
    builder.add(100, [0.0, 0.0, 200.0, -10.0, 200.0, 10.0, 200.0])
    write("rect_and_circle.igs", builder.build())


def iges_surfaces_only():
    """One type-128 NURBS surface and nothing else: a drawing import must refuse it explicitly."""
    builder = IgesBuilder()
    # 128: K1, K2, M1, M2, PROP1..4, knots, weights, control points, U0, U1, V0, V1
    parameters = ["1", "1", "1", "1", "0", "0", "1", "0", "0"]
    parameters += ["0.0", "0.0", "1.0", "1.0", "0.0", "0.0", "1.0", "1.0"]
    parameters += ["1.0"] * 4
    for z in (0.0, 10.0):
        for x in (0.0, 100.0):
            parameters += ["0.0", "0.0", 0.0]
    parameters += ["0.0", "1.0", "0.0", "1.0"]
    builder.add(128, parameters)
    write("surfaces_only.igs", builder.build())


def iges_garbage():
    write("garbage.igs", "S0000001\nG0000001\nnot a fixed column IGES file\n")


if __name__ == "__main__":
    dxf_plate_with_hole()
    dxf_half_disc()
    dxf_l_shape()
    dxf_open_chain()
    dxf_bowtie()
    dxf_garbage()
    iges_rect_and_circle()
    iges_surfaces_only()
    iges_garbage()
    print()
    print("closed-form expectations (mm^2):")
    print(f"  plate_with_hole.dxf  2 loops, 1 region, 1 hole, area = 8000 - 100*pi = {8000 - 100 * math.pi:.15f}")
    print(f"  half_disc.dxf        1 loop, area = 200*pi = {200 * math.pi:.15f}")
    print(f"  l_shape.dxf          1 loop, area = 1600")
    print(f"  rect_and_circle.igs  10 curves (8 lines, 2 arcs), 1 transform, 3 loops,")
    print(f"                       area = 16000 + 100*pi = {16000 + 100 * math.pi:.15f}")
