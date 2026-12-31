//! BL-001 on demand: two real GSP replicas, synthetic data, an in-memory relay. No clock, no
//! thread and no network, so the same code runs on the native server and in a Cloudflare Worker.

use gsp_sync::{Change, Config, Replica};

/// Runs the scenario: two replicas diverge offline, one restarts from its saved bytes, both
/// exchange what they queued. `true` when every convergence check holds.
///
/// # Errors
///
/// When a replica could not be created, written, saved or restored: the run then decides nothing.
pub fn run() -> Result<bool, String> {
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

/// The outcome of [`run`], in the words the page shows.
#[must_use]
pub fn outcome(ran: &Result<bool, String>) -> &'static str {
    match ran {
        Ok(true) => "Positive — replicas converged",
        Ok(false) => "Negative — convergence checks failed",
        Err(_) => "Inconclusive — execution error",
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pinned_native_replicas_converge_after_restart() {
        assert!(super::run().expect("execute the synthetic GSP scenario"));
    }
}
