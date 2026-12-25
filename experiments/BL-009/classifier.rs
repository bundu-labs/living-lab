//! BL-009 handwritten classifier. The harness appends the fixture calls.
struct Observation {
    reliable: bool,
    nodes: u8,
    snapshots: u8,
    replay: u8,
    fork_free: u8,
}

fn classify(o: Observation) -> &'static str {
    let evidence = [o.nodes, o.snapshots, o.replay, o.fork_free];
    assert!(evidence.iter().all(|&value| value <= 2));
    if !o.reliable {
        return "inconclusive";
    }
    if evidence.contains(&2) {
        return "negative";
    }
    if evidence.iter().all(|&value| value == 1) {
        return "positive";
    }
    "inconclusive"
}
