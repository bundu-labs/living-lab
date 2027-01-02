# Bundu Living Laboratory

**Building infrastructure where your data stays yours.**

Public reproducible research grounded in Ubuntu. Publish positive, negative and inconclusive results using synthetic data and pinned implementations.

Public home: <https://lab.bundu.org>. Results are machine-readable JSON under `results/`, validated against `schemas/experiment-result.v1.schema.json`.

## Experiments

Every experiment has a tracking issue; results are published whatever they show.

- BL-001: [offline convergence and restart](experiments/BL-001/README.md). Published: native replica positive; one Firefox failure, recorded negative, that has not come back in 120 more runs, assessed inconclusive.
- BL-002: [real browser synchronisation](experiments/BL-002/README.md). 240 runs of the upstream browser suite.
- BL-003: [Cell persistence and portability](experiments/BL-003/README.md). A synthetic Cell between a file and a SiafuDB row.
- BL-004: [post-quantum encryption and integrity](experiments/BL-004/README.md). Round trips, damage and downgrades.
- BL-008: [OpenNTL adaptive communication](experiments/BL-008/README.md). OpenNTL next to plain HTTP on emulated poor and interrupted links.
- BL-010: [Neural memory and GSP over OpenNTL](experiments/BL-010/README.md). Real compiled policy, sealed graph memory, local replica reconnect and real GSP relay; [tracking issue #40](https://github.com/bundu-labs/living-lab/issues/40). Future main-branch or manually dispatched result runs publish append-only [evidence releases](https://github.com/bundu-labs/living-lab/releases), including negative and inconclusive results.
- BL-005, BL-006, BL-007 and BL-009: described in issues #13, #14, #15 and #17. No results until they have run.

The interactive two-browser demo is not live yet (see issue #5).

## The site, in Rust

Every page of lab.bundu.org is rendered in Rust (`server/src/pages.rs`), framed in Mzizi's docs shell through `bundu-site`, the frame standards.bundu.org and vocab.bundu.org share: the vertical mineral strip, the Bundu mark, a sidebar of the laboratory and its register, and a footer with the keyboard help. `server/` serves them natively (axum, the container in `Dockerfile`) and runs BL-001 on request.

lab.bundu.org is served by the Cloudflare Worker in `workers/site`, from the same Rust code (issue #50). Only a minor or major release changes it: see `workers/README.md`.

The workspace is pinned to Rust 1.100.0. No experiment is considered passed without recorded evidence.
