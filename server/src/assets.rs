//! The static files every page needs: the official Bundu mark (copper, a light-surface and a
//! dark-surface pair, as www.bundu.org ships it) and `copy.js`, which drives the frame's "Copy this
//! page as" control. Copied byte for byte from bundu-labs/bundu-standards (`src/brand/`,
//! `src/copy.js`), the same files standards.bundu.org and vocab.bundu.org serve. Never redrawn.

/// The shared stylesheet, its address and its tag, for the servers that send it.
pub use bundu_site::{CSS, CSS_ETAG, CSS_PATH};

/// `(path, content type, bytes)` for each file.
pub const FILES: &[(&str, &str, &[u8])] = &[
    (
        "/favicon-32x32.png",
        "image/png",
        include_bytes!("../public/favicon-32x32.png"),
    ),
    (
        "/favicon-16x16.png",
        "image/png",
        include_bytes!("../public/favicon-16x16.png"),
    ),
    (
        "/favicon-32x32-dark.png",
        "image/png",
        include_bytes!("../public/favicon-32x32-dark.png"),
    ),
    (
        "/favicon-16x16-dark.png",
        "image/png",
        include_bytes!("../public/favicon-16x16-dark.png"),
    ),
    (
        "/apple-touch-icon.png",
        "image/png",
        include_bytes!("../public/apple-touch-icon.png"),
    ),
    (
        "/favicon.ico",
        "image/x-icon",
        include_bytes!("../public/favicon.ico"),
    ),
    (
        "/copy.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../public/copy.js"),
    ),
];

/// The file at `path`, with its content type.
#[must_use]
pub fn find(path: &str) -> Option<(&'static str, &'static [u8])> {
    FILES
        .iter()
        .find(|(p, _, _)| *p == path)
        .map(|(_, t, b)| (*t, *b))
}
