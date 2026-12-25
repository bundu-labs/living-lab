# BL-010 — a bounded neural loop

## Hypothesis

A synthetic observation crosses two real OpenNTL runtimes; a compiled Mzizi
policy decides whether its sealed Cell can enter SiafuDB's memory graph; an
application outcome returns to the origin only after reopening and verifying
committed memory. This is a falsifiable foundation for a device/cloud replica,
not a claim to reproduce a biological brain.

## Pre-registered checks

Four fixed boundary scores (0, 49, 50, 100) must match the Rust oracle. Signed
NTL TCP signals and feedback must match the originating identifier and payload.
Expect eight cases: below threshold rejected, first valid Cell committed,
identical Cell replay idempotent, conflicting signed Cell rejected, tamper
rejected, unauthorized owner rejected, impossible database path produces no
durable confirmation, second valid Cell committed after the failure. Final graph
count must equal two. Reopen and compare sealed bytes, canonical hash and
trusted-owner proof before returning an application success. Preserve all
failures; if any component cannot run, the outcome is inconclusive; an observed
contradiction is negative. NTL receipts are hop-local; they cannot establish
persistence; the application signal supplies its own correlated outcome.

## Pinned sources

- SiafuDB `79775a5df1afa345221b9dccead12e6c5a2d4069`
- Cell `c0e301be9b4623c8e5d0526cc1da210373e10b14`
- OpenNTL (`siafuDB/ntl`, transferred from `openNTL/ntl`)
  `d49a885103008bc5c8cc877635e52833811fe48f`
- Mzizi `52cc7c07680825d6a1ed1581df87f6eb3053f343`

Rust 1.100. Synthetic data only. No production credentials, no remote
application services. Mzizi currently compiles a fixed-fixture pure program to
Rust; the probe consumes that actual output. It is not a dynamic host binding,
nor BL-009's held-out language comparison or the Phase 0 kill criterion. GSP
replication is separate: the next gate must connect actual GSP mutation/receipt
semantics to NTL, test two replicas across real disconnect/reconnect and
crash/restart, and reject divergence rather than mock a bridge. Existing BL-002
browser evidence is not evidence for that bridge. Kuzu is only a capability
reference; no runtime dependency or code copied.

## Reproduce

From an exact clean checkout of the Mzizi revision above, build
`cargo +1.100.0 build -p mzizi-lang-compiler --features driver --bin mz-driver`.
Use the resulting driver to run `admission.mz` with stdout captured into
`policy.txt` (stderr retained). From this directory use
`cargo +1.100.0 run --locked -- policy.txt` and retain the full JSON. No fake
output is accepted. `bounded_loop_passed` is the assertion, not the process exit
code. Evaluate status from raw evidence, record source revisions and real
environment, and keep positive, negative and inconclusive runs.

## Stage 2 — actual cut and replay between two local replicas

After stage 1, pre-register a second bounded gate: create independent persistent
device and cloud graphs connected over an actual local TCP proxy. Break the
established connection by closing the proxy socket and confirm both runtimes
report no peers. Commit a sealed Cell and an outbox flag to the device in one
graph write while disconnected; it must survive closing and reopening, and cloud
must remain empty. Establish a new TCP connection, resend the persisted Cell,
and receive the cloud's verified commit response. Deliberately retain the
pending flag to simulate losing the application acknowledgement, then resend it;
cloud must return duplicate and preserve exactly one record. Clear outbox only
on the correlated successful replay acknowledgement, reopen both graphs, and
compare signed content and counts. This tests a minimal experimental
application-level bridge, not existing GSPN, production delivery guarantees,
abrupt process kill, concurrent multi-writer merge, WAN/cloud infrastructure or
real device hardware. Record any failure and retain stage 1 separately.

## Stage 3 — transport bridge for real GSP frames

Pre-register: transport canonical CBOR Push, Pull, Ack and Batch frames through
targeted signed NTL messages between two replica nodes and a relay node. Use the
actual pinned GSP relay core with a real Fsync::Always directory store, not an
imitation. Reopen the relay after a successful push whose ACK is intentionally
not applied; repeat the same frame and require identical relay cursor
(deduplicated). Pull at the other replica, independently commit a second
synthetic sealed Cell, sync both ways, reopen snapshots, and compare exactly two
verified Cells with zero outstanding outbox/pending and no
dropped/skipped/rejected ops. Assert the marker is absent in the sealed
transport frame and relay files; do not call this an audit. Preprovision relay
authorization from the fixture's pairing token out of band, associated with
expected NTL peer identity; this is _not_ production GSPN authentication or a
claim that all NTL signals are encrypted. No keys or pairing code in logs. This
tests a narrow bridge over a local transport, not a production protocol adapter
nor real hardware/cloud.

GSP revision `5455b11f86ddcf27c4bc4b618176a20578b4b726` is exactly the SiafuDB
pin. Run `cargo +1.100.0 run --locked --bin gsp_bridge`. Retain the full JSON;
evaluate `passed`.
