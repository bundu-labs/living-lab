# Contributing

This repository follows the
[`bundu-labs` contributing guide](https://github.com/bundu-labs/.github/blob/main/CONTRIBUTING.md)
and the canonical
[`nyuchi/.github` working agreement](https://github.com/nyuchi/.github/blob/main/CONTRIBUTING.md).
Read [`CHARTER.md`](./CHARTER.md) first.

## In short

- Branch from `main` using `<type>/<short-kebab-description>`.
- Conventional Commits for every commit and PR title.
- Signed commits and a DCO sign-off (`git commit -s`).
- Every PR names its issue with `Closes #N` or `Refs #N`.
- Merge only when every required check is green. Squash merge is the only
  merge method.

## Proposing an experiment

Open an experiment issue. It needs a hypothesis, the pinned implementation
and revision, the environment, the method, the expected outcome, and what an
inconclusive result would look like. Use synthetic data only.

## Running things locally

The workspace pins its Rust toolchain in `rust-toolchain.toml`. To keep disk
use low:

```sh
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo clean
```

## Results

Results are append-only. To correct a published result, add a new one that
references it; do not edit or delete the original.
