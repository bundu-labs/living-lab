# Results

Versioned, machine-readable results, one JSON file per run, validated against
`schemas/experiment-result.v1.schema.json` in CI. Results are append-only: a
correction is a new result that lists the earlier run in `supersedes`.

No result exists until an experiment has actually run.
