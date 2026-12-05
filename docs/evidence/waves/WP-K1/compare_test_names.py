"""Compare the current WP-K1 test-name sets with the W1 baseline lists.

Both cargo outputs are parsed into (binary, [test names]) blocks:

* W1 ``list_default.now`` / ``list_occt.now`` are ``cargo test -- --list`` dumps
  (``     Running <desc> (<exe>)`` followed by ``name: test`` lines);
* the WP-K1 logs are normal ``cargo test`` runs (``     Running <desc> (<exe>)``
  followed by ``test NAME ... ok`` lines).

Each pair is compared for **one** crate (the crate that the run exercised):

* ``default`` / ``kernel_occt`` runs exercise ``aether-kernel`` (its integration
  test files are listed in ``KERNEL_FILES``);
* the ``occt`` run exercises ``aether-kernel-occt`` (``OCCT_FILES``).

``wp_k1_selector`` exists in both crates, so the expected crate is supplied per
pair instead of guessed. Exit code 0 only when every W1-baseline test name of that
crate still exists; additions are printed (the red commit already contains WP-S3's
one added OCCT test, so 3 additions are expected against the older W1 baseline).
"""

import re
import sys

KERNEL_FILES = {
    "analytic_shell",
    "auto_kernel",
    "boolean_determinism",
    "brep_ssi_suite",
    "exact_boolean_multiaxis",
    "sdf_surface_nets",
    "shell_export_honesty",
    "step_ap242_roundtrip",
    "wp_s3_convexity",
    "wp_s5_draft_angle",
    "wp_k1_selector",
}
OCCT_FILES = {
    "boolean_step",
    "fatal_defects",
    "mesh_metadata",
    "primitives",
    "selector",
    "send_sync",
    "watertight",
    "wp_s3_box_hole_convexity",
    "wp_k1_selector",
}


def crate_of(desc, exe, expected):
    """Return 'kernel', 'occt' or None for a `Running` block."""
    exe_name = re.split(r"[\\/]", exe)[-1]
    if "unittests src\\lib.rs" in desc or "unittests src/lib.rs" in desc:
        if exe_name.startswith("aether_kernel_occt-"):
            return "occt"
        if exe_name.startswith("aether_kernel-"):
            return "kernel"
        return None
    stem = re.split(r"[\\/]", desc)[-1].split(".")[0].strip()
    # `wp_k1_selector.rs` exists in both crates; the run under comparison exercised exactly one of
    # them, so it belongs to the expected crate.
    if stem == "wp_k1_selector":
        return expected
    if stem in KERNEL_FILES:
        return "kernel"
    if stem in OCCT_FILES:
        return "occt"
    return None


def parse_blocks(path):
    blocks = []
    desc = exe = None
    names = []
    try:
        content = open(path, encoding="utf-8", errors="replace").read()
    except OSError as exc:
        print(f"MISSING {path}: {exc}")
        return []
    for raw in content.splitlines():
        line = raw.rstrip()
        match = re.match(r"\s+Running (.+?) \((.+?)\)\s*$", line)
        if match:
            if desc is not None:
                blocks.append((desc, exe, names))
            desc, exe, names = match.group(1), match.group(2), []
            continue
        if desc is None:
            continue
        listed = re.match(r"^(.+?): test$", line)
        if listed:
            names.append(listed.group(1).strip())
            continue
        ran = re.match(r"^test (\S+) \.\.\. (?:ok|FAILED|ignored)$", line)
        if ran:
            names.append(ran.group(1))
    if desc is not None:
        blocks.append((desc, exe, names))
    return blocks


def collect(path, wanted):
    names = set()
    for desc, exe, block_names in parse_blocks(path):
        if crate_of(desc, exe, wanted) == wanted:
            names.update(block_names)
    return names


def main():
    ok = True
    for arg in sys.argv[1:]:
        label, spec = arg.split("=", 1)
        baseline_path, current_path, crate = spec.split(",", 2)
        baseline = collect(baseline_path, crate)
        current = collect(current_path, crate)
        gone = baseline - current
        added = current - baseline
        print(f"[{label}] crate={crate} baseline={len(baseline)} current={len(current)} "
              f"missing={len(gone)} added={len(added)}")
        if gone:
            ok = False
            for name in sorted(gone):
                print(f"[{label}]   MISSING: {name}")
        for name in sorted(added):
            print(f"[{label}]   added: {name}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
