//! The one Durable Object that hands out places and keeps finished runs.

use worker::{DurableObject, Env, Method, Request, Response, Result, State, durable_object};

use crate::{Run, limits::Ledger};

const LEDGER: &str = "ledger";

/// The desk. Requests reach it one address at a time, so its counts are exact.
#[durable_object]
pub struct Desk {
    state: State,
    env: Env,
}

impl Desk {
    async fn ledger(&self) -> Result<Ledger> {
        let saved: Option<String> = self.state.storage().get(LEDGER).await?;
        Ok(match saved {
            Some(text) => serde_json::from_str(&text)?,
            None => Ledger::default(),
        })
    }

    async fn save(&self, ledger: &Ledger) -> Result<()> {
        let text = serde_json::to_string(ledger)?;
        self.state.storage().put(LEDGER, text).await
    }
}

impl DurableObject for Desk {
    fn new(state: State, env: Env) -> Self {
        Self { state, env }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let url = req.url()?;
        let (what, id) = url.path()[1..]
            .split_once('/')
            .unwrap_or((&url.path()[1..], ""));
        match (req.method(), what) {
            (Method::Post, "begin") => {
                // Zero closes the runs to everyone, without a new version.
                let daily = self.env.var("RUNS_A_DAY")?.to_string().parse().unwrap_or(0);
                let mut ledger = self.ledger().await?;
                match ledger.begin(id, worker::Date::now().as_millis(), daily) {
                    Ok(()) => {
                        self.save(&ledger).await?;
                        Response::empty()
                    }
                    Err(why) => Ok(Response::from_json(&why)?.with_status(429)),
                }
            }
            (Method::Post, "finish") => {
                let text = req.text().await?;
                let run: Run = serde_json::from_str(&text)?;
                let mut ledger = self.ledger().await?;
                let gone = ledger.finish(id, run.verdict);
                self.state.storage().put(&key(id), &text).await?;
                if let Some(old) = gone {
                    self.state.storage().delete(&key(&old)).await?;
                }
                self.save(&ledger).await?;
                json(text)
            }
            (Method::Get, "runs") => match self.state.storage().get::<String>(&key(id)).await? {
                Some(run) => json(run),
                None => Response::error("No such run", 404),
            },
            (Method::Get, "totals") => Response::from_json(&self.ledger().await?.totals),
            _ => Response::error("Not found", 404),
        }
    }
}

fn key(id: &str) -> String {
    format!("run:{id}")
}

fn json(text: String) -> Result<Response> {
    let headers = worker::Headers::new();
    headers.set("content-type", "application/json")?;
    Ok(Response::ok(text)?.with_headers(headers))
}
