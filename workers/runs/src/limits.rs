//! What keeps a stranger from running up the bill: a count of runs a day and of runs at once. Every
//! run has a hard end too (`sandbox.rs`), so the count bounds the cost.

use serde::{Deserialize, Serialize};

/// Runs at the same time.
pub const AT_ONCE: usize = 3;
/// A run that has not reported by now is over: its sandbox has stopped itself.
const GONE_MS: u64 = 120_000;
/// Finished runs that keep their own page.
const KEPT: usize = 500;

/// Why a run was not started.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Refused {
    /// The day's runs are used up. They start again at midnight UTC.
    Today,
    /// Every place is taken for the moment.
    Busy,
    /// This visitor asked too often.
    TooOften,
}

/// The counts, kept in one Durable Object so that they are exact.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    day: u64,
    started_today: u32,
    active: Vec<(String, u64)>,
    kept: Vec<String>,
    /// Runs since the start, by what they came to.
    pub totals: Totals,
}

/// The measure of whether this is any use: outside runs, and how many matched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    /// Runs started.
    pub started: u64,
    /// Runs that said the same as the published one.
    pub matched: u64,
    /// Runs that finished and said something else.
    pub differed: u64,
    /// Runs that did not finish.
    pub no_result: u64,
}

impl Ledger {
    /// Takes a place for a run, or says why not. A place counts from the start, whatever becomes of
    /// the run, because the start is what costs.
    ///
    /// # Errors
    ///
    /// The reason, when the day's runs or the places are used up.
    pub fn begin(&mut self, id: &str, now_ms: u64, daily: u32) -> Result<(), Refused> {
        let day = now_ms / 86_400_000;
        if day != self.day {
            self.day = day;
            self.started_today = 0;
        }
        self.active
            .retain(|(_, since)| now_ms.saturating_sub(*since) < GONE_MS);
        if self.started_today >= daily {
            return Err(Refused::Today);
        }
        if self.active.len() >= AT_ONCE {
            return Err(Refused::Busy);
        }
        self.started_today += 1;
        self.totals.started += 1;
        self.active.push((id.to_owned(), now_ms));
        Ok(())
    }

    /// Gives the place back and keeps the run. Returns the oldest run, if its page now goes.
    pub fn finish(&mut self, id: &str, verdict: crate::compare::Verdict) -> Option<String> {
        use crate::compare::Verdict;
        self.active.retain(|(active, _)| active != id);
        *match verdict {
            Verdict::Matches => &mut self.totals.matched,
            Verdict::Differs => &mut self.totals.differed,
            Verdict::NoResult => &mut self.totals.no_result,
        } += 1;
        self.kept.push(id.to_owned());
        (self.kept.len() > KEPT).then(|| self.kept.remove(0))
    }
}

/// What a visitor is counted by: their address, or its /64 for IPv6, where one person holds many.
/// Used for the limit alone. Never stored and never logged.
#[must_use]
pub fn visitor(address: &str) -> String {
    match address.parse() {
        Ok(std::net::IpAddr::V6(v6)) => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}:{:x}", s[0], s[1], s[2], s[3])
        }
        Ok(std::net::IpAddr::V4(v4)) => v4.to_string(),
        Err(_) => "unknown".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::Verdict;

    const DAY: u64 = 86_400_000;

    #[test]
    fn the_day_has_a_cap_and_the_next_day_starts_again() {
        let mut ledger = Ledger::default();
        for n in 0..2 {
            let id = n.to_string();
            assert_eq!(ledger.begin(&id, DAY, 2), Ok(()));
            ledger.finish(&id, Verdict::Matches);
        }
        assert_eq!(ledger.begin("c", DAY + 1, 2), Err(Refused::Today));
        assert_eq!(ledger.begin("c", 2 * DAY, 2), Ok(()));
        assert_eq!(ledger.begin("d", 2 * DAY, 0), Err(Refused::Today));
        assert_eq!((ledger.totals.started, ledger.totals.matched), (3, 2));
    }

    #[test]
    fn places_are_few_and_a_lost_run_gives_its_place_back() {
        let mut ledger = Ledger::default();
        for id in ["a", "b", "c"] {
            assert_eq!(ledger.begin(id, DAY, 100), Ok(()));
        }
        assert_eq!(ledger.begin("d", DAY, 100), Err(Refused::Busy));
        ledger.finish("b", Verdict::NoResult);
        assert_eq!(ledger.begin("d", DAY, 100), Ok(()));
        assert_eq!(ledger.begin("e", DAY + GONE_MS, 100), Ok(()));
    }

    #[test]
    fn only_the_newest_runs_keep_a_page() {
        let mut ledger = Ledger::default();
        for n in 0..KEPT {
            assert_eq!(ledger.finish(&n.to_string(), Verdict::Matches), None);
        }
        assert_eq!(ledger.finish("new", Verdict::Matches), Some("0".into()));
    }

    #[test]
    fn a_visitor_is_an_address_or_its_ipv6_network() {
        assert_eq!(visitor("192.0.2.7"), "192.0.2.7");
        assert_eq!(visitor("2001:db8:1:2:3:4:5:6"), "2001:db8:1:2");
        assert_eq!(visitor("2001:db8:1:2::9"), "2001:db8:1:2");
        assert_eq!(visitor("nonsense"), "unknown");
    }
}
