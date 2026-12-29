# Cloudflare Workers

| Directory | Worker            | What it is                                                          |
| --------- | ----------------- | ------------------------------------------------------------------- |
| `site/`   | `living-lab-site` | lab.bundu.org: the pages of `server/`, rendered by the same Rust code |

Both the native server and the Worker call `living_lab_server` for every page, so a change to a page
changes both. What differs is only the web server around it: axum and tokio on a machine, workers-rs
on Cloudflare. CI runs the two side by side and compares every address byte for byte
(`site/check-parity.py`).

## Run it on your own machine

```bash
rustup target add wasm32-unknown-unknown
cargo install worker-build --version 0.10.0 --locked
cd workers/site
npx wrangler@4.177.0 dev
```

## Going live

Nothing here deploys itself, and no route is configured. The owner attaches the domain by hand.
Before that, run `check-parity.py` against the deployed Worker. The way back is to point the domain
at the host that served it before.
