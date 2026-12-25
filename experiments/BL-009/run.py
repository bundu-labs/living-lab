#!/usr/bin/env python3
"""Run both real native classifiers on identical, public synthetic fixtures.

No held-out Mzizi tasks, network requests, or model-token measurements.
The only generated code is a language-specific literal record/call wrapper.
"""
import argparse
import csv
import hashlib
import itertools
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
PIN = "52cc7c07680825d6a1ed1581df87f6eb3053f343"
FIELDS = ("nodes", "snapshots", "replay", "fork_free")


def load_cases():
    with (HERE / "fixtures.tsv").open(newline="") as source:
        cases = list(csv.DictReader(source, delimiter="\t"))
    assert len(cases) == 162
    assert len({c["id"] for c in cases}) == len(cases)
    actual = {(int(c["reliable"]), *(int(c[k]) for k in FIELDS)) for c in cases}
    assert actual == set(itertools.product((0, 1), *(range(3) for _ in FIELDS)))
    return cases


def execute(args, directory, evidence, label, env=None):
    result = subprocess.run(
        args, cwd=directory, env=env, capture_output=True, text=True, check=False
    )
    (evidence / f"{label}.stdout.txt").write_text(result.stdout)
    (evidence / f"{label}.stderr.txt").write_text(result.stderr)
    (evidence / f"{label}.exit.txt").write_text(f"{result.returncode}\n")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler-checkout", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    evidence = args.evidence.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    checkout = args.compiler_checkout.resolve()
    revision = subprocess.check_output(["git", "-C", checkout, "rev-parse", "HEAD"], text=True).strip()
    if revision != PIN:
        raise SystemExit(f"Expected pinned compiler revision {PIN}, got {revision}")
    dirty = subprocess.check_output(["git", "-C", checkout, "status", "--porcelain", "--", "compiler"], text=True)
    if dirty:
        raise SystemExit("Pinned compiler source is not clean")
    cases = load_cases()
    with tempfile.TemporaryDirectory(prefix="bl009-") as tmp:
        directory = Path(tmp)
        # Compiler crate stands alone and has zero dependencies. Copy ONLY its
        # public source, never benchmark folders or held-out tasks.
        compiler = directory / "compiler"
        shutil.copytree(checkout / "compiler", compiler, ignore=shutil.ignore_patterns("target"))
        env = os.environ.copy()
        env["CARGO_TARGET_DIR"] = str(directory / "compiler-target")
        env["MZ_CACHE_DIR"] = str(directory / "mz-cache")
        build = execute(
            ["cargo", "build", "--offline", "--features", "driver", "--bin", "mz-driver",
             "--manifest-path", str(compiler / "Cargo.toml")],
            directory, evidence, "compiler-build", env
        )
        if build.returncode:
            raise SystemExit("Pinned compiler build failed; see evidence")
        driver = directory / "compiler-target/debug/mz-driver"
        mz = (HERE / "classifier.mz").read_text() + "\n  fn main\n"
        rust = (HERE / "classifier.rs").read_text() + "\nfn main() {\n"
        for c in cases:
            reliable = "true" if c["reliable"] == "1" else "false"
            mz_fields = ", ".join(f"{k} = {c[k]}" for k in FIELDS)
            rust_fields = ", ".join(f"{k}: {c[k]}" for k in FIELDS)
            mz += f'    print(classify(observation(reliable = {reliable}, {mz_fields})))\n'
            rust += f'    println!("{{}}", classify(Observation {{ reliable: {reliable}, {rust_fields} }}));\n'
        mz += "  end fn main\nend program bl009\n"
        rust += "}\n"
        (directory / "classifier.mz").write_text(mz)
        (directory / "classifier.rs").write_text(rust)
        (evidence / "generated.mz.txt").write_text(mz)
        (evidence / "generated.rs.txt").write_text(rust)
        execute([driver, "harness", "version"], directory, evidence, "compiler-version", env)
        check = execute([driver, "check", "--agent", "classifier.mz"], directory, evidence, "mz-check", env)
        contract = execute([driver, "contract", "classifier.mz"], directory, evidence, "mz-contract", env)
        mz_run = execute([driver, "run", "classifier.mz"], directory, evidence, "mz-run", env)
        rust_build = execute(["rustc", "--edition=2024", "classifier.rs", "-o", "classifier"], directory, evidence, "rust-build")
        if rust_build.returncode:
            raise SystemExit("Handwritten Rust build failed; see evidence")
        rust_run = execute([directory / "classifier"], directory, evidence, "rust-run")
        expected = [c["expected"] for c in cases]
        m, r = mz_run.stdout.splitlines(), rust_run.stdout.splitlines()
        comparisons = []
        for i, c in enumerate(cases):
            mv = m[i] if i < len(m) else None
            rv = r[i] if i < len(r) else None
            comparisons.append({"id": c["id"], "expected": expected[i], "mzizi": mv, "rust": rv})
        summary = {
            "compiler_revision": revision,
            "fixture_sha256": hashlib.sha256((HERE / "fixtures.tsv").read_bytes()).hexdigest(),
            "cases": len(cases),
            "mzizi_correct": sum(c["mzizi"] == c["expected"] for c in comparisons),
            "rust_correct": sum(c["rust"] == c["expected"] for c in comparisons),
            "exact_output_match": mz_run.stdout == rust_run.stdout == "\n".join(expected) + "\n",
            "exit_codes": {"check": check.returncode, "contract": contract.returncode,
                           "mz_run": mz_run.returncode, "rust_run": rust_run.returncode},
            "authoring_tokens": None,
            "authoring_iterations": None,
            "competitive_result": "inconclusive",
            "comparisons": comparisons,
        }
        (evidence / "comparison.json").write_text(json.dumps(summary, indent=2) + "\n")
        print(json.dumps({k: v for k, v in summary.items() if k != "comparisons"}, indent=2))
        if not summary["exact_output_match"] or any(summary["exit_codes"].values()):
            raise SystemExit("Classifiers did not meet their contract; see exact evidence")


if __name__ == "__main__":
    main()
