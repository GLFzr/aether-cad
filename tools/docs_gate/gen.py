#!/usr/bin/env python
"""Render the AUTO number blocks into the documents (WP-S13).

The numbers are computed from committed measurement artifacts (see
`evidence.py`); this script only writes them into the marked blocks.  It is
idempotent: running it twice writes nothing the second time.

Usage:
    python tools/docs_gate/gen.py            # write blocks into docs
    python tools/docs_gate/gen.py --dry-run  # show what would change
"""

from __future__ import annotations

import argparse
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import blocks as blocks_mod          # noqa: E402
import evidence as evidence_mod      # noqa: E402


def main(argv=None):
    evidence_mod.force_utf8_stdout()
    parser = argparse.ArgumentParser(description="WP-S13 AUTO block generator")
    parser.add_argument("--dry-run", action="store_true", help="只打印，不写文件")
    args = parser.parse_args(argv)

    ev = evidence_mod.collect()
    if ev.errors:
        print("gen.py: 证据有致命错误，拒绝生成（宁可不写，不写错）:")
        for error in ev.errors:
            print("  [ERROR] " + error)
        return 1
    for warning in ev.warnings:
        print("[WARN] " + warning)

    docs = blocks_mod.read_all_docs()
    changed_total = 0
    for rel, text in docs.items():
        try:
            found = blocks_mod.parse_blocks(text, rel)
        except blocks_mod.BlockError as exc:
            print(f"gen.py: {exc}")
            return 1
        if not found:
            continue
        specs = {block_id: blocks_mod.BLOCKS[block_id] for block_id in found}
        try:
            rendered = blocks_mod.render_blocks(specs, ev.facts)
        except blocks_mod.BlockError as exc:
            print(f"gen.py: {exc}")
            return 1
        updated = blocks_mod.apply_rendered(text, found, rendered)
        changed = updated != text
        print(f"[{'更新' if changed else '无变化'}] {rel}: "
              + ", ".join(f"AUTO:{block_id}" for block_id in sorted(found)))
        if changed:
            changed_total += 1
            if not args.dry_run:
                blocks_mod.write_doc(rel, updated)
    if args.dry_run:
        print(f"dry-run: {changed_total} 个文件将被更新（未写入）")
    else:
        print(f"完成：{changed_total} 个文件被更新")
    return 0


if __name__ == "__main__":
    sys.exit(main())
