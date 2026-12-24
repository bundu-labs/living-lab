//! BL-003: a synthetic Cell between a file and a SiafuDB row, with the pinned
//! `siafudb-cell` and `siafudb-core`. Runs every check, never stops at a failure,
//! prints one JSON record.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::{Map, Value, json};
use siafudb_cell::{
    SigningKey, canonicalize, content, hash, parse, seal, stringify, validate, verify_proof,
};
use siafudb_core::SiafuDB;

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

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
            "first_broken": self.broke.iter().take(5).collect::<Vec<_>>(),
        })
    }
}

fn note(id: &str, name: &str, text: &Value) -> Value {
    json!({
        "@context": ["https://schema.org", "https://standards.bundu.org/cell/v0.1"],
        "@type": "NoteDigitalDocument",
        "@id": format!("urn:cell:{id}"),
        "name": name,
        "dateCreated": "2026-12-24",
        "text": text,
        "cell:version": 1,
    })
}

fn with(cell: &Value, patch: &Value) -> Value {
    let mut out: Map<String, Value> = cell.as_object().cloned().unwrap_or_default();
    for (key, value) in patch.as_object().into_iter().flatten() {
        out.insert(key.clone(), value.clone());
    }
    Value::Object(out)
}

/// The awkward cells, unsealed. Every one is inside what the draft defines.
fn awkward() -> Vec<(&'static str, Value)> {
    let plain = |id: &str| note(id, "Synthetic", &json!("Written on {{dateCreated}}."));
    vec![
        (
            "1 MiB of Markdown",
            note(
                "long",
                "Synthetic",
                &json!("- ubuntu, *umuzi* and `honey`\n".repeat(36_000)),
            ),
        ),
        (
            "several languages",
            note(
                "languages",
                "Synthetic",
                &json!({"en": "Written on {{dateCreated}}.", "sn": "Zvakanyorwa musi wa{{dateCreated}}.", "ar": "كُتب في {{dateCreated}}"}),
            ),
        ),
        (
            "terms JSON-LD does not know",
            with(
                &plain("unknown"),
                &json!({"x:unknown": {"deep": [1, [2, {"a": null}]]}, "notInAnyContext": true, "": "an empty name"}),
            ),
        ),
        (
            "names that sort differently in UTF-8 and UTF-16",
            with(
                &plain("order"),
                &json!({"\u{fb33}": 1, "\u{1f41c}": 2, "\u{20ac}": 3, "a": 4, "A": 5, "\u{e9}": 6}),
            ),
        ),
        (
            "unusual numbers",
            with(
                &plain("numbers"),
                &json!({"numbers": [0.1, -0.0, 1e21, 1e-7, 5e-324, 1.797_693_134_862_315_7e308, 9_007_199_254_740_991_i64, -1, 100.0, 333_333_333.333_333_3]}),
            ),
        ),
        (
            "control characters and line endings",
            with(
                &plain("control"),
                &json!({"description": "tab\t null\u{0} bell\u{7} cr\r\n ls\u{2028} bom\u{feff} end "}),
            ),
        ),
        (
            "text that looks like a query",
            with(
                &plain("query"),
                &json!({"name": "'}) DETACH DELETE n // $cell \\' \" {{", "description": "\\u0041 stays as written"}),
            ),
        ),
        (
            "an emoji and right-to-left name",
            with(&plain("emoji"), &json!({"name": "🐜👩🏾‍🌾 مثال Chinhoyi"})),
        ),
        (
            "60 levels of nesting",
            with(
                &plain("deep"),
                &json!({"nested": (0..60).fold(json!("core"), |v, _| json!({"in": v}))}),
            ),
        ),
    ]
}

/// Every sealed cell as `(name, file text)`.
fn cells(key: &SigningKey) -> Fallible<Vec<(String, String)>> {
    let mut all: Vec<(String, String)> = living_lab_fixtures::notes(2026, 200)
        .iter()
        .map(|n| {
            let cell = note(
                &n.id,
                &n.id,
                &json!(format!("{} on {{{{dateCreated}}}}.", n.body)),
            );
            (n.id.clone(), stringify(&seal(&cell, key)))
        })
        .collect();
    for (name, cell) in awkward() {
        all.push((name.into(), stringify(&seal(&cell, key))));
    }
    let first = seal(&note("chain", "One", &json!("First.")), key);
    let second = seal(
        &with(
            &note("chain", "Two", &json!("Second.")),
            &json!({"cell:version": 2, "cell:previous": first["cell:hash"]}),
        ),
        key,
    );
    let report = validate(&second, Some(&first));
    if !report.errors.is_empty() {
        return Err(format!("the version chain is not valid: {:?}", report.errors).into());
    }
    all.push(("chain, version 1".into(), stringify(&first)));
    all.push(("chain, version 2".into(), stringify(&second)));
    let indented = seal(&note("indented", "Indented", &json!("Spaces.")), key);
    all.push((
        "an indented file with a final newline".into(),
        format!("{}\n", serde_json::to_string_pretty(&indented)?),
    ));
    Ok(all)
}

fn read_back(db: &SiafuDB, row: usize) -> Fallible<Option<String>> {
    let found = db.query_with_params(
        "MATCH (c:Cell {row: $row}) RETURN c.cell",
        json!({ "row": row })
            .as_object()
            .ok_or("an object")?
            .clone(),
    )?;
    Ok(match found.rows.as_slice() {
        [one] => one.first().and_then(Value::as_str).map(str::to_owned),
        _ => None,
    })
}

/// Question 1: the text of the cell as one property of a node keyed by `@id`.
fn as_a_property(dir: &Path, all: &[(String, String)], key: &SigningKey) -> Fallible<Check> {
    let mut check = Check::new("as a node property: file, database, reopened, snapshot, file");
    let public = key.verifying_key();
    let files = dir.join("cells");
    fs::create_dir_all(&files)?;
    for (row, (_, text)) in all.iter().enumerate() {
        fs::write(files.join(format!("{row}.cell")), text)?;
    }
    let path = dir.join("pod.siafu");
    let mut refused = Vec::new();
    {
        let db = SiafuDB::open(&path)?;
        for (row, (name, _)) in all.iter().enumerate() {
            let text = fs::read_to_string(files.join(format!("{row}.cell")))?;
            let id = parse(&text)?["@id"].clone();
            let bound = json!({"id": id, "row": row, "cell": text});
            if let Err(e) = db.execute_with_params(
                "CREATE (:Cell {id: $id, row: $row, cell: $cell})",
                bound.as_object().ok_or("an object")?.clone(),
            ) {
                refused.push(format!("{name}: not stored: {e}"));
            }
        }
    }
    let db = SiafuDB::open(&path)?;
    let copy = SiafuDB::from_snapshot(&db.export_snapshot()?)?;
    for (row, (name, text)) in all.iter().enumerate() {
        let before = parse(text)?;
        for (step, source) in [("reopened database", &db), ("snapshot", &copy)] {
            let stored = read_back(source, row)?;
            let out = dir.join("out.cell");
            fs::write(&out, stored.as_deref().unwrap_or_default())?;
            let back = fs::read(&out)?;
            check.case(back == text.as_bytes(), || {
                format!("{name}: bytes differ after the {step}")
            });
            let after = parse(&String::from_utf8_lossy(&back)).unwrap_or(Value::Null);
            check.case(
                canonicalize(&after) == canonicalize(&before) && hash(&after) == hash(&before),
                || format!("{name}: canonical form or hash differs after the {step}"),
            );
            check.case(
                validate(&after, None).errors.is_empty() && verify_proof(&after, &public),
                || {
                    format!(
                        "{name}: no longer valid and signed after the {step}: {:?}",
                        validate(&after, None).errors
                    )
                },
            );
        }
    }
    check.broke.extend(refused);
    Ok(check)
}

/// Question 2: the one call that takes a JSON document.
fn as_a_document(all: &[(String, String)]) -> Fallible<(Check, Value)> {
    let mut check = Check::new("through the document call (doc_insert)");
    let db = SiafuDB::in_memory()?;
    for (name, text) in all {
        let outcome = db.doc_insert("cell", parse(text)?);
        check.case(outcome.is_ok(), || {
            format!(
                "{name}: {}",
                outcome.err().map_or(String::new(), |e| e.to_string())
            )
        });
    }
    // Control: the call does work, for a document with plain member names.
    let control = db
        .doc_insert("control", json!({"name": "Synthetic", "year": 2026}))
        .is_ok();
    Ok((check, json!({"control_document_accepted": control})))
}

/// Whether a reader who checks a cell would accept these bytes as sound.
fn accepted(bytes: &[u8], key: &SigningKey) -> Option<Value> {
    let cell = parse(std::str::from_utf8(bytes).ok()?).ok()?;
    let sound =
        validate(&cell, None).errors.is_empty() && verify_proof(&cell, &key.verifying_key());
    sound.then_some(cell)
}

/// Question 3: a sealed cell, cut short or with one bit changed.
fn damage(key: &SigningKey) -> (Vec<Check>, Value) {
    let sealed = seal(
        &with(
            &note("damage", "Synthetic", &json!("Written on {{dateCreated}}.")),
            &json!({"numberOfPages": 12, "isFamilyFriendly": true}),
        ),
        key,
    );
    let text = stringify(&sealed);
    let whole = text.as_bytes();

    let mut cut = Check::new("cut at every length");
    for len in 0..whole.len() {
        cut.case(accepted(&whole[..len], key).is_none(), || {
            format!("cut to {len} of {} bytes was accepted", whole.len())
        });
    }

    let mut flips = Check::new("every single bit flipped");
    let mut content_changed = 0;
    let mut where_accepted: BTreeMap<String, u32> = BTreeMap::new();
    for pos in 0..whole.len() {
        for bit in 0..8 {
            let mut bad = whole.to_vec();
            bad[pos] ^= 1 << bit;
            let passed = accepted(&bad, key);
            if let Some(cell) = &passed {
                // What a reader would now see: the facts and words, or only the envelope?
                content_changed +=
                    u32::from(canonicalize(&content(cell)) != canonicalize(&content(&sealed)));
                for part in ["type", "cryptosuite", "proofValue"] {
                    if cell["proof"][part] != sealed["proof"][part] {
                        *where_accepted.entry(format!("proof.{part}")).or_default() += 1;
                    }
                }
            }
            flips.case(passed.is_none(), || {
                let from = pos.saturating_sub(24);
                let to = (pos + 16).min(bad.len());
                format!(
                    "byte {pos} bit {bit} accepted, near: {}",
                    String::from_utf8_lossy(&bad[from..to])
                )
            });
        }
    }
    let accepted_changes = json!({
        "facts_or_words_changed": content_changed,
        "member_changed_or_renamed": where_accepted,
    });
    (vec![cut, flips], accepted_changes)
}

/// Question 4: what the draft leaves open. Recorded, not judged.
fn undecided(key: &SigningKey) -> Value {
    let named = |name: &str| seal(&note("open", name, &json!("Same person.")), key);
    let (composed, decomposed) = (named("Zoe\u{308}"), named("Zo\u{eb}"));
    let number = |digits: &str| {
        let text = format!(
            r#"{{"@context":"https://schema.org","@type":"Thing","@id":"urn:cell:open","identifier":{digits},"cell:version":1}}"#
        );
        parse(&text).map(|cell| hash(&cell)).unwrap_or_default()
    };
    json!({
        "same_name_in_two_unicode_forms": {
            "both_valid": validate(&composed, None).errors.is_empty()
                && validate(&decomposed, None).errors.is_empty(),
            "same_hash": composed["cell:hash"] == decomposed["cell:hash"],
        },
        "two_whole_numbers_beyond_2_to_the_53": {
            "numbers": ["9007199254740992", "9007199254740993"],
            "same_hash": number("9007199254740992") == number("9007199254740993"),
        },
    })
}

fn main() -> Fallible<()> {
    // A fixed test key: synthetic data, never a person's.
    let key = SigningKey::from_bytes(&[7; 32]);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/bl-003-work");
    // Left over from a run that stopped halfway, if it exists at all.
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    let all = cells(&key)?;
    let property = as_a_property(&dir, &all, &key)?;
    let (document, control) = as_a_document(&all)?;
    let (damaged, accepted_changes) = damage(&key);
    let record = json!({
        "experiment": "BL-003",
        "cells": all.len(),
        "1_as_a_property": property.record(),
        "2_as_a_document": document.record(),
        "2_control": control,
        "3_damage": damaged.iter().map(Check::record).collect::<Vec<_>>(),
        "3_what_the_accepted_changes_touch": accepted_changes,
        "4_undecided": undecided(&key),
    });
    fs::remove_dir_all(&dir)?;
    println!("{}", serde_json::to_string_pretty(&record)?);
    Ok(())
}
