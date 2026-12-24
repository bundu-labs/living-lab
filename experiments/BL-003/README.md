# BL-003: Cell persistence and portability

**Hypothesis.** A synthetic Cell (siafuDB/cell, SPEC.md 0.1.0 draft) kept in a
`.cell` file and in a SiafuDB row has the same canonical bytes (RFC 8785) in both,
and moves between the two without loss.

This file was committed before the first run.

**Implementations under test**, pinned in `Cargo.toml`: siafuDB/cell at
`c0e301be9b4623c8e5d0526cc1da210373e10b14` and `siafudb-core` from siafuDB/siafudb
at `79775a5df1afa345221b9dccead12e6c5a2d4069` (native profile, file-backed). The Cell
specification is a proposed draft: the results describe the draft, not an adopted
standard.

**Method.** `src/main.rs` runs every check, never stops at a failure and prints one
JSON record; `.github/workflows/experiments.yml` runs it. There are 200 plain
synthetic cells and a set of awkward ones: long Markdown (1 MiB), several
languages, terms JSON-LD does not know, member names that sort differently in
UTF-8 and UTF-16, unusual numbers, control characters, text that looks like a
query, indented files, and a two-version chain.

There are four questions, and each gets its own result:

1. **As a node property.** SPEC.md describes "a node keyed by `@id`, holding the
   cell unchanged". Each cell goes file, database, database closed and reopened,
   exported snapshot, file. _Expected:_ the same bytes, canonical form and hash at
   every step, still valid and signed by the same key.
2. **Through the document call.** `SiafuDB::doc_insert` is the only call in the
   pinned revision that takes a JSON document. _Expected by the hypothesis:_ it
   takes a cell. Reading the source beforehand suggests that it will not, because
   it accepts only plain identifiers as member names and every cell has `@id`.
3. **Damage in transit** (an addition to the issue's plan, which names only
   truncation). A sealed cell cut at every length, and with every single bit
   flipped. _Expected:_ the cell is refused, or its hash or signature no longer
   checks.
4. **Where the draft does not decide.** The same name in two Unicode forms, and
   two whole numbers beyond 2^53. No outcome is expected, because the draft lists
   both as open decisions; what happens is recorded.

**How a status is decided.** Questions 1 to 3: _positive_ if every case holds,
_negative_ if any does not. Question 4 is _inconclusive_ by design: the draft
defines no right answer.

**Limitations known in advance.**

- One process on one machine: no second device, no sync, no browser build.
- No crash or power loss is simulated; the database is closed normally.
- There is no Cell adapter in the pinned SiafuDB. Question 1 stores the text of the
  cell as one property, as the draft describes; its fields cannot be queried there.

**Changed after the first run.** The first run (commit `d498f7f`) found single-bit
changes that still pass the check. The program was then extended to say which part of
the cell those changes touch. No check, case or expectation was altered.
