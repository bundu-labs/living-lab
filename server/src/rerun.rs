//! Reruns of the published tests by visitors: the part of an experiment's page that offers one, and
//! the page of a finished run beside the published result. The run itself is the private Worker's
//! (`workers/runs`); this module only shows the record it answers with.
//!
//! Everything a run printed is untrusted text and is escaped.

use serde_json::Value;
use std::fmt::Write as _;

use crate::pages::{REPO, escape, field, page, url};

/// The experiments a visitor may run again, by lower-case id.
pub const OPEN: &[&str] = &["bl-004"];

/// How to run the same test with no help from the laboratory's machines.
fn on_your_own_machine(id: &str) -> String {
    let id = escape(&id.to_ascii_uppercase());
    format!(
        "<p>For proof that does not rest on our machines, run it on yours. You need <a href=\"https://rustup.rs\">Rust</a>.</p><pre><code>git clone {REPO}\ncd living-lab/experiments/{id}\ncargo run --release --locked</code></pre>"
    )
}

/// The part of an experiment's page that offers a rerun, or nothing for one that is not open.
#[must_use]
pub fn offer(id: &str) -> String {
    if !OPEN.contains(&id) {
        return String::new();
    }
    format!(
        "<section id=\"rerun\"><h2>Run this test yourself</h2><p>Press the button and the published test runs again, from the same code, on a machine that starts for you alone and is wiped afterwards. It takes about ten seconds. You get everything it printed, beside the published result.</p><form method=\"post\" action=\"/experiments/{0}/rerun\"><button type=\"submit\">Run the test</button></form>{1}</section>",
        escape(id),
        on_your_own_machine(id)
    )
}

fn pair(value: &Value) -> String {
    match (value[0].as_u64(), value[1].as_u64()) {
        (Some(held), Some(cases)) => format!("{held} of {cases}"),
        _ => "none".into(),
    }
}

/// The page of a finished run, from the record the runs Worker keeps. `None` when it is not one.
#[must_use]
pub fn finished(record: &str) -> Option<String> {
    let run: Value = serde_json::from_str(record).ok()?;
    let experiment = run["experiment"].as_str()?;
    let id = experiment.to_ascii_lowercase();
    let headline = match run["verdict"].as_str()? {
        "matches" => "Your run matches the published result",
        "differs" => "Your run differs from the published result",
        _ => "Your run did not finish",
    };
    let next = match run["verdict"].as_str()? {
        "matches" => "Every check gave the same count as the published run.".to_owned(),
        "differs" => format!(
            "That matters to us. Please <a href=\"{REPO}/issues\">open an issue</a> with this page's address."
        ),
        _ => format!(
            "This says nothing about the test itself. <a href=\"/experiments/{}#rerun\">Try again</a>.",
            url(&id)
        ),
    };
    let mut body = format!(
        "<h1>{headline}</h1><p>{next}</p><h2>Side by side</h2><table><caption>Cases that held, of cases tried</caption><thead><tr><th scope=\"col\">Check</th><th scope=\"col\">Published</th><th scope=\"col\">Your run</th></tr></thead><tbody>"
    );
    for row in run["rows"].as_array()? {
        let _ = write!(
            body,
            "<tr><th scope=\"row\">{}</th><td>{}</td><td>{}</td></tr>",
            escape(field(row, "check")),
            pair(&row["published"]),
            pair(&row["yours"])
        );
    }
    let seconds = run["wall_ms"].as_u64().unwrap_or_default().div_ceil(1000);
    let exit_status = run["exit_code"]
        .as_i64()
        .map_or_else(|| "Not available".into(), |code| code.to_string());
    let _ = write!(
        body,
        "</tbody></table><p>Times are not compared, because they change with the machine.</p><h2>What ran</h2><dl><dt>Test</dt><dd><a href=\"/experiments/{0}\">{1}</a></dd><dt>Compared with</dt><dd><a href=\"/experiments/{0}#{2}\">{3}</a></dd><dt>Code under test</dt><dd>{4} at <code>{5}</code></dd><dt>Laboratory code</dt><dd><code>{6}</code></dd><dt>Started</dt><dd>{7}</dd><dt>Took</dt><dd>{seconds} seconds, starting the machine included</dd><dt>Exit status</dt><dd>{exit_status}</dd></dl>",
        url(&id),
        escape(experiment),
        url(field(&run, "published_run")),
        escape(field(&run, "published_run")),
        escape(field(&run, "implementation")),
        escape(field(&run, "revision")),
        escape(field(&run, "lab_revision")),
        escape(field(&run, "started_at")),
    );
    for (title, key) in [("Everything it printed", "stdout"), ("Errors", "stderr")] {
        let text = field(&run, key);
        if !text.is_empty() {
            let _ = write!(
                body,
                "<h2>{title}</h2><pre><code>{}</code></pre>",
                escape(text)
            );
        }
    }
    let _ = write!(
        body,
        "<h2>Check us</h2>{}<p>Passing says the tested behaviour is right. It does not say the encryption is secure, which needs review by cryptographers.</p>",
        on_your_own_machine(&id)
    );
    Some(page(
        &format!("/runs/{}", url(field(&run, "id"))),
        headline,
        &body,
    ))
}

/// The page when a run was not started: `why` is the runs Worker's reason.
#[must_use]
pub fn refused(id: &str, why: &str) -> String {
    let (title, text) = match why {
        "today" => (
            "Today's runs are used up",
            "We cap the runs a day so that this stays free for everyone. They start again at midnight UTC.",
        ),
        "busy" => (
            "Every machine is in use",
            "Other people are running tests right now. Please try again in a minute.",
        ),
        "too-often" => (
            "Please wait a minute",
            "You have started several runs in the last minute.",
        ),
        _ => (
            "The run did not start",
            "Something went wrong on our side. Please try again later.",
        ),
    };
    page(
        &format!("/experiments/{id}/rerun"),
        title,
        &format!(
            "<h1>{title}</h1><p>{text} The <a href=\"/experiments/{}\">published result</a> is always there.</p>{}",
            url(id),
            on_your_own_machine(id)
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(verdict: &str) -> Value {
        serde_json::json!({
            "id": "ab12", "experiment": "BL-004", "started_at": "2026-12-29T02:51:32.007Z",
            "wall_ms": 7100, "lab_revision": "c1cb0f0", "implementation": "bundu-labs/age-hybrid",
            "revision": "d201a00", "published_run": "BL-004-2026-12-27-recipient-rotation",
            "verdict": verdict, "exit_code": 0, "stdout": "{\"checks\":[]}", "stderr": "",
            "rows": [{"check": "round trips", "published": [84, 84], "yours": [83, 84]},
                     {"check": "new", "published": null, "yours": [1, 1]}],
        })
    }

    #[test]
    fn every_page_passes_the_shared_audit() {
        let mut pages: Vec<String> = ["today", "busy", "too-often", "?"]
            .iter()
            .map(|why| refused("bl-004", why))
            .collect();
        for verdict in ["matches", "differs", "no-result"] {
            pages.push(finished(&record(verdict).to_string()).expect("a run's page"));
        }
        pages.push(crate::pages::experiment_with("bl-004", &offer("bl-004")).expect("BL-004"));
        for html in pages {
            let problems = bundu_site::audit::audit(&html);
            assert!(problems.is_empty(), "{problems:#?}");
        }
    }

    #[test]
    fn the_two_results_stand_side_by_side() {
        let html = finished(&record("differs").to_string()).expect("a run's page");
        assert!(html.contains("<td>84 of 84</td><td>83 of 84</td>"));
        assert!(html.contains("<td>none</td><td>1 of 1</td>"));
        assert!(html.contains("differs from the published result"));
        assert!(!html.contains("matches the published result"));
    }

    #[test]
    fn a_failed_or_missing_exit_is_visible_beside_the_result() {
        let mut run = record("differs");
        run["exit_code"] = 1.into();
        let html = finished(&run.to_string()).expect("a run's page");
        assert!(html.contains("<dt>Exit status</dt><dd>1</dd>"));
        run["verdict"] = "no-result".into();
        run["exit_code"] = Value::Null;
        let html = finished(&run.to_string()).expect("a run's page");
        assert!(html.contains("<dt>Exit status</dt><dd>Not available</dd>"));
    }

    #[test]
    fn what_a_run_printed_cannot_become_markup() {
        let mut run = record("matches");
        for key in ["stdout", "stderr", "lab_revision", "published_run", "id"] {
            run[key] = "</code><img src=x onerror=alert(1)>\"".into();
        }
        run["rows"][0]["check"] = "<b>x</b>".into();
        let html = finished(&run.to_string()).expect("a run's page");
        assert!(!html.contains("<img src=x") && !html.contains("<b>x"));
    }

    #[test]
    fn only_open_tests_are_offered_and_only_runs_have_pages() {
        assert!(offer("bl-004").contains("Run the test"));
        assert!(offer("bl-008").is_empty());
        for text in ["", "null", "{}", "\"busy\""] {
            assert!(finished(text).is_none(), "{text}");
        }
    }
}
