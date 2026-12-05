#!/usr/bin/env python
"""Compose the GBX-45 gearbox HOUSING + COVER interference probes.

The original exam corpus contains two composite files
(``asm_interference_nominal.aether`` / ``asm_interference_injected.aether``) that
were produced by a one-off concatenation of ``gbx45_housing.aether`` and
``gbx45_cover.aether``: the cover is mounted at ``z = 160``, the cover's
``base_z`` is set to 160 mm and, for the injected probe, the cover spigot radius
is enlarged to create a real interference.  There was no generator script for
that composition in the repository, so this script records it explicitly.

Compatibility check: with ``--no-dedupe`` this script reproduces the two
tracked pre-WP-S6 files **byte for byte** (verified before the parameter
de-duplication change), which is what makes it a faithful replacement for the
lost one-off workflow rather than a new model.

Parameter de-duplication (WP-S6)
--------------------------------
Housing and cover each declare their own ``joint_pcd`` / ``joint_hole_d`` /
``dowel_d`` parameters.  The evaluator used to accept the repeats by silently
letting the last declaration win; that is a silent-overwrite defect, so the
composed models are cleaned up here:

* same name + same declaration (value, unit and bounds, comments ignored) →
  keep one;
* same name + different declaration → error instead of silent last-wins.

Usage:
    python gen_gbx_asm.py [--variant nominal|injected] [--all] [--no-dedupe]
"""
import argparse
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
MODELS = os.path.join(os.path.dirname(HERE), "models")

COVER_MOUNT_MARKER = "// ===================== cover mounted at z=160 =====================\n"
TAIL = """
// ===================== interference evaluation =====================
let housing_and_cover = boolean_intersect(base = housing, tool = cover);
"""

VARIANTS = {
    "nominal": {
        "output": "asm_interference_nominal.aether",
        # The cover's nominal spigot radius (same value as the part source, but
        # the original composition spelled it with four decimals).
        "substitutions": [("param spigot_r = 97.95mm;", "param spigot_r = 97.9500mm;")],
    },
    "injected": {
        "output": "asm_interference_injected.aether",
        # Enlarged spigot: 0.55 mm of diametral interference against the D196 seat.
        "substitutions": [("param spigot_r = 97.95mm;", "param spigot_r = 98.5000mm;")],
    },
}

_ATTR_ONLY = re.compile(r"^\s*@param\(")
_PARAM_ONLY = re.compile(r"^\s*param\s+([A-Za-z_]\w*)\s*=")
_PARAM_ANY = re.compile(r"^\s*(?:@param\([^)]*\)\s*)?param\s+([A-Za-z_]\w*)\s*=")


def read(name):
    with open(os.path.join(MODELS, name), "r", encoding="utf-8") as fh:
        return fh.read()


def _normalise_declaration(fragment):
    semicolon = fragment.find(";")
    if semicolon != -1:
        fragment = fragment[: semicolon + 1]
    return " ".join(fragment.split())


def dedupe_param_declarations(text, source="gbx_asm"):
    """Drop repeated identical ``param`` declarations; error on conflicting ones."""
    lines = text.split("\n")
    kept = []
    seen = {}
    index = 0
    while index < len(lines):
        line = lines[index]
        following = lines[index + 1] if index + 1 < len(lines) else ""
        consumed = 1
        name = None
        semantic = None
        raw = line

        if _ATTR_ONLY.match(line) and _PARAM_ONLY.match(following):
            name = _PARAM_ONLY.match(following).group(1)
            semantic = _normalise_declaration(line) + " " + _normalise_declaration(following)
            raw = line + "\n" + following
            consumed = 2
        elif _PARAM_ANY.match(line):
            name = _PARAM_ANY.match(line).group(1)
            semantic = _normalise_declaration(line)
        else:
            kept.append(line)
            index += 1
            continue

        if name in seen:
            previous_semantic, previous_raw = seen[name]
            if semantic != previous_semantic:
                raise SystemExit(
                    "%s: parameter '%s' is declared twice with DIFFERENT declarations:\n"
                    "  first : %s\n  second: %s" % (source, name, previous_raw, raw.strip())
                )
            index += consumed
            continue

        seen[name] = (semantic, raw.strip())
        kept.extend(lines[index : index + consumed])
        index += consumed

    return "\n".join(kept)


def compose(variant="nominal", dedupe=True):
    if variant not in VARIANTS:
        raise SystemExit("unknown variant '%s' (choose from %s)" % (variant, ", ".join(VARIANTS)))
    spec = VARIANTS[variant]
    text = read("gbx45_housing.aether") + "\n" + COVER_MOUNT_MARKER + read("gbx45_cover.aether") + TAIL
    anchors = [("param base_z = 0.0mm;", "param base_z = 160.0mm;")] + spec["substitutions"]
    for old, new in anchors:
        if text.count(old) != 1:
            raise SystemExit("%s: anchor %r occurs %d times (expected 1)" % (variant, old, text.count(old)))
        text = text.replace(old, new)
    if dedupe:
        text = dedupe_param_declarations(text, source="gen_gbx_asm.py[%s]" % variant)
    return text


def write(out_path, text):
    with open(out_path, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)
    print("wrote", out_path, len(text), "bytes")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--variant", choices=sorted(VARIANTS), default="nominal")
    parser.add_argument("--all", action="store_true", help="regenerate both variants into the model directory")
    parser.add_argument("--out", default=None, help="output path for a single variant")
    parser.add_argument(
        "--no-dedupe",
        action="store_true",
        help="emit the legacy composition (used to prove byte-compatibility with the pre-dedup files)",
    )
    args = parser.parse_args()

    if args.all:
        for variant in sorted(VARIANTS):
            write(os.path.join(MODELS, VARIANTS[variant]["output"]), compose(variant, dedupe=not args.no_dedupe))
        return

    out = args.out or os.path.join(MODELS, VARIANTS[args.variant]["output"])
    write(out, compose(args.variant, dedupe=not args.no_dedupe))


if __name__ == "__main__":
    main()
