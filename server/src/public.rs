//! The public research record; the demo and native experiment are separate.
use std::{fmt::Write, sync::OnceLock};

use axum::{
    Router,
    extract::{OriginalUri, Path},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use serde_json::{Value, json};

use crate::page;

const REPO: &str = "https://github.com/bundu-labs/living-lab";
const SCHEMA_PATH: &str = "/schemas/experiment-result.v1.schema.json";
const SCHEMA: &str = include_str!("../../schemas/experiment-result.v1.schema.json");
const REGISTER: &str = include_str!("../../site/src/data/experiment-register.json");
include!(concat!(env!("OUT_DIR"), "/results.rs"));

fn register() -> &'static [Value] {
    static CACHE: OnceLock<Vec<Value>> = OnceLock::new();
    CACHE.get_or_init(|| serde_json::from_str(REGISTER).expect("valid experiment register"))
}
fn records() -> &'static [(&'static str, Value)] {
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
fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn url(value: &str) -> String {
    escape(value)
}
fn not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        page(
            "/404",
            "Page not found",
            "<h1>Page not found</h1><p><a href=\"/experiments\">Browse experiments</a></p>",
        ),
    )
        .into_response()
}
pub fn router() -> Router {
    Router::new()
        .route("/charter", get(charter))
        .route("/demo", get(demo))
        .route("/experiments/{id}", get(experiment))
        .route("/results", get(results))
        .route("/results/index.json", get(index))
        .route("/results/{*file}", get(result_file))
        .route(SCHEMA_PATH, get(|| async { json_response(SCHEMA) }))
        .route(
            "/robots.txt",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
                    include_str!("../../site/public/robots.txt"),
                )
            }),
        )
}
fn json_response(body: impl IntoResponse) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], body).into_response()
}
async fn index() -> Response {
    let files: Vec<_> = RESULTS.iter().map(|(path, _)| *path).collect();
    axum::Json(json!({"schema": SCHEMA_PATH, "results": files})).into_response()
}
async fn result_file(OriginalUri(uri): OriginalUri) -> Response {
    RESULTS
        .iter()
        .find(|(path, _)| *path == uri.path())
        .map_or_else(not_found, |(_, raw)| json_response(*raw))
}
pub fn experiment_list() -> String {
    let mut list = String::from("<ul>");
    for item in register() {
        let id = field(item, "id");
        let _ = write!(
            list,
            "<li><a href=\"/experiments/{}\">{}: {}</a><p>{}</p></li>",
            url(&id.to_ascii_lowercase()),
            escape(id),
            escape(field(item, "title")),
            escape(field(item, "summary"))
        );
    }
    list.push_str("</ul>");
    list
}
async fn experiment(Path(id): Path<String>) -> Response {
    let Some(item) = register()
        .iter()
        .find(|it| field(it, "id").to_ascii_lowercase() == id)
    else {
        return not_found();
    };
    let id = field(item, "id");
    let title = format!("{id}: {}", field(item, "title"));
    let mut body = format!(
        "<h1>{}</h1><p>{}</p><p>Status: {}. {}</p><p><a href=\"{REPO}/issues/{}\">Tracking issue</a></p><h2>Results</h2>",
        escape(&title),
        escape(field(item, "summary")),
        escape(field(item, "phase")),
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
    page(
        &format!("/experiments/{}", id.to_ascii_lowercase()),
        &title,
        &body,
    )
    .into_response()
}
async fn results() -> Html<String> {
    let mut body = format!(
        "<h1>Results</h1><p>Versioned evidence. Results are append-only.</p><p><a href=\"/results/index.json\">Index (JSON)</a> · <a href=\"{SCHEMA_PATH}\">Schema v1 (JSON Schema)</a></p><ul>"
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
async fn charter() -> Html<String> {
    page(
        "/charter",
        "Charter",
        "<h1>How we work</h1><p>Ubuntu: I am because we are. We share what we learn, including what did not work.</p><ol><li>Publish positive, negative and inconclusive outcomes.</li><li>State the limitations.</li><li>Publish reproducible evidence.</li><li>Test real implementations at pinned revisions.</li><li>Keep earlier failures visible.</li><li>Credit the people whose work we test.</li></ol><h2>Boundaries</h2><p>Synthetic data only. No personal data, secrets, held-out benchmarks, or links to private repositories.</p><p><a href=\"https://github.com/bundu-labs/living-lab/blob/main/CHARTER.md\">Read the full charter</a></p>",
    )
}
async fn demo() -> Html<String> {
    page(
        "/demo",
        "Two-browser demo",
        "<h1>Two-browser demo</h1><p><strong>Not live.</strong> The browser demo needs the real SiafuDB web build, a real relay and isolated synthetic sessions. This page does not simulate the experiment.</p><p><a href=\"https://github.com/bundu-labs/living-lab/issues/10\">Track BL-002</a> · <a href=\"/experiments/bl-001\">Read the published BL-001 results</a></p>",
    )
}
