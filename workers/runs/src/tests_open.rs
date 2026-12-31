//! The published tests a visitor may run again. Nothing else can be started: a request names one of
//! these, and carries no code, no command and no input.

/// A published test that is open to visitors.
pub struct OpenTest {
    /// The experiment, as in the register.
    pub experiment: &'static str,
    /// What runs inside the sandbox.
    pub command: &'static [&'static str],
    /// The implementation under test, and the exact revision the image builds.
    pub implementation: (&'static str, &'static str),
    /// The published run a visitor's run is compared with.
    pub published_run: &'static str,
    /// What that run printed, as committed.
    pub published_output: &'static str,
}

/// BL-004 first: it needs no network, takes seconds, and passes or fails on counts, not on speed.
pub const OPEN: &[OpenTest] = &[OpenTest {
    experiment: "BL-004",
    command: &["/bl-004"],
    implementation: (
        "bundu-labs/age-hybrid",
        "d201a00d308c5b6623d001f345cde19044ef3c77",
    ),
    published_run: "BL-004-2026-12-27-recipient-rotation",
    published_output: include_str!("../../../experiments/BL-004/evidence/2026-12-27-rotation.json"),
}];

/// The open test for an experiment, by its lower-case id.
#[must_use]
pub fn find(id: &str) -> Option<&'static OpenTest> {
    OPEN.iter()
        .find(|t| t.experiment.to_ascii_lowercase() == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_image_builds_the_revision_the_published_run_used() {
        let test = find("bl-004").unwrap();
        let manifest = include_str!("../../../experiments/BL-004/Cargo.toml");
        let published = include_str!("../../../results/BL-004/2026-12-27-recipient-rotation.json");
        for text in [manifest, published] {
            assert!(text.contains(test.implementation.1));
        }
        assert!(published.contains(test.published_run));
        assert!(find("bl-008").is_none() && find("").is_none());
    }
}
