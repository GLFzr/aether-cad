#!/usr/bin/env python
"""Generate the production HTC180-BASE source from the analytic baseline.

The only difference is the two radius steps that the drawing requires
(R6 on the four outer vertical corners, R0.8 on every internal edge).  Keeping
the baseline as its own readable file lets the volume be checked against a
closed-form chain before any radius is applied.

Usage: python build_production.py
"""
import os

HERE = os.path.dirname(os.path.abspath(__file__))
MODELS = os.path.join(os.path.dirname(HERE), "models")


def main():
    src = open(os.path.join(MODELS, "htc180_base_a.aether"), "r", encoding="utf-8").read()
    marker = "axis = [1mm, 0mm, 0mm]);"
    assert src.count(marker) == 1, "unexpected baseline tail"
    prod = src.replace(
        "let htc180_base_a = ",
        "let htc180_base = ",
    ).replace(
        marker,
        "axis = [1mm, 0mm, 0mm])\n"
        "    |> fillet(target = edges(convex && parallel(+Z)), radius = 6.0mm)\n"
        "    |> fillet(target = edges(concave), radius = 0.8mm);",
    )
    out = os.path.join(MODELS, "htc180_base.aether")
    open(out, "w", encoding="utf-8").write(prod)
    print("wrote", out, len(prod), "bytes")


if __name__ == "__main__":
    main()
