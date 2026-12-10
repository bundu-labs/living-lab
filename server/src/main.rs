//! Native laboratory server using the canonical Standards shell.
use axum::{
    Router,
    extract::Request,
    http::{StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use bundu_site::{NavLink, Page};
use gsp_sync::{Change, Config, Replica};

mod public;

fn page(path: &str, title: &str, body: &str) -> Html<String> {
    Html(bundu_site::render_html(
        Page {
            path: path.into(),
            canonical: true,
            origin: "https://lab.bundu.org".into(),
            title: title.into(),
            description: "Open reproducible Bundu research".into(),
            brand: "Bundu Living Laboratory".into(),
            links: vec![
                NavLink::new("Experiments", "/experiments"),
                NavLink::new("Results", "/results"),
                NavLink::new("Charter", "/charter"),
                NavLink::new("Demo", "/demo"),
                NavLink::new("Standards", "https://standards.bundu.org"),
            ],
            json_label: "JSON".into(),
            json_ld: None,
            page_json: None,
        },
        "",
        "<a href=\"https://www.bundu.org\">Bundu Foundation</a>",
        body,
    ))
}

async fn home() -> Html<String> {
    page(
        "/",
        "Bundu Living Laboratory",
        "<h1>Living Laboratory</h1><p>Building for a world beyond Web3.</p><p>Open research with positive, negative and inconclusive outcomes.</p><p><a href=\"/experiments\">Run an experiment</a></p>",
    )
}
async fn experiments() -> Html<String> {
    page(
        "/experiments",
        "Experiments",
        &format!(
            "<h1>Experiments</h1>{}<h2>BL-001 — Native replica convergence</h2><p>Execute real GSP replicas with synthetic data and an in-memory relay. This is not a browser or network test.</p><form method=\"post\" action=\"/experiments/bl-001/run\"><button type=\"submit\">Run experiment</button></form><p><a href=\"https://github.com/bundu-labs/living-lab/tree/main/results\">Published evidence</a></p>",
            public::experiment_list()
        ),
    )
}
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
    page(
        "/experiments/bl-001/run",
        "Observed result",
        &format!(
            "<h1>Observed result</h1><p>{outcome}</p><p>Elapsed: {} ms</p><p>Native synthetic run; not a published research result or browser test.</p><p><a href=\"/experiments\">Run again</a></p>",
            started.elapsed().as_millis()
        ),
    )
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
    let app = Router::new()
        .merge(public::router())
        .route("/", get(home))
        .route("/experiments", get(experiments))
        .route("/experiments/bl-001/run", post(execute))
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
            get(|| async { ([(header::CONTENT_TYPE, "text/css")], bundu_site::CSS) }),
        )
        .fallback(|| async { (StatusCode::NOT_FOUND, "Not found").into_response() })
        .layer(middleware::from_fn(log_request));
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
