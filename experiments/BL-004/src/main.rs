//! BL-004: hybrid post-quantum file encryption against the pinned `age-hybrid`.
//! Runs every check, never stops at a failure, prints one JSON record.

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

use age_hybrid::{
    DecryptError, Decryptor, EncryptError, Encryptor, FileKey, Identity, IdentityTrait,
    RecipientTrait, Stanza, x25519,
};
use serde_json::{Value, json};

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

/// Plaintext bytes in one chunk of an age payload, and the tag that follows them.
const CHUNK: usize = 65_536;
const TAG: usize = 16;

/// One check: how many cases held, and the first few that did not.
struct Check {
    name: &'static str,
    cases: usize,
    broke: Vec<String>,
}

impl Check {
    fn new(name: &'static str) -> Self {
        Self {
            name,
            cases: 0,
            broke: Vec::new(),
        }
    }

    fn case(&mut self, held: bool, what: impl FnOnce() -> String) {
        self.cases += 1;
        if !held {
            self.broke.push(what());
        }
    }

    fn record(&self) -> Value {
        json!({
            "check": self.name,
            "cases": self.cases,
            "held": self.cases - self.broke.len(),
            "broke": self.broke.len(),
            "first_broken": self.broke.iter().take(20).collect::<Vec<_>>(),
        })
    }
}

/// Synthetic payload: a counter stream, so a misplaced block is visible.
fn payload(len: usize) -> Vec<u8> {
    (0..len.div_ceil(8) as u64)
        .flat_map(|n| n.wrapping_mul(0x9E37_79B9_7F4A_7C15).to_le_bytes())
        .take(len)
        .collect()
}

fn seal(recipients: &[&dyn RecipientTrait], plain: &[u8]) -> Fallible<Vec<u8>> {
    let mut file = Vec::new();
    let encryptor = Encryptor::with_recipients(recipients.iter().copied())?;
    let mut writer = encryptor.wrap_output(&mut file)?;
    writer.write_all(plain)?;
    writer.finish()?;
    Ok(file)
}

/// How reading a file ended.
enum End {
    Whole,
    Refused,
    Panicked,
}

/// Decrypts with the strict hybrid entry point; returns what was released and how it ended.
fn open(file: &[u8], identity: &Identity) -> (Vec<u8>, End) {
    let mut released = Vec::new();
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        age_hybrid::decrypt(file, identity)
            .map_err(|_| ())
            .and_then(|mut reader| reader.read_to_end(&mut released).map_err(|_| ()))
    }));
    let end = match outcome {
        Ok(Ok(_)) => End::Whole,
        Ok(Err(())) => End::Refused,
        Err(_) => End::Panicked,
    };
    (released, end)
}

/// A changed file must end in an error, and may only have released a true beginning.
fn must_refuse(check: &mut Check, file: &[u8], id: &Identity, plain: &[u8], what: &str) {
    let (released, end) = open(file, id);
    let honest = plain.starts_with(&released);
    check.case(matches!(end, End::Refused) && honest, || {
        let end = match end {
            End::Whole => "accepted",
            End::Refused => "refused after releasing wrong bytes",
            End::Panicked => "panicked",
        };
        format!("{what}: {end}")
    });
}

/// A writer that ignores the library's rule: same stanzas, no label.
struct Unlabelled<'a>(&'a dyn RecipientTrait);

impl RecipientTrait for Unlabelled<'_> {
    fn wrap_file_key(
        &self,
        file_key: &FileKey,
    ) -> Result<(Vec<Stanza>, BTreeSet<String>), EncryptError> {
        self.0
            .wrap_file_key(file_key)
            .map(|(stanzas, _)| (stanzas, BTreeSet::new()))
    }
}

fn round_trips(ids: &[Identity; 3]) -> Fallible<Check> {
    let mut check = Check::new("round trips");
    let mib = 1 << 20;
    let sizes = [
        0,
        1,
        15,
        16,
        17,
        1_000,
        CHUNK - 1,
        CHUNK,
        CHUNK + 1,
        2 * CHUNK - 1,
        2 * CHUNK,
        2 * CHUNK + 1,
        mib,
        16 * mib,
    ];
    let recipients = ids.each_ref().map(Identity::to_public);
    for size in sizes {
        let plain = payload(size);
        for count in [1, 3] {
            let to: Vec<&dyn RecipientTrait> = recipients
                .iter()
                .take(count)
                .map(|r| r as &dyn RecipientTrait)
                .collect();
            let file = seal(&to, &plain)?;
            for (n, id) in ids.iter().enumerate() {
                let (released, end) = open(&file, id);
                let held = if n < count {
                    matches!(end, End::Whole) && released == plain
                } else {
                    // Not a recipient: it must learn nothing.
                    matches!(end, End::Refused) && released.is_empty()
                };
                check.case(held, || {
                    format!("{size} bytes, {count} recipients, identity {n}")
                });
            }
        }
    }
    Ok(check)
}

fn single_bit_damage(id: &Identity) -> Fallible<Check> {
    let mut check = Check::new("single-bit damage");
    let to = id.to_public();
    let plain = payload(300);
    let file = seal(&[&to], &plain)?;
    for pos in 0..file.len() {
        for bit in 0..8 {
            let mut bad = file.clone();
            bad[pos] ^= 1 << bit;
            must_refuse(
                &mut check,
                &bad,
                id,
                &plain,
                &format!("small file, byte {pos} bit {bit}"),
            );
        }
    }

    let plain = payload(2 * CHUNK + 1_000);
    let mut file = seal(&[&to], &plain)?;
    let start = file.len() - (plain.len() + 3 * TAG);
    let mut positions = BTreeSet::new();
    for from in [start, start + CHUNK + TAG, start + 2 * (CHUNK + TAG)] {
        let to = (from + CHUNK + TAG).min(file.len());
        positions.extend(from..from + 32);
        positions.extend(to - 32..to);
    }
    let edges = positions.clone();
    positions.extend((0..2_000).map(|n| start + n * (file.len() - start) / 2_000));
    for pos in positions {
        // Every bit at a chunk's edges; one bit, varying with the position, elsewhere.
        let bits = if edges.contains(&pos) {
            0..8
        } else {
            pos % 8..pos % 8 + 1
        };
        for bit in bits {
            file[pos] ^= 1 << bit;
            must_refuse(
                &mut check,
                &file,
                id,
                &plain,
                &format!("three chunks, byte {pos} bit {bit}"),
            );
            file[pos] ^= 1 << bit;
        }
    }
    Ok(check)
}

fn truncation(id: &Identity) -> Fallible<Check> {
    let mut check = Check::new("truncation");
    let to = id.to_public();
    let plain = payload(300);
    let file = seal(&[&to], &plain)?;
    for len in 0..file.len() {
        must_refuse(
            &mut check,
            &file[..len],
            id,
            &plain,
            &format!("small file cut to {len}"),
        );
    }
    let plain = payload(3 * CHUNK);
    let file = seal(&[&to], &plain)?;
    let start = file.len() - 3 * (CHUNK + TAG);
    for chunk in 0..=3 {
        for off in [-1_isize, 0, 1] {
            let Some(len) = (start + chunk * (CHUNK + TAG)).checked_add_signed(off) else {
                continue;
            };
            if len < file.len() {
                must_refuse(
                    &mut check,
                    &file[..len],
                    id,
                    &plain,
                    &format!("cut at chunk {chunk} {off:+}"),
                );
            }
        }
    }
    Ok(check)
}

fn rearranged(id: &Identity) -> Fallible<Check> {
    let mut check = Check::new("rearranged files");
    let to = id.to_public();
    let plain = payload(3 * CHUNK);
    let file = seal(&[&to], &plain)?;
    let other = seal(&[&to], &plain)?;
    let size = CHUNK + TAG;
    let start = file.len() - 3 * size;
    let (head, body) = file.split_at(start);
    let chunk = |n: usize| &body[n * size..(n + 1) * size];
    let build = |parts: &[&[u8]]| [head, &parts.concat()].concat();
    let cases: [(&str, Vec<u8>); 8] = [
        (
            "first two chunks swapped",
            build(&[chunk(1), chunk(0), chunk(2)]),
        ),
        (
            "last two chunks swapped",
            build(&[chunk(0), chunk(2), chunk(1)]),
        ),
        ("first chunk dropped", build(&[chunk(1), chunk(2)])),
        ("middle chunk dropped", build(&[chunk(0), chunk(2)])),
        (
            "last chunk repeated",
            build(&[chunk(0), chunk(1), chunk(2), chunk(2)]),
        ),
        ("one byte appended", build(&[body, &[0]])),
        ("a second file appended", build(&[body, &other])),
        (
            "payload of another file under this header",
            [head, &other[start..]].concat(),
        ),
    ];
    for (what, bad) in &cases {
        must_refuse(&mut check, bad, id, &plain, what);
    }
    Ok(check)
}

fn downgrade(id: &Identity) -> Fallible<Check> {
    let mut check = Check::new("downgrade");
    let hybrid = id.to_public();
    let classical_id = x25519::Identity::generate();
    let classical = classical_id.to_public();
    let plain = payload(500);
    let opened_classically = |file: &[u8]| -> bool {
        Decryptor::new(file)
            .and_then(|d| d.decrypt(std::iter::once(&classical_id as &dyn IdentityTrait)))
            .is_ok()
    };

    let file = seal(&[&hybrid], &plain)?;
    check.case(!opened_classically(&file), || {
        "a hybrid file opened with an X25519 key".into()
    });
    let file = seal(&[&classical], &plain)?;
    must_refuse(
        &mut check,
        &file,
        id,
        &plain,
        "an X25519 file given to the hybrid reader",
    );
    for (order, pair) in [
        (
            "hybrid first",
            [&hybrid as &dyn RecipientTrait, &classical as _],
        ),
        ("X25519 first", [&classical as _, &hybrid as _]),
    ] {
        let mixed = Encryptor::with_recipients(pair.iter().copied());
        check.case(
            matches!(mixed, Err(EncryptError::IncompatibleRecipients)),
            || format!("the library mixed both key types, {order}"),
        );
    }

    // A writer that goes round the rule: the header is valid and has a second way in.
    let file = seal(&[&Unlabelled(&hybrid), &Unlabelled(&classical)], &plain)?;
    check.case(opened_classically(&file), || {
        "control: the mixed file should open with the X25519 key".into()
    });
    must_refuse(
        &mut check,
        &file,
        id,
        &plain,
        "a file with a second, classical way in (decrypt)",
    );
    let exclusive = age_hybrid::decrypt_exclusive(&file[..], id);
    check.case(
        matches!(exclusive, Err(DecryptError::InvalidHeader)),
        || "a file with a second, classical way in (decrypt_exclusive)".into(),
    );
    Ok(check)
}

/// Rotate one recipient, retaining a second. Old snapshots remain readable.
fn rotation(ids: &[Identity; 3]) -> Fallible<Check> {
    let mut check = Check::new("recipient rotation and historical access");
    let [old, retained, new] = ids;
    for size in [0, 160, CHUNK - 1, CHUNK, CHUNK + 1] {
        let plain = payload(size);
        for (epoch, first) in [(0, old), (1, new)] {
            let file = seal(&[&first.to_public(), &retained.to_public()], &plain)?;
            for (index, id) in ids.iter().enumerate() {
                let (bytes, end) = open(&file, id);
                let allowed = index == 1 || index == epoch * 2;
                let held = if allowed {
                    matches!(end, End::Whole) && bytes == plain
                } else {
                    matches!(end, End::Refused) && bytes.is_empty()
                };
                check.case(held, || {
                    format!("size={size} epoch={epoch} recipient={index} allowed={allowed}")
                });
            }
        }
    }
    Ok(check)
}

fn measurements(id: &Identity) -> Fallible<Value> {
    let hybrid = id.to_public();
    let classical_id = x25519::Identity::generate();
    let classical = classical_id.to_public();
    let mut overhead = Vec::new();
    for size in [0, 160, 1_000, 10_000, CHUNK, 1 << 20] {
        let plain = payload(size);
        overhead.push(json!({
            "payload_bytes": size,
            "hybrid_extra_bytes": seal(&[&hybrid], &plain)?.len() - size,
            "x25519_extra_bytes": seal(&[&classical], &plain)?.len() - size,
        }));
    }
    let median_us = |mut all: Vec<u128>| {
        all.sort_unstable();
        all[all.len() / 2]
    };
    let mut time = Vec::new();
    for (size, rounds) in [(1_000_usize, 200), (16 << 20, 7)] {
        let plain = payload(size);
        for (kind, to, by) in [
            (
                "hybrid",
                &hybrid as &dyn RecipientTrait,
                id as &dyn IdentityTrait,
            ),
            ("x25519", &classical as _, &classical_id as _),
        ] {
            let (mut encrypt, mut decrypt) = (Vec::new(), Vec::new());
            for _ in 0..rounds {
                let started = Instant::now();
                let file = seal(&[to], &plain)?;
                encrypt.push(started.elapsed().as_micros());
                let started = Instant::now();
                let mut out = Vec::with_capacity(size);
                Decryptor::new(&file[..])?
                    .decrypt(std::iter::once(by))?
                    .read_to_end(&mut out)?;
                decrypt.push(started.elapsed().as_micros());
                if out != plain {
                    return Err(format!("{kind}: incorrect benchmark output at {size}").into());
                }
            }
            time.push(json!({
                "kind": kind,
                "payload_bytes": size,
                "rounds": rounds,
                "encrypt_median_us": median_us(encrypt),
                "decrypt_median_us": median_us(decrypt),
            }));
        }
    }
    Ok(json!({"overhead": overhead, "time": time}))
}

fn main() -> Fallible<()> {
    // Panics are counted by the checks, not printed one by one.
    std::panic::set_hook(Box::new(|_| {}));
    let ids = [[1; 32], [2; 32], [3; 32]].map(Identity::from_seed);
    let checks = [
        round_trips(&ids)?,
        single_bit_damage(&ids[0])?,
        truncation(&ids[0])?,
        rearranged(&ids[0])?,
        downgrade(&ids[0])?,
        rotation(&ids)?,
    ];
    let record = json!({
        "experiment": "BL-004",
        "checks": checks.iter().map(Check::record).collect::<Vec<_>>(),
        "every_check_held": checks.iter().all(|c| c.broke.is_empty()),
        "measurements": measurements(&ids[0])?,
    });
    println!("{}", serde_json::to_string_pretty(&record)?);
    Ok(())
}
