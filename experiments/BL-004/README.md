# BL-004: post-quantum encryption and integrity

**Hypothesis.** `age-hybrid` (ML-KEM-768 with X25519) encrypts and decrypts
synthetic payloads correctly, rejects damaged and truncated files, and fails
closed when someone tries to open or build a file with the classical key alone.

This file was committed before the first run.

**Implementation under test.** bundu-labs/age-hybrid at
`d201a00d308c5b6623d001f345cde19044ef3c77` (0.2.4), pinned in `Cargo.toml`.
GSP's ML-DSA-65 author signatures, the issue's second subject, are not tested here.

**Method.** `src/main.rs` runs every check, never stops at a failure and prints
one JSON record. `.github/workflows/experiments.yml` runs it in release mode, and
runs the implementation's own published test vectors (C2SP CCTV `age`) and its
exchange with Go `age` 1.3.2 at the same revision.

1. _Round trips_: 14 payload sizes from 0 bytes to 16 MiB, including one byte
   either side of the 64 KiB chunk, to one and to three recipients.
2. _Single-bit damage_: every bit of a small file (header, key material, nonce,
   payload and tag); in a three-chunk file, every bit of the first and last 32
   bytes of each chunk and of 2,000 positions spread through it.
3. _Truncation_: the small file cut at every length; the three-chunk file cut at
   and one byte either side of every chunk boundary.
4. _Rearranged files_: chunks swapped, dropped and repeated, bytes appended.
5. _Downgrade_: opening a hybrid file with an X25519 key and the reverse; asking
   the library to mix the two; and a file whose writer went round that rule, so
   that its header is valid and carries both.
6. _Measurements_, not claims: file overhead and time, hybrid next to X25519.

**Expected.** Every round trip returns the same bytes. Every damaged, cut or
rearranged file ends in an error, without a panic, and whatever was released
before the error is a true beginning of the original. Every downgrade is refused
by `decrypt` and `decrypt_exclusive`.

**How a status is decided.** _Positive_ if every check holds; _negative_ if any
does not; _inconclusive_ if the specification does not define the case or the
vectors could not be run.

**Limitations known in advance.**

- Passing says the tested behaviour is right. It never says the construction is
  secure: that needs cryptographic review, which this crate has not had from a
  human (its README says so).
- Keys and payloads are synthetic. Side channels, key storage and randomness are
  not tested.
- Times come from one shared CI machine and are not a benchmark of phones.
