# BL-002: real browser synchronisation

**Hypothesis.** Two real browser contexts running the real SiafuDB web build
(`@bundu/siafudb-web`, with GSP compiled to WebAssembly) converge through a real
`gsp-relay` after one goes offline, writes and reconnects, every time.

It also takes up the question BL-001 left open: is the Firefox rejoin timeout
(siafuDB/siafudb#73, one failure and one pass on the same commit) something that
comes back when the same commit is run many times?

This file and `plan.json` were committed before the first run.

**Implementation under test.** Checked out by revision in CI; nothing is copied
or mocked.

| Pin                 | siafuDB/siafudb | siafuDB/siafudb-gsp | Why                                    |
| ------------------- | --------------- | ------------------- | -------------------------------------- |
| `failing-commit`    | `9beee82c`      | `5455b11f`          | The exact commit and pins of #73       |
| `main-pinned-gsp`   | `79775a5d`      | `5455b11f`          | Current siafudb with the GSP it pins   |
| `main-upgraded-gsp` | `79775a5d`      | `a01ba1a3`          | Current siafudb with the upgraded GSP  |

The two GSP revisions differ in packaging, documentation and the declared
`rust-version`; no protocol or relay source file differs between them. The
upgraded pin is run because BL-001 asked for it, not because its code is
different.

**Method.** `.github/workflows/bl-002.yml` builds the WebAssembly package and
the relay once per pin with rustc 1.100.1, then runs the upstream suite
`packages/siafudb-web/test/e2e/sync.e2e.ts`, unmodified, over and over in fresh
processes: a new relay, new browser and new storage each time. `src/main.rs` (Rust)
starts the runs, never stops at a failure, never retries, keeps every report and
counts them. Timeouts are upstream's own.

**Sample.** 60 Firefox runs of the failing commit, and 30 runs per browser engine
for each of the other two pins: 240 runs.

**Expected.** All tests of the suite pass in every run.

**How a status is decided** (fixed before running), per pin and engine:

- _positive_: every planned run completed and every test passed;
- _negative_: at least one completed run had a failing test, unless the failure
  is shown to come from the harness or the runner;
- _inconclusive_: fewer runs completed than planned and none failed, or the
  failures are shown to come from the harness or the runner.

A run is complete when the suite wrote its report. A run without a report is
counted and listed as incomplete, never dropped.

**Limitations known in advance.**

- Two contexts of one browser on one machine, talking over loopback. "Offline" is
  Playwright's offline emulation, not a real radio link.
- Playwright's browser builds, headless, on GitHub-hosted x86_64 Linux. No phone,
  no Safari, no branded Chrome or Firefox.
- One suite of scripted scenarios with a handful of records.
- Passing N times bounds the failure rate; it does not show it is zero.
