//! Runs the laboratory's published tests for visitors: each run in a fresh Cloudflare sandbox (its
//! own small virtual machine) that has no internet, holds no secret and is destroyed at the end.
//!
//! Private: no address of its own. Only the site Worker reaches it, through a service binding.
//!
//! - `POST /runs/{experiment}` runs an open test and answers with the [`Run`], or 429 and why not.
//! - `GET /runs/{id}` is a finished run.
//! - `GET /totals` counts runs since the start: how many, and how many matched.

pub mod compare;
pub mod limits;
pub mod tests_open;

// The parts that need Cloudflare. The rest is plain Rust and tested natively.
#[cfg(target_family = "wasm")]
mod desk;
#[cfg(target_family = "wasm")]
mod sandbox;

use serde::{Deserialize, Serialize};

/// A finished run, as the site shows it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
    /// The run's id, which is also its page's address.
    pub id: String,
    /// The experiment.
    pub experiment: String,
    /// When it started (UTC, RFC 3339).
    pub started_at: String,
    /// How long it took, the sandbox's start included.
    pub wall_ms: u64,
    /// The laboratory commit the image was built from.
    pub lab_revision: String,
    /// The repository of the implementation under test.
    pub implementation: String,
    /// Its exact revision.
    pub revision: String,
    /// The published run it is compared with.
    pub published_run: String,
    /// What the comparison came to.
    pub verdict: compare::Verdict,
    /// Each check, in both runs.
    pub rows: Vec<compare::Row>,
    /// The test's exit code, when it finished.
    pub exit_code: Option<i32>,
    /// Exactly what the test printed.
    pub stdout: String,
    /// What it printed as errors, or why it did not finish.
    pub stderr: String,
}

#[cfg(target_family = "wasm")]
mod entry {
    use worker::{
        Context, Date, Env, Method, Request, RequestInit, Response, Result, console_error, event,
    };

    use crate::{Run, compare, limits, sandbox::Outcome, tests_open};

    /// The header the site Worker puts the visitor's address in.
    const VISITOR: &str = "x-visitor";

    #[event(fetch)]
    async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
        let url = req.url()?;
        let path = url.path();
        match (req.method(), path.strip_prefix("/runs/")) {
            (Method::Post, Some(experiment)) => match tests_open::find(experiment) {
                Some(test) => run(test, &req, &env).await,
                None => Response::error("No such test", 404),
            },
            (Method::Get, Some(_)) => desk(&env, Method::Get, path, None).await,
            (Method::Get, None) if path == "/totals" => desk(&env, Method::Get, path, None).await,
            _ => Response::error("Not found", 404),
        }
    }

    async fn desk(env: &Env, method: Method, path: &str, body: Option<String>) -> Result<Response> {
        let mut init = RequestInit::new();
        init.with_method(method).with_body(body.map(Into::into));
        let request = Request::new_with_init(&format!("https://desk{path}"), &init)?;
        env.durable_object("DESK")?
            .get_by_name("desk")?
            .fetch_with_request(request)
            .await
    }

    async fn run(test: &tests_open::OpenTest, req: &Request, env: &Env) -> Result<Response> {
        let address = req.headers().get(VISITOR)?.unwrap_or_default();
        let visitor = limits::visitor(&address);
        if !env.rate_limiter("VISITORS")?.limit(visitor).await?.success {
            return refused(limits::Refused::TooOften);
        }

        // A new object every time, so no run ever shares a machine with another.
        let sandboxes = env.durable_object("SANDBOX")?;
        let sandbox = sandboxes.unique_id()?;
        let id = sandbox.to_string();
        let mut place = desk(env, Method::Post, &format!("/begin/{id}"), None).await?;
        if place.status_code() != 200 {
            return refused(place.json().await?);
        }

        let started = Date::now();
        let outcome = match start(&sandbox, test).await {
            Ok(outcome) => outcome,
            Err(error) => {
                console_error!("run {id}: {error}");
                Outcome::failed("The sandbox did not start, or stopped before the test finished.")
            }
        };
        let (verdict, rows) =
            compare::compare(test.published_output, &outcome.stdout, outcome.exit_code);
        let run = serde_json::to_string(&Run {
            id: id.clone(),
            experiment: test.experiment.into(),
            started_at: iso(&started),
            wall_ms: Date::now().as_millis().saturating_sub(started.as_millis()),
            lab_revision: env.var("LAB_REVISION")?.to_string(),
            implementation: test.implementation.0.into(),
            revision: test.implementation.1.into(),
            published_run: test.published_run.into(),
            verdict,
            rows,
            exit_code: outcome.exit_code,
            stdout: outcome.stdout,
            stderr: outcome.stderr,
        })?;
        desk(env, Method::Post, &format!("/finish/{id}"), Some(run)).await
    }

    async fn start(id: &worker::ObjectId<'_>, test: &tests_open::OpenTest) -> Result<Outcome> {
        let mut init = RequestInit::new();
        init.with_method(Method::Post)
            .with_body(Some(serde_json::to_string(test.command)?.into()));
        let request = Request::new_with_init("https://sandbox/", &init)?;
        id.get_stub()?
            .fetch_with_request(request)
            .await?
            .json()
            .await
    }

    /// RFC 3339, in UTC.
    fn iso(date: &Date) -> String {
        #[allow(clippy::cast_precision_loss)]
        let ms = date.as_millis() as f64;
        worker::js_sys::Date::new(&ms.into()).to_iso_string().into()
    }

    fn refused(why: limits::Refused) -> Result<Response> {
        Ok(Response::from_json(&why)?.with_status(429))
    }
}
