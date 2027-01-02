# Living Laboratory charter

**Building infrastructure where your data stays yours**, grounded in Ubuntu:
_I am because we are_.

The Bundu Living Laboratory is the Bundu Foundation's open research
laboratory. It exists to test, in public, whether the technologies the Bundu
ecosystem builds on actually work, and to tell the truth about what we find.

## Principles

1. **Publish every outcome.** Positive, negative and inconclusive results are
   all published. A failed experiment is a contribution to the commons, not an
   embarrassment to bury.
2. **State the limitations.** Every result names what it does not show: the
   environment it ran in, the scale it was tried at and what was not tried.
3. **Evidence you can reproduce.** Each result carries the source revision of
   the implementation under test, the environment, the methodology, what was
   expected, what was observed and the raw evidence, so a stranger can run it
   again.
4. **Real implementations only.** We test the implementations the projects
   ship, pinned by git revision. Test doubles are labelled as such and are
   never offered as evidence.
5. **Failures stay visible.** When a fix lands, the earlier failing result is
   preserved and the new result references it.
6. **Solidarity and dignity.** We share what we learn, credit those whose work
   we test and do not use the laboratory to embarrass anyone.

## Boundaries

- No personal data. Experiments and the public demo use synthetic data only.
- No secrets or credentials in the repository, results or logs.
- No held-out benchmark tasks: anything that would invalidate a benchmark by
  being published stays out.
- Private repositories are not linked from public pages. Results about private
  work are published only after the owner of that work agrees.

## Outcomes

Each experiment ends in exactly one status.

- **positive**: the observed outcome matched the expectation.
- **negative**: the observed outcome contradicted the expectation, or the
  system failed the test.
- **inconclusive**: the experiment could not decide the question, for example
  because the environment was inadequate or the result was not stable.

## Governance

The laboratory is stewarded by the Bundu Foundation. Changes to this charter
need the repository owner's approval.
