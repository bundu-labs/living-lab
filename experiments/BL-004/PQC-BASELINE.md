# BL-004 qualification plan — 2026-12-27

Post-quantum protection is the minimum for new writes, replication, identity
and recovery. A hybrid must require its PQ component. Classical-only fixtures
are negative controls or isolated historical imports, never an online fallback.
Unknown suites or missing evidence block qualification. This plan does not
assert that Cell or GSP has passed.

## Standards and implementation boundaries

- [FIPS 203](https://csrc.nist.gov/pubs/fips/203/final) ML-KEM-768 and
  [SP 800-227](https://csrc.nist.gov/pubs/sp/800/227/final) for key establishment.
  BL-004 uses the pinned [age hybrid format](https://age-encryption.org/v1)
  and Go age 1.3.2 interoperability. Preserve the format's own payload protection.
- [FIPS 204](https://csrc.nist.gov/pubs/fips/204/final) ML-DSA-65 for author,
  authority transitions and durable commit signatures. Require an independently
  trusted key, current scope and epoch. [RFC 9964](https://www.rfc-editor.org/rfc/rfc9964.html)
  for JOSE/COSE interchange. [RFC 8785](https://www.rfc-editor.org/rfc/rfc8785.html)
  for Cell JSON only. Preserve canonical GSP bytes.
- [RFC 10024](https://www.rfc-editor.org/rfc/rfc10024.html) X25519MLKEM768
  when using TLS 1.3. Verify negotiated group independently of peer authentication.
- [NIST CSWP 39 update 1](https://doi.org/10.6028/NIST.CSWP.39-upd1)
  guides versioning, retirement and migration. Pin providers and record actual
  negotiated algorithms, build features, target, error counts and resource use.

## Reproduction and limits

Use the locked release command in README. On the existing pinned age-hybrid
revision run five lengths (0, 160, 65535, 65536, 65537), two independently sealed
recipient sets (A+B then C+B), three readers each. All 30 outcomes must match.
Excluded readers must return an error with zero output. Retained B must recover
exact bytes in both. A can still read its original snapshot. This tests resealing,
never erasure, Cell ownership transfer or historical revocation. Compare raw
overhead and round-trip timings with the isolated X25519 control.

## Separate qualification required

Compare Syncthing untrusted storage for metadata exposure and offline restore,
Automerge for concurrent editing over ordered reliable streams, and Go age for
file interoperability. Report software versions and comparable inputs. Never
score a missing implementation as a pass. Run three replicas with stale epochs,
revoked authors, interrupted writes and lost commit confirmations. Require
zero stale authorizations, identical reopened state for authorized peers and
zero duplicate durable effects. A transport receipt alone cannot establish commit.
