# Cloudflare Workers

- `site/` is the Worker `living-lab-site`: lab.bundu.org, rendered by the same Rust code as `server/`.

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

A merge to `main` does not change the site. A minor or major release does: run the workflow
**Go live**, or publish a release whose tag ends in `.0`. It moves the branch `live` to that release,
and Cloudflare builds `live` into the Worker `living-lab-site`.

The domain is attached in Cloudflare by hand, so it is not in `wrangler.jsonc`. Before the domain
moves for the first time, run `check-parity.py` against the deployed Worker (it takes `https://`
addresses too). The way back is to point the domain at the host that served it before.
