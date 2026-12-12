#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Render docs/assets/cli-json.png from REAL `aether-app` stdout.

Provenance (do not fabricate): every output line below was captured from
`target/debug/aether-app.exe` built from `446fd24` on 2026-12-12, Windows,
OCCT 8.0.1 rev4. The two commands are:

    aether-app version
    aether-app steps --source 'let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);' --pretty

Both outputs are complete and verbatim (no elision): `version` is 1 line,
`steps --pretty` is 24 lines. `steps` is the projection view of the same
`eval` kernel answer (`view: "projection"`), which is why it is used here
instead of `eval --pretty` (523 lines / 5,850 bytes, too tall for a card).

Re-run to regenerate:
    <bundled python> docs/assets/render_cli_card.py
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
OUT = HERE / "cli-json.png"

FONT_CANDIDATES = [
    "C:/Windows/Fonts/consola.ttf",
    "C:/Windows/Fonts/cour.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    "/System/Library/Fonts/Menlo.ttc",
]

VERSION_OUT = '{"ok":true,"schema_version":"1.0","command":"version","status":200,"data":{"name":"aether-app","schema_version":"1.0","version":"0.1.0"}}'

STEPS_OUT = """{
  "ok": true,
  "schema_version": "1.0",
  "command": "steps",
  "status": 200,
  "view": "projection",
  "data": {
    "parameters": [],
    "step_count": 1,
    "steps": [
      {
        "feature": "base",
        "index": 0,
        "mass_kg": 0.031400000000000004,
        "op_kind": "Extrude",
        "volume_after_mm3": 4000.0,
        "volume_delta_mm3": 4000.0,
        "warning": null,
        "watertight": true
      }
    ]
  }
}"""

LINES = [
    ("prompt", "aether-app version"),
    ("out", VERSION_OUT),
    ("blank", ""),
    ("prompt", "aether-app steps --source 'let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);' --pretty"),
] + [("out", line) for line in STEPS_OUT.split("\n")]

BG = (13, 17, 23)
FG_PROMPT = (126, 231, 135)
FG_OUT = (201, 209, 217)
FG_DIM = (110, 118, 129)
PAD = 28
LINE_H = 19


def load_font(size):
    for candidate in FONT_CANDIDATES:
        if Path(candidate).exists():
            return ImageFont.truetype(candidate, size)
    return ImageFont.load_default()


def main():
    font = load_font(13)
    small = load_font(11)

    tmp = ImageDraw.Draw(Image.new("RGB", (10, 10)))
    widths = []
    for _, text in LINES:
        shown = ("$ " + text) if _ == "prompt" else text
        widths.append(tmp.textlength(shown, font=font))
    width = int(max(widths)) + PAD * 2
    height = PAD + LINE_H * len(LINES) + 24  # +24 for the footer line

    img = Image.new("RGB", (width, height), BG)
    draw = ImageDraw.Draw(img)

    # top hairline + footer caption (both non-CLI chrome, drawn dim on purpose)
    draw.line([(0, 0), (width, 0)], fill=(48, 54, 61), width=1)
    footer = "stdout: one JSON document per command  ·  exit code 0  ·  built from 446fd24, 2026-12-12"
    draw.text((PAD, height - 20), footer, font=small, fill=FG_DIM)

    y = PAD
    for kind, text in LINES:
        if kind == "prompt":
            draw.text((PAD, y), "$", font=font, fill=FG_PROMPT)
            draw.text((PAD + tmp.textlength("$ ", font=font), y), text, font=font, fill=FG_PROMPT)
        elif kind == "out":
            draw.text((PAD, y), text, font=font, fill=FG_OUT)
        y += LINE_H

    img.save(OUT, format="PNG", optimize=True)
    print(f"wrote {OUT} ({OUT.stat().st_size} bytes, {img.size[0]}x{img.size[1]})")


if __name__ == "__main__":
    main()
