# Security policy

This repository follows the
[`bundu-labs` security policy](https://github.com/bundu-labs/.github/blob/main/SECURITY.md).

**Do not** open a public issue, pull request or discussion for a suspected
vulnerability. Report it privately by either of these routes:

- Email <security@nyuchi.com>.
- Use GitHub private vulnerability reporting: the **Security** tab, then
  _Report a vulnerability_, on this repository.

We acknowledge reports within 3 business days and give an initial assessment
within 10 business days.

## Scope specific to the laboratory

In scope: the experiment runner, the results schema, the public site and its
two-browser demo relay, and the CI workflows.

The demo relay handles synthetic sessions only. If you find a way to make it
hold personal data, escape its session isolation or bypass its rate limits,
that is in scope and we want to hear about it.

Findings inside the third-party implementations that experiments pin (for
example SiafuDB) belong to those projects: report them to the owning
repository, not here.
