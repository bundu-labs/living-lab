# BL-009: Mzizi and handwritten Rust classify convergence observations

Tracking: [Lab #17](https://github.com/bundu-labs/living-lab/issues/17)
and [Mzizi #195](https://github.com/mzizi-dev/mzizi/issues/195).

## Hypothesis and contract

Both implementations accept the **same synthetic BL-001-inspired observation**
and classify it correctly as positive, negative or inconclusive. No actual
GSP network experiment is simulated by this classifier: BL-001 already
exercises convergence independently.

Each record has a reliable-harness bit and four observations: both offline
writes present, equal snapshots, replay leaves snapshots/cursors unchanged,
and no fork. Every observation is 0 (unknown), 1 (pass), or 2 (fail).

- Unreliable harness: inconclusive, regardless of recorded observations.
- Reliable, any verified invariant failure: negative.
- Reliable, all four invariants pass: positive.
- Reliable but incomplete observations with no verified failure: inconclusive.

The shared public TSV contains all 162 combinations (2 × 3⁴), with an
explicit expected classification for every row. The runner translates only
literal records and calls into the two languages. Both implementations
classify the inputs independently; neither reads the expected labels.

## Implementation under test

- Mzizi compiler source: `mzizi-dev/mzizi` at
  `52cc7c07680825d6a1ed1581df87f6eb3053f343`.
- Mzizi's own `mz-driver` binary, built from that pinned, dependency-free
  compiler crate. It exposes the same compiler command paths for `check`,
  `contract`, and native `run`. This experiment deliberately does not
  substitute a mock or the separately versioned installed `mz` CLI.
- Handwritten classifier: `classifier.rs` in this directory, built by
  `rustc --edition=2024`.
- The driver compiles Mzizi to native Rust and executes it. The fixture
  wrappers and exact stdout, stderr, exit codes and comparison are retained.

## Reproduce

Use Rust 1.100 or newer, Git and Python 3 (standard library only). Sparse
checkout the public compiler source at its exact pin; do not check out
benchmark directories.

```sh
git clone --filter=blob:none --sparse https://github.com/mzizi-dev/mzizi.git /tmp/bl009-mzizi
git -C /tmp/bl009-mzizi sparse-checkout set compiler
git -C /tmp/bl009-mzizi checkout --detach 52cc7c07680825d6a1ed1581df87f6eb3053f343
python3 experiments/BL-009/run.py \
  --compiler-checkout /tmp/bl009-mzizi --evidence /tmp/bl009-evidence
cargo run --locked -p living-lab-runner -- validate results/BL-009
```

The runner checks the source pin and clean compiler tree, builds in a
temporary directory, calls the actual compiler, and requires byte-for-byte
line sequence agreement with the expected fixture output (including
the exact case count). A failed build or unequal output must not be
represented as a successful classification result.

## Limits and separation

The exhaustive input space is a small synthetic classifier contract, not an
independent benchmark of language productivity. Its labels follow the
published rule rather than hidden or independent ground truth.

The authoring tasks were not independently randomized or metered. Comparable
model tokens, iterations, authoring time and escaped defects are **unmeasured**.
Compiler `contract` and `check` output are recorded verbatim; a zero-clause
contract report is not evidence that the classifier's semantics were proven.
The exact fixture outputs are the semantic test. Both implementations
were authored in the same session, so do not interpret equality as a finding
that either language makes better agents or produces fewer defects.

No held-out Phase 0 tasks are accessed or disclosed, and no claim is made
about Phase 0's kill criterion, UI or WASM lowering. Publish both functional
and competitive benchmark outcomes, including the latter's inconclusive result.
