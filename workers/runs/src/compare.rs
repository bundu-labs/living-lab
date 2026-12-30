//! Does a visitor's run say the same as the published one? A successful exit, counts and sizes
//! decide. Times never do: they change with the machine.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What the comparison came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    /// The test exited successfully and every check has the same counts and file sizes.
    Matches,
    /// The test returned a record but failed to exit successfully or something differs.
    Differs,
    /// No exit status or no usable record, so there is no conclusive result.
    NoResult,
}

/// One check, in both runs. `None` where a run has no such check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    /// The check's name.
    pub check: String,
    /// Cases held, of cases tried, in the published run.
    pub published: Option<(u64, u64)>,
    /// Cases held, of cases tried, in this run.
    pub yours: Option<(u64, u64)>,
}

fn counts(record: &Value) -> Option<Vec<(String, (u64, u64))>> {
    record["checks"]
        .as_array()?
        .iter()
        .map(|c| {
            Some((
                c["check"].as_str()?.to_owned(),
                (c["held"].as_u64()?, c["cases"].as_u64()?),
            ))
        })
        .collect()
}

/// Compares the result and exit status with the published run. Preserve the comparison rows
/// even when the run did not finish or exited unsuccessfully.
#[must_use]
pub fn compare(published: &str, yours: &str, exit_code: Option<i32>) -> (Verdict, Vec<Row>) {
    let read = |text: &str| {
        let record: Value = serde_json::from_str(text).ok()?;
        Some((counts(&record)?, record))
    };
    let Some((theirs, published)) = read(published) else {
        return (Verdict::NoResult, Vec::new());
    };
    let mine = read(yours);
    let (yours, record) = mine.unwrap_or_default();
    let mut rows: Vec<Row> = theirs
        .iter()
        .map(|(check, n)| Row {
            check: check.clone(),
            published: Some(*n),
            yours: yours.iter().find(|(c, _)| c == check).map(|(_, n)| *n),
        })
        .collect();
    rows.extend(
        yours
            .iter()
            .filter(|(c, _)| !theirs.iter().any(|(t, _)| t == c))
            .map(|(check, n)| Row {
                check: check.clone(),
                published: None,
                yours: Some(*n),
            }),
    );
    let verdict = if exit_code.is_none() || record.is_null() {
        Verdict::NoResult
    } else if exit_code == Some(0)
        && yours == theirs
        && record["every_check_held"] == published["every_check_held"]
        && record["measurements"]["overhead"] == published["measurements"]["overhead"]
    {
        Verdict::Matches
    } else {
        Verdict::Differs
    };
    (verdict, rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUBLISHED: &str = crate::tests_open::OPEN[0].published_output;

    #[test]
    fn the_same_counts_match_whatever_the_times_were() {
        let mut slower: Value = serde_json::from_str(PUBLISHED).unwrap();
        slower["measurements"]["time"][0]["encrypt_median_us"] = 9_999.into();
        let (verdict, rows) = compare(PUBLISHED, &slower.to_string(), Some(0));
        assert_eq!(verdict, Verdict::Matches);
        assert_eq!(rows.len(), 6);
        assert!(rows.iter().all(|r| r.published == r.yours));
    }

    #[test]
    fn a_broken_case_a_missing_check_or_another_file_size_differs() {
        let published: Value = serde_json::from_str(PUBLISHED).unwrap();
        let mut broken = published.clone();
        broken["checks"][1]["held"] = 19_204.into();
        let mut missing = published.clone();
        missing["checks"].as_array_mut().unwrap().pop();
        let mut larger = published.clone();
        larger["measurements"]["overhead"][0]["hybrid_extra_bytes"] = 1_660.into();
        for record in [broken, missing, larger] {
            assert_eq!(
                compare(PUBLISHED, &record.to_string(), Some(0)).0,
                Verdict::Differs
            );
        }
    }

    #[test]
    fn matching_counts_require_a_successful_exit() {
        assert_eq!(compare(PUBLISHED, PUBLISHED, Some(0)).0, Verdict::Matches);
        // Preserve the comparison rows for diagnosis, but never certify a failed exit.
        let (verdict, rows) = compare(PUBLISHED, PUBLISHED, Some(1));
        assert_eq!(verdict, Verdict::Differs);
        assert_eq!(rows.len(), 6);
        assert!(rows.iter().all(|r| r.published == r.yours));
        assert_eq!(compare(PUBLISHED, PUBLISHED, None).0, Verdict::NoResult);
    }

    #[test]
    fn no_record_is_no_result_and_never_a_match() {
        for text in ["", "killed", "{}", "null", "[]"] {
            let (verdict, rows) = compare(PUBLISHED, text, Some(0));
            assert_eq!(verdict, Verdict::NoResult, "{text}");
            assert!(rows.iter().all(|r| r.yours.is_none()));
        }
    }
}
