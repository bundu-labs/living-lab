# AGENTS.md

Rules for AI-assisted contributions to `bundu-labs/living-lab`.

This file layers on the org-wide
[`bundu-labs/.github` AGENTS.md](https://github.com/bundu-labs/.github/blob/main/AGENTS.md),
which in turn mirrors the canonical doctrine in
[`nyuchi/.github`](https://github.com/nyuchi/.github/blob/main/AGENTS.md). Read
those first. Only what is specific to this laboratory is below; where the two
conflict, this file wins.

## What this repository is

The Bundu Living Laboratory publishes reproducible experiments. Read
[`CHARTER.md`](./CHARTER.md) before changing anything under `experiments/` or
`results/`.

## Rules specific to the laboratory

- **Honesty over outcome.** Record positive, negative and inconclusive results
  with the same care. Never delete or rewrite a published result to hide a
  failure; add a new result that references the earlier one.
- **No substitutes presented as evidence.** An experiment that claims to test a
  project implementation must pin that implementation by git revision. A mock
  or stub may exist as a test double, but it is labelled as one and never
  counts as evidence.
- **Synthetic data only.** No personal data, secrets, credentials or held-out
  benchmark tasks anywhere in the repository, results or demo.
- **Results are machine-readable.** Every result validates against the schema
  in `crates/living-lab-results` and carries source revision, environment,
  methodology, expected and observed outcomes, evidence and a status.
- **Rust first.** Anything built is Rust. The public site is Astro, with Node
  only as a build tool, and uses Mzizi tokens and components (no hardcoded
  colours or spacing).
- **Keep disk use low.** Build with `CARGO_PROFILE_DEV_DEBUG=0` and
  `CARGO_INCREMENTAL=0`, run one cargo build at a time and run `cargo clean`
  when finished.

## Pull requests

Conventional Commits titles, signed commits with a DCO sign-off, and a closing
keyword for the issue the change serves. Merge only when every required check
is green; never bypass checks or rulesets.
