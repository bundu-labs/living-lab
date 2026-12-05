//! Deterministic synthetic fixtures. Nothing here resembles personal data:
//! every value is derived from a seed and a counter.

/// Small deterministic generator (SplitMix64). Not for cryptography.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    /// Create a generator from a seed.
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Next pseudo-random value.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// A synthetic note record used as the payload in sync experiments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntheticNote {
    /// Identifier, `note-` plus a counter.
    pub id: String,
    /// Body text built from a fixed word list.
    pub body: String,
}

const WORDS: [&str; 8] = [
    "ubuntu", "umuzi", "honey", "cell", "relay", "sync", "ledger", "river",
];

/// Generate `count` synthetic notes, identical for identical seeds.
pub fn notes(seed: u64, count: usize) -> Vec<SyntheticNote> {
    let mut rng = Rng::new(seed);
    (0..count)
        .map(|i| {
            let words: Vec<&str> = (0..4)
                .map(|_| WORDS[(rng.next_u64() % WORDS.len() as u64) as usize])
                .collect();
            SyntheticNote {
                id: format!("note-{i:04}"),
                body: words.join(" "),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic() {
        assert_eq!(notes(7, 10), notes(7, 10));
    }

    #[test]
    fn seeds_differ() {
        assert_ne!(notes(1, 10), notes(2, 10));
    }

    #[test]
    fn count_respected() {
        assert_eq!(notes(3, 25).len(), 25);
    }
}
