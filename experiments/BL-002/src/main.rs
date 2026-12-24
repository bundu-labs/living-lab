//! BL-002: run the upstream browser suite many times and count what happened.
//!
//! Usage:
//!   bl-002 run <siafudb-web dir> <out dir> <first run> <runs>
//!   bl-002 summarise <reports dir> <planned runs>
//!
//! `run` starts vitest once per run in a fresh process, never retries and never
//! stops at a failure. `summarise` reads every report under a directory and
//! prints one JSON summary. Neither changes the suite or its timeouts.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

use serde::Serialize;
use serde_json::{Value, json};

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

const SUITE: &str = "test/e2e/sync.e2e.ts";

fn run_once(package: &Path, out: &Path, index: u32) -> Fallible<Value> {
    let report = out.join(format!("run-{index:03}.report.json"));
    let log = File::create(out.join(format!("run-{index:03}.log")))?;
    let started = Instant::now();
    let status = Command::new("npx")
        .args(["vitest", "run", "--config", "vitest.e2e.config.ts", SUITE])
        .args(["--reporter=default", "--reporter=json"])
        .arg(format!("--outputFile.json={}", report.display()))
        .current_dir(package)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .status()?;
    Ok(json!({
        "run": index,
        "exit_code": status.code(),
        "wall_ms": u64::try_from(started.elapsed().as_millis())?,
        "report_written": report.exists(),
    }))
}

fn run(package: &str, out: &str, first: u32, runs: u32) -> Fallible<()> {
    fs::create_dir_all(out)?;
    let out = fs::canonicalize(out)?;
    for index in first..first + runs {
        let meta = run_once(Path::new(package), &out, index)?;
        println!("{meta}");
        fs::write(
            out.join(format!("run-{index:03}.meta.json")),
            meta.to_string(),
        )?;
    }
    Ok(())
}

/// One failing test in one run.
#[derive(Debug, Serialize, PartialEq, Eq)]
struct Failure {
    run: u64,
    test: String,
    duration_ms: u64,
    message: String,
}

/// How long one test took over the runs in which it passed.
#[derive(Debug, Serialize, PartialEq, Eq)]
struct Timing {
    passed: usize,
    median_ms: u64,
    max_ms: u64,
}

/// What a set of runs showed.
#[derive(Debug, Serialize)]
struct Summary {
    planned_runs: u64,
    completed_runs: u64,
    incomplete_runs: Vec<u64>,
    runs_with_a_failure: u64,
    /// 95% Wilson interval for the share of runs that fail.
    failure_rate_95: (f64, f64),
    tests_per_run: Vec<u64>,
    skipped_tests: u64,
    failures: Vec<Failure>,
    timings: BTreeMap<String, Timing>,
}

/// 95% Wilson score interval for `failed` of `total`.
fn wilson(failed: u64, total: u64) -> (f64, f64) {
    if total == 0 {
        return (0.0, 1.0);
    }
    #[allow(clippy::cast_precision_loss)]
    let (k, n) = (failed as f64, total as f64);
    let z = 1.96_f64;
    let p = k / n;
    let centre = p + z * z / (2.0 * n);
    let spread = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt();
    let scale = 1.0 + z * z / n;
    let round = |x: f64| (x * 10_000.0).round() / 10_000.0;
    (
        round(((centre - spread) / scale).max(0.0)),
        round(((centre + spread) / scale).min(1.0)),
    )
}

fn files(dir: &Path, suffix: &str, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            files(&path, suffix, out)?;
        } else if path.to_string_lossy().ends_with(suffix) {
            out.push(path);
        }
    }
    Ok(())
}

fn millis(value: &Value) -> u64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ms = value.as_f64().unwrap_or(0.0).max(0.0).round() as u64;
    ms
}

/// Count the runs given as `(run number, report if one was written)`.
fn summarise(planned: u64, runs: &[(u64, Option<Value>)]) -> Summary {
    let mut incomplete_runs = Vec::new();
    let mut failures = Vec::new();
    let mut failing = 0;
    let mut skipped_tests = 0;
    let mut tests_per_run = Vec::new();
    let mut durations: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for (run, report) in runs {
        let tests: Vec<&Value> = report
            .iter()
            .flat_map(|r| r["testResults"].as_array().into_iter().flatten())
            .flat_map(|f| f["assertionResults"].as_array().into_iter().flatten())
            .collect();
        if tests.is_empty() {
            incomplete_runs.push(*run);
            continue;
        }
        let count = tests.len() as u64;
        if !tests_per_run.contains(&count) {
            tests_per_run.push(count);
        }
        let mut failed = false;
        for test in tests {
            let title = test["title"].as_str().unwrap_or("?").to_owned();
            match test["status"].as_str() {
                Some("passed") => durations
                    .entry(title)
                    .or_default()
                    .push(millis(&test["duration"])),
                Some("failed") => {
                    failed = true;
                    let message = test["failureMessages"][0].as_str().unwrap_or("");
                    failures.push(Failure {
                        run: *run,
                        test: title,
                        duration_ms: millis(&test["duration"]),
                        message: message.chars().take(1_500).collect(),
                    });
                }
                _ => skipped_tests += 1,
            }
        }
        failing += u64::from(failed);
    }
    let completed = runs.len() as u64 - incomplete_runs.len() as u64;
    Summary {
        planned_runs: planned,
        completed_runs: completed,
        incomplete_runs,
        runs_with_a_failure: failing,
        failure_rate_95: wilson(failing, completed),
        tests_per_run,
        skipped_tests,
        failures,
        timings: durations
            .into_iter()
            .map(|(title, mut all)| {
                all.sort_unstable();
                let timing = Timing {
                    passed: all.len(),
                    median_ms: all[all.len() / 2],
                    max_ms: all[all.len() - 1],
                };
                (title, timing)
            })
            .collect(),
    }
}

fn summarise_dir(dir: &str, planned: u64) -> Fallible<()> {
    let mut metas = Vec::new();
    files(Path::new(dir), ".meta.json", &mut metas)?;
    metas.sort();
    let mut runs = Vec::new();
    for meta in metas {
        let number: Value = serde_json::from_str(&fs::read_to_string(&meta)?)?;
        let report = PathBuf::from(meta.to_string_lossy().replace(".meta.json", ".report.json"));
        let report = fs::read_to_string(report)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        runs.push((number["run"].as_u64().unwrap_or(0), report));
    }
    runs.sort_by_key(|(run, _)| *run);
    println!(
        "{}",
        serde_json::to_string_pretty(&summarise(planned, &runs))?
    );
    Ok(())
}

fn main() -> ExitCode {
    // Arguments only select a subcommand; nothing here is a security decision.
    // nosemgrep: rust.lang.security.args-os.args-os
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let outcome = match args.as_slice() {
        ["run", package, out, first, runs] => match (first.parse(), runs.parse()) {
            (Ok(first), Ok(runs)) => run(package, out, first, runs),
            _ => Err("the first run and the number of runs are whole numbers".into()),
        },
        ["summarise", dir, planned] => match planned.parse() {
            Ok(planned) => summarise_dir(dir, planned),
            Err(_) => Err("the number of planned runs is a whole number".into()),
        },
        _ => Err("usage: bl-002 <run PACKAGE OUT FIRST RUNS | summarise DIR PLANNED>".into()),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(statuses: &[(&str, &str)]) -> Value {
        let tests: Vec<Value> = statuses
            .iter()
            .map(|(title, status)| {
                json!({"title": title, "status": status, "duration": 12.4,
                       "failureMessages": if *status == "failed" { vec!["timed out"] } else { vec![] }})
            })
            .collect();
        json!({"testResults": [{"assertionResults": tests}]})
    }

    #[test]
    fn a_failure_and_a_missing_report_are_both_kept() {
        let runs = [
            (0, Some(report(&[("a", "passed"), ("b", "passed")]))),
            (1, Some(report(&[("a", "passed"), ("b", "failed")]))),
            (2, None),
        ];
        let s = summarise(4, &runs);
        assert_eq!((s.planned_runs, s.completed_runs), (4, 2));
        assert_eq!(s.incomplete_runs, [2]);
        assert_eq!(s.runs_with_a_failure, 1);
        assert_eq!(s.failures.len(), 1);
        assert_eq!((s.failures[0].run, s.failures[0].test.as_str()), (1, "b"));
        assert_eq!(s.timings["a"].passed, 2);
        assert_eq!(s.timings["b"].passed, 1);
    }

    #[test]
    fn two_failures_in_one_run_count_as_one_failing_run() {
        let s = summarise(1, &[(0, Some(report(&[("a", "failed"), ("b", "failed")])))]);
        assert_eq!((s.runs_with_a_failure, s.failures.len()), (1, 2));
    }

    #[test]
    fn wilson_interval_matches_known_values() {
        assert_eq!(wilson(0, 60), (0.0, 0.0602));
        assert_eq!(wilson(0, 0), (0.0, 1.0));
        let (low, high) = wilson(30, 60);
        assert!((low - 0.3774).abs() < 0.001 && (high - 0.6226).abs() < 0.001);
    }
}
