//! `living-lab`: validate results, print the schema and list experiments.
//!
//! Usage:
//!   living-lab schema                 print the results JSON Schema
//!   living-lab validate <path>...     validate result files or directories
//!   living-lab list [experiments-dir] list experiment definitions

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn json_files(path: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if path.is_dir() {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(path)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        entries.sort();
        for p in entries {
            json_files(&p, out)?;
        }
    } else if path.extension().is_some_and(|e| e == "json") {
        out.push(path.to_path_buf());
    }
    Ok(())
}

fn validate(paths: &[String]) -> ExitCode {
    let mut files = Vec::new();
    for p in paths {
        if let Err(e) = json_files(Path::new(p), &mut files) {
            eprintln!("error: {p}: {e}");
            return ExitCode::FAILURE;
        }
    }
    let mut failed = false;
    let mut seen = std::collections::BTreeSet::new();
    for f in &files {
        let text = match std::fs::read_to_string(f) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("FAIL {}: {e}", f.display());
                failed = true;
                continue;
            }
        };
        let doc: serde_json::Value = match serde_json::from_str(&text) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("FAIL {}: invalid JSON: {e}", f.display());
                failed = true;
                continue;
            }
        };
        match living_lab_results::validate(&doc) {
            Ok(r) => {
                if !seen.insert(r.run_id.clone()) {
                    eprintln!("FAIL {}: duplicate run_id {}", f.display(), r.run_id);
                    failed = true;
                } else {
                    println!("ok   {} ({} {:?})", f.display(), r.run_id, r.status);
                }
            }
            Err(e) => {
                eprintln!("FAIL {}: {e}", f.display());
                failed = true;
            }
        }
    }
    println!("{} result file(s) checked", files.len());
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn list(dir: &str) -> ExitCode {
    match std::fs::read_dir(dir) {
        Ok(rd) => {
            let mut names: Vec<String> = rd
                .filter_map(|e| e.ok())
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            for n in names {
                println!("{n}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {dir}: {e}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("schema") => {
            print!("{}", living_lab_results::schema_json());
            ExitCode::SUCCESS
        }
        Some("validate") if args.len() > 1 => validate(&args[1..]),
        Some("list") => list(args.get(1).map_or("experiments", String::as_str)),
        _ => {
            eprintln!("usage: living-lab <schema | validate <path>... | list [dir]>");
            ExitCode::from(2)
        }
    }
}
