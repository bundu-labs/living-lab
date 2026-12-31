//! lab.bundu.org as a Cloudflare Worker: the same pages, results and files the native server in
//! `server/` serves, rendered by the same Rust (`living_lab_server`), with no container.
//!
//! It adds one thing: visitors can run a published test again (`rerun`). The run happens in the
//! private Worker `workers/runs`, which this one reaches through the service binding `RUNS`.
//!
//! CI runs both and compares every address byte for byte (`workers/site/check-parity.py`).

use living_lab_server::{assets, bl001, pages, rerun};
use worker::{
    Context, Env, Fetcher, Headers, Method, Request, RequestInit, Response, Result, console_error,
    event,
};

const HTML: &str = "text/html; charset=utf-8";
const JSON: &str = "application/json";
const TEXT: &str = "text/plain; charset=utf-8";

/// Sent with every answer: the list standards.bundu.org sends, with two differences. Forms may post
/// to this site, because it has one. And Cloudflare's cookieless visitor count, which it adds to
/// every bundu.org page, may load and report back to this site, so the counts do not stop here.
const SECURITY: &[(&str, &str)] = &[
    ("x-content-type-options", "nosniff"),
    ("referrer-policy", "no-referrer"),
    ("x-frame-options", "DENY"),
    // No includeSubDomains: every bundu.org host would be pinned to HTTPS for a year.
    ("strict-transport-security", "max-age=31536000"),
    (
        "permissions-policy",
        "geolocation=(), camera=(), microphone=()",
    ),
    (
        "content-security-policy",
        "default-src 'none'; script-src 'self' https://static.cloudflareinsights.com; connect-src 'self'; style-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
    ),
];

/// An answer, before it becomes a Workers `Response`.
struct Reply {
    status: u16,
    kind: &'static str,
    body: Vec<u8>,
    extra: Vec<(&'static str, String)>,
}

impl Reply {
    fn new(status: u16, kind: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            kind,
            body: body.into(),
            extra: Vec::new(),
        }
    }

    fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.extra.push((name, value.into()));
        self
    }

    fn into_response(self) -> Result<Response> {
        let headers = Headers::new();
        headers.set("content-type", self.kind)?;
        for (name, value) in SECURITY {
            headers.set(name, value)?;
        }
        for (name, value) in &self.extra {
            headers.set(name, value)?;
        }
        Ok(Response::from_bytes(self.body)?
            .with_status(self.status)
            .with_headers(headers))
    }
}

fn html(body: String) -> Reply {
    Reply::new(200, HTML, body)
}

fn not_found() -> Reply {
    Reply::new(404, HTML, pages::not_found())
}

/// Where an old Astro link that ends in a slash goes now. Built on our own origin, so an address
/// such as `//elsewhere.example/` cannot turn it into a redirect off the site.
fn without_slash(path: &str, query: Option<&str>) -> Option<String> {
    if path == "/" || !path.ends_with('/') {
        return None;
    }
    let query = query.map(|q| format!("?{q}")).unwrap_or_default();
    Some(format!(
        "{}/{}{query}",
        pages::ORIGIN,
        path.trim_matches('/')
    ))
}

/// Every address that is read, with the same answers as `router()` in `server/src/main.rs`.
fn read(path: &str) -> Reply {
    match path {
        "/" => html(pages::home()),
        "/experiments" => html(pages::experiments(true)),
        "/results" => html(pages::results()),
        "/charter" => html(pages::charter()),
        "/demo" => html(pages::demo()),
        "/results/index.json" => Reply::new(200, JSON, pages::index_json()),
        "/robots.txt" => Reply::new(200, TEXT, pages::ROBOTS),
        "/healthz" => Reply::new(200, JSON, "{\"status\":\"ok\"}"),
        pages::SCHEMA_PATH => Reply::new(200, JSON, pages::SCHEMA),
        assets::CSS_PATH => {
            Reply::new(200, "text/css; charset=utf-8", assets::CSS).with("etag", assets::CSS_ETAG)
        }
        _ => {
            if let Some(raw) = pages::result_file(path) {
                Reply::new(200, JSON, raw)
            } else if let Some((kind, bytes)) = assets::find(path) {
                Reply::new(200, kind, bytes).with("cache-control", "public, max-age=86400")
            } else {
                not_found()
            }
        }
    }
}

/// An experiment's page with the offer to run its test again.
fn experiment(path: &str) -> Option<Reply> {
    let id = path.strip_prefix("/experiments/")?;
    pages::experiment_with(id, &rerun::offer(id)).map(html)
}

/// Asks the private runs Worker.
async fn ask(runs: &Fetcher, method: Method, path: &str, visitor: &str) -> Result<(u16, String)> {
    let headers = Headers::new();
    headers.set("x-visitor", visitor)?;
    let mut init = RequestInit::new();
    init.with_method(method).with_headers(headers);
    let mut answer = runs
        .fetch(format!("https://runs{path}"), Some(init))
        .await?;
    Ok((answer.status_code(), answer.text().await?))
}

/// Runs an open test for a visitor, then sends them to the page of their run.
async fn start(id: &str, req: &Request, env: &Env) -> Result<Reply> {
    // Another site's page must not spend the laboratory's runs through its visitors.
    if let Some(from) = req.headers().get("sec-fetch-site")?
        && from != "same-origin"
    {
        return Ok(Reply::new(
            403,
            TEXT,
            "Start a run from the experiment's own page",
        ));
    }
    let visitor = req.headers().get("cf-connecting-ip")?.unwrap_or_default();
    let asked = async {
        let runs = env.service("RUNS")?;
        ask(&runs, Method::Post, &format!("/runs/{id}"), &visitor).await
    };
    let (status, body) = asked.await.unwrap_or_else(|error| {
        console_error!("rerun {id}: {error}");
        (500, String::new())
    });
    let run = serde_json::from_str::<serde_json::Value>(&body).unwrap_or_default();
    Ok(match (status, run["id"].as_str(), run.as_str()) {
        (200, Some(run), _) => Reply::new(303, TEXT, "").with("location", format!("/runs/{run}")),
        (429, _, Some(why)) => Reply::new(429, HTML, rerun::refused(id, why)),
        _ => Reply::new(502, HTML, rerun::refused(id, "")),
    })
}

/// The page of a finished run.
async fn finished(id: &str, env: &Env) -> Result<Reply> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(not_found());
    }
    let (status, record) = ask(
        &env.service("RUNS")?,
        Method::Get,
        &format!("/runs/{id}"),
        "",
    )
    .await?;
    Ok(match rerun::finished(&record) {
        Some(page) if status == 200 => html(page).with("x-robots-tag", "noindex"),
        _ => not_found(),
    })
}

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let url = req.url()?;
    let path = url.path();
    let reply = if let Some(to) = without_slash(path, url.query()) {
        Reply::new(301, TEXT, "").with("location", to)
    } else {
        match req.method() {
            Method::Get | Method::Head => match path.strip_prefix("/runs/") {
                Some(id) => finished(id, &env).await?,
                None => experiment(path).unwrap_or_else(|| read(path)),
            },
            Method::Post if path == "/experiments/bl-001/run" => html(pages::observed(
                bl001::outcome(&bl001::run()),
                &pages::Host::Worker,
            )),
            Method::Post if let Some(id) = open_test(path) => start(id, &req, &env).await?,
            _ => Reply::new(405, TEXT, "Method not allowed").with("allow", "GET, HEAD"),
        }
    };
    reply.into_response()
}

/// The experiment a rerun address names, when its test is open to visitors.
fn open_test(path: &str) -> Option<&str> {
    path.strip_prefix("/experiments/")?
        .strip_suffix("/rerun")
        .filter(|id| rerun::OPEN.contains(id))
}
