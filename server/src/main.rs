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
use living_lab_server::{assets, bl001, pages};

async fn execute() -> Html<String> {
    let started = std::time::Instant::now();
    let ran = tokio::task::spawn_blocking(bl001::run)
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
    Html(pages::observed(
        bl001::outcome(&ran),
        &pages::Host::Native {
            elapsed_ms: started.elapsed().as_millis(),
        },
    ))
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
