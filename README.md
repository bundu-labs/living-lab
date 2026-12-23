# Bundu Living Laboratory

**Building for a world beyond Web3.**

Public reproducible research grounded in Ubuntu. Publish positive, negative and inconclusive results using synthetic data and pinned implementations.

Public home: <https://lab.bundu.org>. Results are machine-readable JSON under `results/`, validated against `schemas/experiment-result.v1.schema.json`.

## Experiments

Every experiment has a tracking issue; results are published whatever they show.

- BL-001: [offline convergence and restart](experiments/BL-001/README.md). Published: native replica positive, Firefox failure recorded negative and assessed inconclusive.
- BL-002 to BL-009: specified in issues #10 to #17 (real browser sync, Cell, post-quantum, lifecycle, Memory, Honeycomb, OpenNTL, Mzizi). No results until they have run.

The interactive two-browser demo is not live yet (see issue #5).

## The site, in Rust

Every page of lab.bundu.org is rendered in Rust (`server/src/pages.rs`), framed in Mzizi's docs shell through `bundu-site`, the frame standards.bundu.org and vocab.bundu.org share: the vertical mineral strip, the Bundu mark, a sidebar of the laboratory and its register, and a footer with the keyboard help. `server/` serves them natively (axum, the container in `Dockerfile`) and runs BL-001 on request.

The Astro site in `site/` still serves lab.bundu.org until the native server passes its checks and lab.bundu.org is cut over to it (issue #22).

The workspace is pinned to Rust 1.100.0. No experiment is considered passed without recorded evidence.
