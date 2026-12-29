# Cloudflare Workers

- `site/` is the Worker `living-lab-site`: lab.bundu.org, rendered by the same Rust code as `server/`.
- `runs/` is the Worker `living-lab-runs`: it runs a published test again for a visitor, in a fresh
  Cloudflare sandbox. It has no address of its own. Only `site/` reaches it, by a service binding.

Both the native server and the Worker call `living_lab_server` for every page, so a change to a page
changes both. What differs is only the web server around it: axum and tokio on a machine, workers-rs
on Cloudflare. CI runs the two side by side and compares every address byte for byte
(`site/check-parity.py`).

## Run it on your own machine

```bash
rustup target add wasm32-unknown-unknown
cargo install worker-build --version 0.10.0 --locked
cd workers/site
npx wrangler@4.177.0 dev                                             # the site alone
npx wrangler@4.177.0 dev -c wrangler.jsonc -c ../runs/wrangler.jsonc # with reruns (needs Docker)
```

## Reruns: what keeps them safe and cheap

- A request names one of the open tests (`runs/src/tests_open.rs`). It carries no code or input.
- Each run gets a new sandbox: its own small virtual machine, with no internet, no shell and no
  secret. It is destroyed after the run, and stops by itself after 90 seconds if that fails.
- At most 100 runs a day (`RUNS_A_DAY`, where 0 closes them), three at once, and three a minute for
  one visitor. The visitor's address is used for that limit alone. It is never stored.
- The last 500 runs keep their page. `GET /totals` counts all runs and how many matched.

To open another test: add its build to `runs/Dockerfile`, its entry to `tests_open.rs` and its id to
`server/src/rerun.rs`. A test fits if it passes or fails on counts, needs no network and ends within
a minute.

## Going live

Nothing here deploys itself, and no route is configured. The owner attaches the domain by hand.
Deploy `runs/` first, because `site/` is bound to it:

```bash
cd workers/runs && npx wrangler@4.177.0 deploy --var LAB_REVISION:$(git rev-parse HEAD)
cd ../site && npx wrangler@4.177.0 deploy
```

Then run `site/check-parity.py` against the new site before the domain moves. The way back is to
point the domain at the host that served it before.
