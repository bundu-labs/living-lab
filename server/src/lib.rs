//! lab.bundu.org in Rust: every page of the laboratory, framed in Mzizi's docs shell through
//! `bundu-site` (the frame standards.bundu.org and vocab.bundu.org share), and the static files
//! they need.
//!
//! [`pages`] renders each page to a string and has no web framework in it; the native server
//! (`src/main.rs`, axum) and the Cloudflare Worker (`workers/site`, workers-rs) serve them, and
//! the tests audit them directly.

pub mod assets;
pub mod bl001;
pub mod pages;
pub mod rerun;
