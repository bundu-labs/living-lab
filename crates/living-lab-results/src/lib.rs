//! Versioned results schema for the Bundu Living Laboratory.
//!
//! Every experiment ends in exactly one [`Status`]: positive, negative or
//! inconclusive. A result records the source revision of each implementation
//! under test, the environment, the methodology, the expected and observed
//! outcomes and the evidence. Results are append-only: a correction is a new
//! result that names the earlier one in [`ExperimentResult::supersedes`].

use schemars::{JsonSchema, schema_for};
use serde::{Deserialize, Serialize};

/// Current schema version. Bump the major only for breaking changes.
pub const SCHEMA_VERSION: &str = "1.0.0";

/// Outcome of an experiment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// The observed outcome matched the expectation.
    Positive,
    /// The observed outcome contradicted the expectation, or the system failed.
    Negative,
    /// The experiment could not decide the question.
    Inconclusive,
}

/// One implementation under test, pinned by git revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceRevision {
    /// Repository, as `owner/name`.
    #[schemars(regex(pattern = r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$"))]
    pub repository: String,
    /// Full 40-hex git commit revision.
    #[schemars(regex(pattern = r"^[0-9a-f]{40}$"))]
    pub revision: String,
    /// Human description of what this revision is (branch, PR, tag).
    pub description: String,
}

/// Where an experiment ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Environment {
    /// Operating system, for example `ubuntu-24.04`.
    pub os: String,
    /// CPU architecture, for example `x86_64`.
    pub arch: String,
    /// Toolchain, for example `rustc 1.100.0`.
    pub toolchain: String,
    /// Browser name and version, when a browser was part of the experiment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<String>,
    /// Free-form notes about the environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// A piece of raw evidence backing the observation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    /// Kind of evidence: `log`, `ci-run`, `artifact`, `screenshot`, `issue`.
    pub kind: String,
    /// Link or repository-relative path.
    pub location: String,
    /// What this evidence shows.
    pub description: String,
    /// Lowercase hex SHA-256 of the artifact, when it is a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^[0-9a-f]{64}$"))]
    pub sha256: Option<String>,
}

/// A complete experiment result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExperimentResult {
    /// Schema version this document conforms to.
    #[schemars(regex(pattern = r"^1\.[0-9]+\.[0-9]+$"))]
    pub schema_version: String,
    /// Experiment id, for example `BL-001`.
    #[schemars(regex(pattern = r"^BL-[0-9]{3}$"))]
    pub experiment: String,
    /// Unique run id, for example `BL-001-2026-12-06-a`.
    #[schemars(regex(pattern = r"^BL-[0-9]{3}-[0-9A-Za-z.-]+$"))]
    pub run_id: String,
    /// Short title.
    pub title: String,
    /// RFC 3339 timestamp of the run.
    pub run_at: String,
    /// Outcome.
    pub status: Status,
    /// Implementations under test, pinned by revision. Never empty.
    #[schemars(length(min = 1))]
    pub source_revisions: Vec<SourceRevision>,
    /// Where it ran.
    pub environment: Environment,
    /// How the experiment was done, in enough detail to repeat it.
    pub methodology: String,
    /// What we expected to observe.
    pub expected: String,
    /// What we observed.
    pub observed: String,
    /// Raw evidence. Never empty.
    #[schemars(length(min = 1))]
    pub evidence: Vec<Evidence>,
    /// What this result does not show.
    #[schemars(length(min = 1))]
    pub limitations: Vec<String>,
    /// Run ids of earlier results this one follows up or corrects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supersedes: Vec<String>,
    /// Must be true: laboratory data is always synthetic.
    pub synthetic_data_only: bool,
}

/// The JSON Schema for [`ExperimentResult`], pretty-printed with a trailing newline.
pub fn schema_json() -> String {
    let schema = schema_for!(ExperimentResult);
    let mut out = serde_json::to_string_pretty(&schema).unwrap_or_default();
    out.push('\n');
    out
}

/// Whether `committed` is the same JSON document as the schema generated from
/// the Rust types. Compared as parsed JSON so formatting (oxfmt) does not matter.
pub fn schema_matches(committed: &str) -> bool {
    let generated: Result<serde_json::Value, _> = serde_json::from_str(&schema_json());
    let committed: Result<serde_json::Value, _> = serde_json::from_str(committed);
    matches!((generated, committed), (Ok(a), Ok(b)) if a == b)
}

/// Problems found while validating a result document.
#[derive(Debug, PartialEq, Eq)]
pub struct ValidationError(pub Vec<String>);

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.join("; "))
    }
}

impl std::error::Error for ValidationError {}

/// Validate a JSON document against the schema and the rules the schema
/// cannot express (synthetic data flag, status/observation consistency).
pub fn validate(document: &serde_json::Value) -> Result<ExperimentResult, ValidationError> {
    let schema = serde_json::to_value(schema_for!(ExperimentResult))
        .map_err(|e| ValidationError(vec![e.to_string()]))?;
    let validator =
        jsonschema::validator_for(&schema).map_err(|e| ValidationError(vec![e.to_string()]))?;
    let mut problems: Vec<String> = validator
        .iter_errors(document)
        .map(|e| format!("{}: {e}", e.instance_path()))
        .collect();
    let parsed: Option<ExperimentResult> = serde_json::from_value(document.clone()).ok();
    match &parsed {
        Some(r) => {
            if !r.synthetic_data_only {
                problems.push("synthetic_data_only must be true".into());
            }
            if r.observed.trim().is_empty() || r.expected.trim().is_empty() {
                problems.push("expected and observed must not be empty".into());
            }
        }
        None if problems.is_empty() => problems.push("document does not parse".into()),
        None => {}
    }
    match (problems.is_empty(), parsed) {
        (true, Some(r)) => Ok(r),
        _ => Err(ValidationError(problems)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> serde_json::Value {
        serde_json::json!({
            "schema_version": "1.0.0",
            "experiment": "BL-000",
            "run_id": "BL-000-test",
            "title": "Schema self-test (test fixture, not an experiment)",
            "run_at": "2026-12-06T00:00:00Z",
            "status": "inconclusive",
            "source_revisions": [{
                "repository": "bundu-labs/living-lab",
                "revision": "0123456789abcdef0123456789abcdef01234567",
                "description": "test fixture"
            }],
            "environment": {"os": "test", "arch": "test", "toolchain": "test"},
            "methodology": "Validate the schema itself.",
            "expected": "The document validates.",
            "observed": "The document validated.",
            "evidence": [{"kind": "log", "location": "tests", "description": "unit test"}],
            "limitations": ["Not an experiment."],
            "synthetic_data_only": true
        })
    }

    #[test]
    fn valid_document_passes() {
        assert!(validate(&sample()).is_ok());
    }

    #[test]
    fn missing_evidence_fails() {
        let mut doc = sample();
        doc["evidence"] = serde_json::json!([]);
        assert!(validate(&doc).is_err());
    }

    #[test]
    fn unpinned_revision_fails() {
        let mut doc = sample();
        doc["source_revisions"][0]["revision"] = serde_json::json!("main");
        assert!(validate(&doc).is_err());
    }

    #[test]
    fn non_synthetic_fails() {
        let mut doc = sample();
        doc["synthetic_data_only"] = serde_json::json!(false);
        assert!(validate(&doc).is_err());
    }

    #[test]
    fn unknown_status_fails() {
        let mut doc = sample();
        doc["status"] = serde_json::json!("passed");
        assert!(validate(&doc).is_err());
    }

    #[test]
    fn committed_schema_is_current() {
        let committed = include_str!("../../../schemas/experiment-result.v1.schema.json");
        assert!(
            schema_matches(committed),
            "regenerate with: cargo run -p living-lab-runner -- schema, then format with oxfmt"
        );
    }
}
