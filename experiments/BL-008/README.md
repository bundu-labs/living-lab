# BL-008: OpenNTL adaptive communication

**Hypothesis.** OpenNTL (openNTL/ntl) adapts to degraded links: it delivers the same
synthetic payloads as a plain baseline under loss, delay and bandwidth caps, with
bounded overhead.

This file was committed before the first run.

**Implementation under test.** `ntl-net` and `ntl-core` from openNTL/ntl at
`d49a885103008bc5c8cc877635e52833811fe48f` (0.2.0-beta.1), pinned in `Cargo.toml`, with
default configuration and the in-memory store. Its transport at this revision is TCP.

**What the source says beforehand.** Reading the pinned revision: `ntl-net` never calls
the sender-side `RetryPolicy` that `ntl-core` defines, never dials a peer again after a
session ends, and changes nothing about sending in response to a link's loss or delay.
What it learns is which peer to prefer. With one peer there is nothing to choose
between. A negative result on interrupted links is therefore likely, and is worth
measuring rather than assuming.

**Method.** `src/main.rs` runs both ends in one process inside a network namespace;
`tc netem` shapes the loopback, MTU 1500, offloads off. 100 synthetic payloads of about
200 bytes are created, two a second. A run ends when all have arrived or 180 seconds
after the last was created. Five repetitions of every arm on every link.

| Link       | Delay each way | Loss | Rate       | Also                                            |
| ---------- | -------------- | ---- | ---------- | ----------------------------------------------- |
| `clean`    | none           | none | none       |                                                 |
| `3g`       | 100 ms         | 2%   | 1 Mbit/s   |                                                 |
| `2g`       | 300 ms         | 5%   | 128 kbit/s |                                                 |
| `harsh`    | 300 ms         | 15%  | 64 kbit/s  |                                                 |
| `blackout` | 300 ms         | 5%   | 128 kbit/s | nothing gets through from 10 s to 40 s          |
| `reset`    | 300 ms         | 5%   | 128 kbit/s | connections are reset and refused, 10 s to 15 s |

The arms:

- `ntl`: acknowledged signals, the runtime as it ships;
- `ntl-redial`: the same, and the application dials again when told the peer left;
- `http`: plain HTTP/1.1 posts on one kept-alive connection, one at a time. An
  unanswered post is repeated on a new connection, five attempts, waiting 1, 2, 4 and
  8 seconds between them. That is the budget of OpenNTL's own default `RetryPolicy`,
  without its random jitter.

Recorded for each run: payloads that arrived, payloads that arrived twice, time from
creation to arrival, and bytes on the wire in both directions.

**Two results, and how a status is decided.** One for poor links (`clean`, `3g`, `2g`,
`harsh`) and one for interrupted links (`blackout`, `reset`), each about `ntl` as it
ships:

- _positive_: on every link it delivers at least as many payloads as `http` in at least
  four of five repetitions, and its median bytes per payload are at most twice `http`'s;
- _negative_: on any link it delivers fewer than `http` in at least four of five
  repetitions, or needs more than twice the bytes;
- _inconclusive_: anything else, or the link could not be emulated.

`ntl-redial` is reported beside them and decides nothing.

**A second run, with OpenNTL's default delivery class.** Written while the first run was
going and before any of its records had been read. `ntl` asks for acknowledged delivery,
which is what a careful sender would choose. Reading the receiver's code again
(`Node::receive` in `ntl-core`) shows that an acknowledged signal which its activation gate
lets through at once is refused with `no_route` when the receiver has no further peer to
pass it to. With two nodes that is always so, and it can happen on a perfect link. The
first run then measures that rule as well as the link.

So the first run stands and is reported as it came out, and a second one, five
repetitions of every arm on the same links, separates the two:

- `http`: as before;
- `ntl-best-effort`: the runtime as it ships, with signals in its default class;
- `ntl-best-effort-redial`: the same, and the application dials again.

The same rule decides two more results, about `ntl-best-effort`. Best effort promises
nothing, so what it loses on an interrupted link is not a broken promise; it is still
what an application would lose.

**Limitations known in advance.**

- Emulated links on one machine. Real radio links lose packets in bursts and change speed.
- One sender, one receiver, one path: routing between several peers, which is what OpenNTL
  learns, is not exercised.
- Small payloads at a low rate. The two arms also differ in kind: OpenNTL signs every
  signal and does not wait for an answer; the baseline does neither.
- The baseline has no TLS, so its bytes are fewer than a real service's would be.
