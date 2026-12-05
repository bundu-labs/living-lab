# BL-001: offline convergence and restart

**Hypothesis.** Two real GSP replicas that diverge while disconnected, with one
restarted from its serialised state, converge to the same snapshot once they
exchange their queued operations, and replaying every relayed item a second
time changes nothing.

**Implementation under test.** `gsp-sync` from
[siafuDB/siafudb-gsp](https://github.com/siafuDB/siafudb-gsp) at revision
`a01ba1a3546833afcbed4a00694406f6a9757574` (the Rust 1.100 workspace baseline,
PR #8), pinned in `Cargo.toml` and `Cargo.lock`. No mock stands in for it.

**Source of the test.** siafuDB/siafudb-gsp#11, head
`4bd6e084349e4ab59ba22c6851afa04764925a44`. That PR's CI failed because
`cargo fmt --all --check` rejected the file, so its clippy and test steps never
ran there. Here the same test logic (rustfmt applied, nothing else) runs under
this repository's CI.

**Method.** `tests/offline_restart_convergence.rs`: create two replicas on one
graph, sync, write once on each side while offline, serialise and restore
replica B, push and pull through an in-memory relay, then replay all relayed
items and compare snapshots, cursors and fork flags.

**Expected.** Both replicas hold both nodes, snapshots are equal, a full replay
leaves snapshots and cursors unchanged and no replica reports a fork.

**What would be inconclusive.** A failure traceable to the harness (for
example a changed `gsp-sync` API after a pin bump) rather than to GSP, or a
result that is unstable between runs.

**Limitations.**

- The relay is a `Vec`; `gsp-relay`, HTTP, TLS and real latency are not
  exercised.
- No browser is involved. The browser-side behaviour is a separate matter, see
  the Firefox record below and BL-002.
- Keys are fixed test fixtures. This says nothing about post-quantum
  protection (BL-004).
- One scenario, deterministic. It shows the scenario converges, not that GSP
  converges in general.

## Related browser evidence (siafuDB/siafudb#73)

CI run 47548951494 on siafudb PR #72 (head `9beee82c`, GSP pinned at
`5455b11f86ddcf27c4bc4b618176a20578b4b726`): attempt 1, job "Web e2e
(firefox)", failed one of 24 tests, "a restored device that uploads before
reading the relay needs to rejoin, and loses none of its writes", with
`timed out waiting for: the rejoined device's writes to arrive`. The final
device status showed `connected: true`, `pendingUploads: 0` and
`pendingDownloads: 1`. Re-running the same run (attempt 2, same commit)
passed, including Firefox. WebKit and Chromium passed in both attempts. The
cause is not established; the failure is intermittent and unreproduced here.
Both attempts are recorded in `results/`.
