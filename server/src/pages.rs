//! The pages of the laboratory, each rendered to a whole HTML document in Mzizi's docs shell
//! (through `bundu-site`), and the research record they publish. No web framework here: the
//! native server and the Cloudflare Worker serve what these functions return.
//!
//! Every value read from the register or a result is escaped before it goes into a page.

use std::{fmt::Write, sync::OnceLock};

use bundu_site::{FooterColumn, Page, SidebarGroup, item, link};
use serde_json::{Value, json};

/// The repository, for tracking issues, evidence and the source.
pub const REPO: &str = "https://github.com/bundu-labs/living-lab";
/// The site's origin.
pub const ORIGIN: &str = "https://lab.bundu.org";
/// The site name, beside the Bundu mark.
pub const BRAND: &str = "Bundu Living Laboratory";
/// Where the result schema is served.
pub const SCHEMA_PATH: &str = "/schemas/experiment-result.v1.schema.json";
/// The result schema, as committed.
pub const SCHEMA: &str = include_str!("../../schemas/experiment-result.v1.schema.json");
/// `robots.txt`, as committed.
pub const ROBOTS: &str = include_str!("../../site/public/robots.txt");
const REGISTER: &str = include_str!("../../site/src/data/experiment-register.json");
const DESCRIPTION: &str = "Open research laboratory: reproducible experiments with positive, negative and inconclusive results, published with evidence.";
include!(concat!(env!("OUT_DIR"), "/results.rs"));

/// The experiment register, parsed once.
///
/// # Panics
///
/// If the committed register is not valid JSON, which the tests catch.
pub fn register() -> &'static [Value] {
    static CACHE: OnceLock<Vec<Value>> = OnceLock::new();
    CACHE.get_or_init(|| serde_json::from_str(REGISTER).expect("valid experiment register"))
}

/// Every published result as `(path, record)`, newest first.
///
/// # Panics
///
/// If a committed result is not valid JSON, which the tests catch.
pub fn records() -> &'static [(&'static str, Value)] {
    static CACHE: OnceLock<Vec<(&str, Value)>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut records: Vec<_> = RESULTS
            .iter()
            .map(|(path, raw)| {
                (
                    *path,
                    serde_json::from_str::<Value>(raw).expect("valid result"),
                )
            })
            .collect();
        records.sort_by(|a, b| field(&b.1, "run_at").cmp(field(&a.1, "run_at")));
        records
    })
}

/// Every published result file as `(path, raw JSON)`, as committed.
#[must_use]
pub fn result_files() -> &'static [(&'static str, &'static str)] {
    RESULTS
}

/// The published result at `path`, as committed.
#[must_use]
pub fn result_file(path: &str) -> Option<&'static str> {
    RESULTS
        .iter()
        .find(|(p, _)| *p == path)
        .map(|(_, raw)| *raw)
}

/// The results index: the schema and every result file.
#[must_use]
pub fn index_json() -> String {
    let files: Vec<_> = RESULTS.iter().map(|(path, _)| *path).collect();
    json!({"schema": SCHEMA_PATH, "results": files}).to_string()
}

pub(crate) fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

pub(crate) fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub(crate) fn url(value: &str) -> String {
    escape(value)
}

/// An experiment's phase, in words: colour is never the only signal.
fn phase_label(phase: &str) -> &str {
    match phase {
        "reported" => "results published",
        "specified" => "planned",
        other => other,
    }
}

/// The sidebar: the laboratory's sections, then every experiment in the register.
fn sidebar(path: &str) -> Vec<SidebarGroup> {
    vec![
        SidebarGroup {
            label: "Laboratory".into(),
            items: vec![
                item(path, "Experiments", "/experiments"),
                item(path, "Results", "/results"),
                item(path, "Two-browser demo", "/demo"),
                item(path, "Charter", "/charter"),
            ],
        },
        SidebarGroup {
            label: "Register".into(),
            items: register()
                .iter()
                .map(|e| {
                    let id = field(e, "id");
                    item(
                        path,
                        &format!("{id}: {}", field(e, "title")),
                        &format!("/experiments/{}", id.to_ascii_lowercase()),
                    )
                })
                .collect(),
        },
    ]
}

/// A page of the laboratory: `body` (HTML this module built, every value escaped) in the frame.
/// The home page's title is the site name; every other page is `<title> — <site>`.
#[must_use]
pub fn page(path: &str, title: &str, body: &str) -> String {
    let canonical = path != "/404";
    bundu_site::render_html(
        &Page {
            path: path.into(),
            canonical,
            origin: ORIGIN.into(),
            title: if path == "/" {
                BRAND.into()
            } else {
                format!("{title} — {BRAND}")
            },
            description: DESCRIPTION.into(),
            brand: BRAND.into(),
            sidebar: sidebar(path),
            footer_columns: vec![FooterColumn {
                title: "Research".into(),
                links: vec![
                    link("Results index (JSON)", "/results/index.json"),
                    link("Result schema v1", SCHEMA_PATH),
                    link("Source on GitHub", REPO),
                ],
            }],
            json_label: "JSON".into(),
            json_ld: None,
            page_json: None,
        },
        "",
        "Building for a world beyond Web3. Synthetic data only.",
        body,
    )
}

/// The home page: what the laboratory is, the results so far and the register.
#[must_use]
pub fn home() -> String {
    let count = |s: &str| {
        records()
            .iter()
            .filter(|(_, r)| field(r, "status") == s)
            .count()
    };
    let mut body = String::from(
        "<h1>Experiments that tell the truth</h1><p class=\"lede\">We test the technology the Bundu ecosystem builds on, in public, with synthetic data and pinned implementations. Every outcome is published: what worked, what failed and what we could not decide.</p><p><a href=\"/experiments\">See the experiments</a> · <a href=\"/charter\">Read the charter</a></p><h2>Results published to date</h2><p>Counts are read from the machine-readable results in the repository, not typed in.</p><ul class=\"list\">",
    );
    for s in ["positive", "negative", "inconclusive"] {
        let _ = write!(body, "<li><strong>{}</strong> {s}</li>", count(s));
    }
    let _ = write!(
        body,
        "</ul><h2>The register</h2><p>{} experiments, one tracking issue each. Planned experiments have a concrete plan and no results yet.</p>{}",
        register().len(),
        experiment_list()
    );
    page("/", BRAND, &body)
}

/// The register as a list, each experiment with its phase in words.
#[must_use]
pub fn experiment_list() -> String {
    let mut list = String::from("<ul class=\"list\">");
    for item in register() {
        let id = field(item, "id");
        let _ = write!(
            list,
            "<li><a href=\"/experiments/{}\">{}: {}</a> ({})<div class=\"muted\">{}</div></li>",
            url(&id.to_ascii_lowercase()),
            escape(id),
            escape(field(item, "title")),
            escape(phase_label(field(item, "phase"))),
            escape(field(item, "summary"))
        );
    }
    list.push_str("</ul>");
    list
}

/// The experiments page. `native` adds the form that runs BL-001 on this server; without a server
/// to run it on (a page rendered for a test or a copy), it says where it runs instead.
#[must_use]
pub fn experiments(native: bool) -> String {
    let run = if native {
        "<form method=\"post\" action=\"/experiments/bl-001/run\"><button type=\"submit\">Run experiment</button></form>"
    } else {
        "<p>The native run is on the laboratory's Rust server. Run it yourself with <code>cargo test --manifest-path server/Cargo.toml</code> in the repository.</p>"
    };
    page(
        "/experiments",
        "Experiments",
        &format!(
            "<h1>Experiments</h1>{}<h2>BL-001 — Native replica convergence</h2><p>Execute real GSP replicas with synthetic data and an in-memory relay. This is not a browser or network test.</p>{run}<p><a href=\"{REPO}/tree/main/results\">Published evidence</a></p>",
            experiment_list()
        ),
    )
}

/// Where a run of BL-001 happened, which decides what the page may say about it.
pub enum Host {
    /// The native server, which can time it.
    Native {
        /// How long the run took.
        elapsed_ms: u128,
    },
    /// A Cloudflare Worker. Its clock stands still while code runs, so there is no time to show.
    Worker,
}

/// The result of a run of BL-001 on this host.
#[must_use]
pub fn observed(outcome: &str, host: &Host) -> String {
    let (elapsed, kind) = match host {
        Host::Native { elapsed_ms } => (format!("<p>Elapsed: {elapsed_ms} ms</p>"), "Native"),
        Host::Worker => (String::new(), "WebAssembly"),
    };
    page(
        "/experiments/bl-001/run",
        "Observed result",
        &format!(
            "<h1>Observed result</h1><p>{}</p>{elapsed}<p>{kind} synthetic run; not a published research result or browser test.</p><p><a href=\"/experiments\">Run again</a></p>",
            escape(outcome)
        ),
    )
}

/// The page for a path that has none.
#[must_use]
pub fn not_found() -> String {
    page(
        "/404",
        "Page not found",
        "<h1>Page not found</h1><p><a href=\"/experiments\">Browse experiments</a></p>",
    )
}

/// An experiment's page, by its lower-case id: the register entry, then every result.
#[must_use]
pub fn experiment(id: &str) -> Option<String> {
    experiment_with(id, "")
}

/// [`experiment`], with `offer` (HTML from [`crate::rerun::offer`]) above the results.
#[must_use]
pub fn experiment_with(id: &str, offer: &str) -> Option<String> {
    let item = register()
        .iter()
        .find(|it| field(it, "id").to_ascii_lowercase() == id)?;
    let id = field(item, "id");
    let title = format!("{id}: {}", field(item, "title"));
    let mut body = format!(
        "<h1>{}</h1><p>{}</p><p>Status: {}. {}</p><p><a href=\"{REPO}/issues/{}\">Tracking issue</a></p>{offer}<h2>Results</h2>",
        escape(&title),
        escape(field(item, "summary")),
        escape(phase_label(field(item, "phase"))),
        escape(field(item, "note")),
        item["issue"].as_u64().unwrap_or_default()
    );
    let mut has_result = false;
    for (path, r) in records()
        .iter()
        .filter(|(_, r)| field(r, "experiment") == id)
    {
        has_result = true;
        let _ = write!(
            body,
            "<section id=\"{}\"><h3>{}</h3><p><strong>{}</strong> · {} · <a href=\"{}\">JSON</a></p><dl>",
            url(field(r, "run_id")),
            escape(field(r, "title")),
            escape(field(r, "status")),
            escape(field(r, "run_at")),
            url(path)
        );
        for (label, key) in [
            ("Expected", "expected"),
            ("Observed", "observed"),
            ("Method", "methodology"),
        ] {
            let _ = write!(body, "<dt>{label}</dt><dd>{}</dd>", escape(field(r, key)));
        }
        let env = &r["environment"];
        let _ = write!(
            body,
            "<dt>Environment</dt><dd>{}, {}, {} {}</dd>",
            escape(field(env, "os")),
            escape(field(env, "arch")),
            escape(field(env, "toolchain")),
            escape(field(env, "browser"))
        );
        for (label, key) in [
            ("Pinned revisions", "source_revisions"),
            ("Evidence", "evidence"),
            ("Limitations", "limitations"),
            ("Follows up", "supersedes"),
        ] {
            let Some(items) = r[key].as_array().filter(|items| !items.is_empty()) else {
                continue;
            };
            let _ = write!(body, "<dt>{label}</dt><dd><ul>");
            for value in items {
                let content = match key {
                    "source_revisions" => format!(
                        "<code>{}@{}</code>: {}",
                        escape(field(value, "repository")),
                        escape(field(value, "revision")),
                        escape(field(value, "description"))
                    ),
                    "evidence" => {
                        let location = field(value, "location");
                        let desc = escape(field(value, "description"));
                        if location.starts_with("https://") {
                            format!("<a href=\"{}\">{desc}</a>", url(location))
                        } else {
                            format!("{desc} (<code>{}</code>)", escape(location))
                        }
                    }
                    _ => escape(value.as_str().unwrap_or_default()),
                };
                let _ = write!(body, "<li>{content}</li>");
            }
            body.push_str("</ul></dd>");
        }
        body.push_str("</dl></section>");
    }
    if !has_result {
        body.push_str("<p>No results yet. We publish only what has run.</p>");
    }
    Some(page(
        &format!("/experiments/{}", id.to_ascii_lowercase()),
        &title,
        &body,
    ))
}

/// Every result, newest first.
#[must_use]
pub fn results() -> String {
    let mut body = format!(
        "<h1>Results</h1><p>Versioned evidence. Results are append-only.</p><p><a href=\"/results/index.json\">Index (JSON)</a> · <a href=\"{SCHEMA_PATH}\">Schema v1 (JSON Schema)</a></p><ul class=\"list\">"
    );
    for (path, r) in records() {
        let id = field(r, "experiment");
        let _ = write!(
            body,
            "<li><strong>{}</strong> · <a href=\"/experiments/{}#{}\">{}: {}</a> · <a href=\"{}\">JSON</a></li>",
            escape(field(r, "status")),
            url(&id.to_ascii_lowercase()),
            url(field(r, "run_id")),
            escape(id),
            escape(field(r, "title")),
            url(path)
        );
    }
    body.push_str("</ul>");
    page("/results", "Results", &body)
}

/// The charter, in brief.
#[must_use]
pub fn charter() -> String {
    page(
        "/charter",
        "Charter",
        "<h1>How we work</h1><p>Ubuntu: I am because we are. We share what we learn, including what did not work.</p><ol><li>Publish positive, negative and inconclusive outcomes.</li><li>State the limitations.</li><li>Publish reproducible evidence.</li><li>Test real implementations at pinned revisions.</li><li>Keep earlier failures visible.</li><li>Credit the people whose work we test.</li></ol><h2>Boundaries</h2><p>Synthetic data only. No personal data, secrets, held-out benchmarks, or links to private repositories.</p><p><a href=\"https://github.com/bundu-labs/living-lab/blob/main/CHARTER.md\">Read the full charter</a></p>",
    )
}

/// The two-browser demo, which is not live.
#[must_use]
pub fn demo() -> String {
    page(
        "/demo",
        "Two-browser demo",
        "<h1>Two-browser demo</h1><p><strong>Not live.</strong> The browser demo needs the real SiafuDB web build, a real relay and isolated synthetic sessions. This page does not simulate the experiment.</p><p><a href=\"https://github.com/bundu-labs/living-lab/issues/10\">Track BL-002</a> · <a href=\"/experiments/bl-001\">Read the published BL-001 results</a></p>",
    )
}

/// Every HTML page a visitor can reach by a link, as `(path, html)`. `native` as for
/// [`experiments`].
#[must_use]
pub fn all(native: bool) -> Vec<(String, String)> {
    let mut pages = vec![
        ("/".to_owned(), home()),
        ("/experiments".to_owned(), experiments(native)),
        ("/results".to_owned(), results()),
        ("/charter".to_owned(), charter()),
        ("/demo".to_owned(), demo()),
    ];
    for e in register() {
        let id = field(e, "id").to_ascii_lowercase();
        if let Some(html) = experiment(&id) {
            pages.push((format!("/experiments/{id}"), html));
        }
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shared accessibility audit of the Bundu technical sites (`bundu-site`): skip link
    /// first, landmarks, labelled navigation, heading order, names, alt text, ids, keyboard help
    /// in the footer, no inline style or script, and titles that do not repeat themselves.
    #[test]
    fn every_page_passes_the_shared_accessibility_audit() {
        let mut pages = all(true);
        pages.push(("/experiments (static)".into(), experiments(false)));
        pages.push(("/404".into(), not_found()));
        for host in [Host::Native { elapsed_ms: 3 }, Host::Worker] {
            pages.push((
                "/experiments/bl-001/run".into(),
                observed("Positive", &host),
            ));
        }
        for (path, html) in pages {
            let problems = bundu_site::audit::audit(&html);
            assert!(problems.is_empty(), "{path}: {problems:#?}");
        }
    }

    #[test]
    fn every_page_is_in_mzizis_docs_shell_with_the_bundu_mark() {
        for (path, html) in all(true) {
            for needle in [
                r#"data-slot="docs-shell" data-accent="copper""#,
                r#"data-slot="mineral-strip""#,
                r#"<header data-slot="docs-header">"#,
                r#"src="/favicon-32x32.png""#,
                r#"<link rel="stylesheet" href="/styles/site.css">"#,
            ] {
                assert!(html.contains(needle), "{path}: {needle}");
            }
        }
    }

    #[test]
    fn the_current_page_is_marked_in_the_sidebar() {
        assert!(results().contains(
            r#"<a data-slot="sidebar-item" href="/results" aria-current="page" data-state="active">Results</a>"#
        ));
        assert!(
            experiment("bl-001")
                .unwrap()
                .contains(r#"href="/experiments/bl-001" aria-current="page""#)
        );
    }

    #[test]
    fn home_counts_come_from_the_published_results() {
        let n = records()
            .iter()
            .filter(|(_, r)| field(r, "status") == "positive")
            .count();
        assert!(home().contains(&format!("<li><strong>{n}</strong> positive</li>")));
        assert!(home().contains(&format!("{} experiments", register().len())));
    }

    #[test]
    fn the_static_copy_does_not_offer_a_run_it_cannot_do() {
        assert!(experiments(true).contains("Run experiment"));
        assert!(!experiments(false).contains("<form"));
    }

    #[test]
    fn every_result_has_an_anchor_on_its_experiment_page() {
        for (_, r) in records() {
            let page = experiment(&field(r, "experiment").to_ascii_lowercase()).unwrap();
            assert!(page.contains(&format!("id=\"{}\"", field(r, "run_id"))));
        }
        assert!(experiment("not-a-real-experiment").is_none());
    }

    #[test]
    fn register_values_are_escaped() {
        assert_eq!(escape("<a href=\"x\">"), "&lt;a href=&quot;x&quot;&gt;");
    }
}
