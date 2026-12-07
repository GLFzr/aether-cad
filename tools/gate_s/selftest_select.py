#!/usr/bin/env python
"""Self-test for the WP-X1 build-expansion instrument changes (D-039 / D-045).

Covers the two additive pieces of the Gate-S instrument:

  * `model.case_builds` / `model.validate_build_fields` — the optional
    `also_builds` case field and its build-family de-duplication
    (`occt` is the same shipped binary as `default`);
  * `run.select_cases` — the selection filter built on top of it.

The corpus itself is also exercised: every shipped case must validate, the
frozen (no-`also_builds`) selection must be byte-identical to the v3 mapping,
and the corpus SHA helper must be deterministic.

Usage:
  python tools/gate_s/selftest_select.py            # all checks
  python tools/gate_s/selftest_select.py --corpus   # corpus checks only
"""
import argparse
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import model  # noqa: E402
import run  # noqa: E402

CASES_DIR = os.path.join(HERE, "cases")


def _expect_raise(fn, needle, label):
    try:
        fn()
    except ValueError as exc:
        assert needle in str(exc), "%s: error text %r lacks %r" % (label, str(exc), needle)
        return
    raise AssertionError("%s: expected ValueError containing %r" % (label, needle))


def v3_case_builds(case):
    """Frozen v3 mapping, re-implemented here as the backward-compat oracle."""
    if case.get("build") == "both":
        return ["analytic", "default"]
    return [case.get("build")]


def check_schema():
    # 1. backward compatibility: no `also_builds` -> frozen v3 mapping
    for build, expected in (("both", ["analytic", "default"]),
                            ("analytic", ["analytic"]),
                            ("default", ["default"]),
                            ("occt", ["occt"])):
        case = {"id": "t", "build": build}
        assert model.case_builds(case) == expected, (build, model.case_builds(case))
        assert v3_case_builds(case) == expected

    # 2. the additive field appends the extra build, primary build kept first
    case = {"id": "t", "build": "analytic", "also_builds": ["default"]}
    assert model.case_builds(case) == ["analytic", "default"], model.case_builds(case)
    model.validate_build_fields(case)

    # 3. `both` + also_builds already covered -> rejected (never run twice)
    _expect_raise(lambda: model.validate_build_fields(
        {"id": "t", "build": "both", "also_builds": ["default"]}),
        "redundant", "both+default")
    # 4. `default` + also_builds occt -> same build family -> rejected
    _expect_raise(lambda: model.validate_build_fields(
        {"id": "t", "build": "default", "also_builds": ["occt"]}),
        "redundant", "default+occt")
    # 5. unknown label fails closed
    _expect_raise(lambda: model.validate_build_fields(
        {"id": "t", "build": "analytic", "also_builds": ["shipped"]}),
        "unknown", "unknown-label")
    _expect_raise(lambda: model.validate_build_fields({"id": "t", "build": "parser"}),
                  "unknown build label", "unknown-primary")
    # 6. malformed container fails closed
    _expect_raise(lambda: model.validate_build_fields(
        {"id": "t", "build": "analytic", "also_builds": "default"}),
        "must be a list", "string-not-list")
    # 7. repeated family inside also_builds fails closed
    _expect_raise(lambda: model.validate_build_fields(
        {"id": "t", "build": "analytic", "also_builds": ["default", "occt"]}),
        "repeats build family", "dup-family")
    # 8. `case_builds` on an unvalidated case still de-duplicates by family
    loose = {"id": "t", "build": "analytic", "also_builds": ["default", "occt"]}
    assert model.case_builds(loose) == ["analytic", "default"], model.case_builds(loose)
    print("schema/expansion: OK")


def check_select():
    cases = [
        {"id": "plain-analytic", "build": "analytic", "mode": "fast"},
        {"id": "plain-default", "build": "default", "mode": "fast"},
        {"id": "plain-occt", "build": "occt", "mode": "fast"},
        {"id": "plain-both", "build": "both", "mode": "fast"},
        {"id": "multi", "build": "analytic", "also_builds": ["default"], "mode": "fast"},
        {"id": "slow", "build": "analytic", "also_builds": ["default"], "mode": "full"},
    ]

    def ids(**kwargs):
        return [(c["id"], builds) for c, builds in run.select_cases(cases, **kwargs)]

    assert ids(mode="fast", builds="default", ids="") == [
        ("plain-default", ["default"]),
        ("plain-occt", ["occt"]),
        ("plain-both", ["default"]),
        ("multi", ["default"]),
    ], ids(mode="fast", builds="default", ids="")
    assert ids(mode="fast", builds="analytic", ids="") == [
        ("plain-analytic", ["analytic"]),
        ("plain-both", ["analytic"]),
        ("multi", ["analytic"]),
    ], ids(mode="fast", builds="analytic", ids="")
    assert ids(mode="fast", builds="analytic,default", ids="multi") == [
        ("multi", ["analytic", "default"]),
    ], ids(mode="fast", builds="analytic,default", ids="multi")
    assert ids(mode="full", builds="default", ids="slow") == [("slow", ["default"])]
    assert ids(mode="fast", builds="default", ids="slow") == []
    # `--builds occt` still means the shipped binary (family dedupe)
    assert ids(mode="fast", builds="occt", ids="") == [
        ("plain-default", ["default"]),
        ("plain-occt", ["occt"]),
        ("plain-both", ["default"]),
        ("multi", ["default"]),
    ], ids(mode="fast", builds="occt", ids="")
    print("select_cases: OK")


def check_corpus():
    cases = model.load_cases(CASES_DIR)  # validates every case (fails closed)
    assert cases, "corpus is empty"
    for case in cases:
        # the frozen v3 selection must be unchanged for cases without the new field
        if not case.get("also_builds"):
            assert model.case_builds(case) == v3_case_builds(case), case["id"]
        else:
            assert model.case_builds(case)[0] in v3_case_builds(case), case["id"]
    sha1 = run.case_corpus_sha(CASES_DIR)
    sha2 = run.case_corpus_sha(CASES_DIR)
    assert sha1 == sha2 and len(sha1) == 64, (sha1, sha2)
    tagged = [c["id"] for c in cases if c.get("also_builds")]
    print("corpus: OK (%d cases, %d with also_builds, sha256=%s)"
          % (len(cases), len(tagged), sha1[:16]))
    return sha1


def main(argv=None):
    parser = argparse.ArgumentParser(description="Gate-S build-expansion self-test")
    parser.add_argument("--corpus", action="store_true",
                        help="run only the corpus checks")
    args = parser.parse_args(argv)
    if not args.corpus:
        check_schema()
        check_select()
    check_corpus()
    print("selftest_select: ALL OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
