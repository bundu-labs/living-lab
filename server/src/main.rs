//! Native laboratory server: the pages of `living_lab_server::pages`, in Mzizi's docs shell,
//! the published research record, and the native BL-001 run.
use axum::{
    Router,
    extract::{OriginalUri, Path, Request},
    http::{StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use gsp_sync::{Change, Config, Replica};
use living_lab_server::{assets, pages};

fn run() -> Result<bool, String> {
    let mut a = Replica::create([1; 32], [2; 32], [3; 24], Config::default())
        .map_err(|e| format!("{e:?}"))?;
    let mut b = Replica::create([1; 32], [4; 32], [5; 24], Config::default())
        .map_err(|e| format!("{e:?}"))?;
    let mut relay = Vec::<Vec<u8>>::new();
    fn exchange(r: &mut Replica, relay: &mut Vec<Vec<u8>>) {
        let items: Vec<_> = r.outbox_peek(128).into_iter().map(<[u8]>::to_vec).collect();
        let n = items.len();
        relay.extend(items);
        r.outbox_ack(n);
    }
    fn pull(r: &mut Replica, relay: &[Vec<u8>]) {
        for (i, item) in relay.iter().enumerate() {
            let seq = i as u64 + 1;
            if seq > r.cursor() {
                r.ingest(item, seq, 1000);
            }
        }
    }
    exchange(&mut a, &mut relay);
    exchange(&mut b, &mut relay);
    pull(&mut a, &relay);
    pull(&mut b, &relay);
    a.local_commit(&[Change::node([10; 16])], 1100, [6; 24])
        .map_err(|e| format!("{e:?}"))?;
    b.local_commit(&[Change::node([20; 16])], 1200, [7; 24])
        .map_err(|e| format!("{e:?}"))?;
    let isolated = a.node(&[20; 16]).is_none() && b.node(&[10; 16]).is_none();
    let saved = b.to_bytes().map_err(|e| format!("{e:?}"))?;
    let mut b = Replica::from_bytes(&saved, Config::default()).map_err(|e| format!("{e:?}"))?;
    exchange(&mut a, &mut relay);
    exchange(&mut b, &mut relay);
    pull(&mut a, &relay);
    pull(&mut b, &relay);
    Ok(isolated
        && a.nodes().len() == 2
        && b.nodes().len() == 2
        && a.snapshot() == b.snapshot()
        && !a.forked()
        && !b.forked())
}
async fn execute() -> Html<String> {
    let started = std::time::Instant::now();
    let outcome = match tokio::task::spawn_blocking(run).await {
        Ok(Ok(true)) => "Positive — replicas converged",
        Ok(Ok(false)) => "Negative — convergence checks failed",
        _ => "Inconclusive — execution error",
    };
    Html(pages::observed(outcome, started.elapsed().as_millis()))
}
fn not_found() -> Response {
    (StatusCode::NOT_FOUND, Html(pages::not_found())).into_response()
}
fn json_response(body: impl IntoResponse) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], body).into_response()
}
async fn experiment(Path(id): Path<String>) -> Response {
    pages::experiment(&id).map_or_else(not_found, |html| Html(html).into_response())
}
async fn result_file(OriginalUri(uri): OriginalUri) -> Response {
    pages::result_file(uri.path()).map_or_else(not_found, json_response)
}
async fn asset(OriginalUri(uri): OriginalUri) -> Response {
    assets::find(uri.path()).map_or_else(not_found, |(kind, bytes)| {
        (
            [
                (header::CONTENT_TYPE, kind),
                (header::CACHE_CONTROL, "public, max-age=86400"),
            ],
            bytes,
        )
            .into_response()
    })
}
fn router() -> Router {
    let mut app = Router::new()
        .route("/", get(|| async { Html(pages::home()) }))
        .route(
            "/experiments",
            get(|| async { Html(pages::experiments(true)) }),
        )
        .route("/experiments/bl-001/run", post(execute))
        .route("/experiments/{id}", get(experiment))
        .route("/results", get(|| async { Html(pages::results()) }))
        .route("/charter", get(|| async { Html(pages::charter()) }))
        .route("/demo", get(|| async { Html(pages::demo()) }))
        .route(
            "/results/index.json",
            get(|| async { json_response(pages::index_json()) }),
        )
        .route("/results/{*file}", get(result_file))
        .route(
            pages::SCHEMA_PATH,
            get(|| async { json_response(pages::SCHEMA) }),
        )
        .route(
            "/robots.txt",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
                    pages::ROBOTS,
                )
            }),
        )
        .route(
            "/healthz",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "application/json")],
                    "{\"status\":\"ok\"}",
                )
            }),
        )
        .route(
            bundu_site::CSS_PATH,
            get(|| async {
                (
                    [
                        (header::CONTENT_TYPE, "text/css; charset=utf-8"),
                        (header::ETAG, bundu_site::CSS_ETAG),
                    ],
                    bundu_site::CSS,
                )
            }),
        );
    for (path, _, _) in assets::FILES {
        app = app.route(path, get(asset));
    }
    app.fallback(|| async { not_found() })
        .layer(middleware::from_fn(log_request))
}
async fn log_request(request: Request, next: Next) -> Response {
    let start = std::time::Instant::now();
    let method = request.method().clone();
    // Only log route templates, never a caller-supplied path or query.
    let path = request
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map(axum::extract::MatchedPath::as_str)
        .unwrap_or("<unmatched>")
        .to_owned();
    let response = next.run(request).await;
    bundu_site::ops::log_request(
        method.as_str(),
        &path,
        response.status().as_u16(),
        start.elapsed(),
    );
    response
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = router();
    let listener = tokio::net::TcpListener::bind(
        std::env::var("LISTEN_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into()),
    )
    .await?;
    eprintln!("Living Laboratory listening on {}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn pinned_native_replicas_converge_after_restart() {
        assert!(super::run().expect("execute the synthetic GSP scenario"));
    }
}
