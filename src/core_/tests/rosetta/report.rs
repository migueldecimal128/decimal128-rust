// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Rosetta — the shared report and count check (RosettaHarnessAlignmentWorkOrder.md
// R-3, R-4).
//
// Each runner runs one test per source. Each prints, per file and (except
// native) once for the source:
//
//   ROSETTA <port> <runner> <source> <file> cases=<n> passed=<n> skipped=<n> failed=<n>
//   ROSETTA <port> <runner> <source> TOTAL cases=<n> passed=<n> skipped=<n> failed=<n>
//   ROSETTA-SKIP <port> <runner> <source> <count> <reason-tag>
//
// and checks each file against its expected.tsv row: cases and skipped must be
// exactly the expected values, and no case may fail. A file run without a row,
// or a row of this runner and source never run, is a mismatch too.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

use super::shared::{self, PORT};

pub(super) struct Report {
    runner: &'static str,
    source: &'static str,
    mismatches: Vec<String>,
    reported: BTreeSet<String>,
    skip_reasons: BTreeMap<String, u64>,
    cases: u64,
    passed: u64,
    skipped: u64,
    failed: u64,
    failures: Vec<String>,
}

/// Print one report line. With ROSETTA_REPORT_DIR set (CI), the line is
/// appended to <dir>/<port>-<runner>-<source>.txt instead of going to stdout:
/// opened, written whole and closed, so that tests in parallel never split a
/// line. The CI step prints the totals and problems from those files.
fn emit(runner: &str, source: &str, line: &str) {
    let line = format!("{line}\n");
    if let Some(dir) = std::env::var_os("ROSETTA_REPORT_DIR").filter(|d| !d.is_empty()) {
        let path = std::path::Path::new(&dir).join(format!("{PORT}-{runner}-{source}.txt"));
        let opened = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&path);
        if let Ok(mut f) = opened {
            if f.write_all(line.as_bytes()).is_ok() {
                return;
            }
        }
        eprintln!("rosetta: cannot append to {}", path.display());
    }
    print!("{line}");
}

fn counts(c: u64, p: u64, s: u64, f: u64) -> String {
    format!("cases={c} passed={p} skipped={s} failed={f}")
}

impl Report {
    pub(super) fn new(runner: &'static str, source: &'static str) -> Report {
        Report {
            runner,
            source,
            mismatches: shared::errors()
                .iter()
                .map(|e| format!("shared data: {e}"))
                .collect(),
            reported: BTreeSet::new(),
            skip_reasons: BTreeMap::new(),
            cases: 0,
            passed: 0,
            skipped: 0,
            failed: 0,
            failures: Vec::new(),
        }
    }

    /// Record and print one file's outcome, and check it against expected.tsv.
    pub(super) fn file(
        &mut self,
        file: &str,
        passed: u64,
        skipped: u64,
        failed: u64,
        reasons: &BTreeMap<String, u64>,
        failures: &[String],
    ) {
        let c = passed + skipped + failed;
        emit(
            self.runner,
            self.source,
            &format!(
                "ROSETTA {PORT} {} {} {file} {}",
                self.runner,
                self.source,
                counts(c, passed, skipped, failed)
            ),
        );
        self.cases += c;
        self.passed += passed;
        self.skipped += skipped;
        self.failed += failed;
        for (tag, n) in reasons {
            *self.skip_reasons.entry(tag.clone()).or_insert(0) += n;
        }
        self.failures.extend(
            failures
                .iter()
                .map(|f| format!("{} {file}: {f}", self.source)),
        );
        self.reported.insert(file.to_string());
        match shared::expected(self.runner, self.source, file) {
            None => self.mismatches.push(format!(
                "{file}: ran, but expected.tsv has no {PORT} {} {} row",
                self.runner, self.source
            )),
            Some(want) if want.cases != c || want.skipped != skipped => {
                self.mismatches.push(format!(
                    "{file}: cases={c} skipped={skipped}, expected cases={} skipped={}",
                    want.cases, want.skipped
                ))
            }
            Some(_) => {}
        }
    }

    /// Print the source total and its skip reasons; every expected row of this
    /// runner and source must have been reported.
    pub(super) fn finish(&mut self) {
        emit(
            self.runner,
            self.source,
            &format!(
                "ROSETTA {PORT} {} {} TOTAL {}",
                self.runner,
                self.source,
                counts(self.cases, self.passed, self.skipped, self.failed)
            ),
        );
        for (tag, n) in &self.skip_reasons {
            emit(
                self.runner,
                self.source,
                &format!(
                    "ROSETTA-SKIP {PORT} {} {} {n} {tag}",
                    self.runner, self.source
                ),
            );
        }
        let reported = self.reported.clone();
        self.check_rows(&reported);
    }

    /// Every expected.tsv row of this runner and source is in `files`, and each
    /// of `files` has a row.
    pub(super) fn check_rows(&mut self, files: &BTreeSet<String>) {
        for f in files {
            if shared::expected(self.runner, self.source, f).is_none() {
                self.mismatches.push(format!(
                    "{f}: selected, but expected.tsv has no {PORT} {} {} row",
                    self.runner, self.source
                ));
            }
        }
        let rows = shared::expected_files(self.runner, self.source);
        for f in &rows {
            if !files.contains(f) {
                self.mismatches.push(format!(
                    "expected.tsv row never run: {} {} {f}",
                    self.runner, self.source
                ));
            }
        }
        if rows.is_empty() {
            self.mismatches.push(format!(
                "expected.tsv has no {PORT} {} {} rows",
                self.runner, self.source
            ));
        }
    }

    /// The selection verdict: no file/row mismatches (no cases need have run).
    pub(super) fn assert_rows_match(&self) {
        for m in &self.mismatches {
            emit(
                self.runner,
                self.source,
                &format!(
                    "ROSETTA-MISMATCH {PORT} {} {} {m}",
                    self.runner, self.source
                ),
            );
        }
        assert!(
            self.mismatches.is_empty(),
            "{} {}: {} mismatch(es) against expected.tsv (see ROSETTA-MISMATCH)",
            self.runner,
            self.source,
            self.mismatches.len()
        );
    }

    /// The test-side verdict: cases ran, no failures, no count mismatches.
    pub(super) fn assert_clean(&self) {
        for m in &self.mismatches {
            emit(
                self.runner,
                self.source,
                &format!(
                    "ROSETTA-MISMATCH {PORT} {} {} {m}",
                    self.runner, self.source
                ),
            );
        }
        assert!(
            self.cases > 0,
            "{} {}: no Rosetta cases ran",
            self.runner,
            self.source
        );
        assert!(
            self.failed == 0,
            "{} {}: {} Rosetta cases failed (showing up to {}):\n{}",
            self.runner,
            self.source,
            self.failed,
            self.failures.len(),
            self.failures.join("\n----\n")
        );
        assert!(
            self.mismatches.is_empty(),
            "{} {}: {} mismatch(es) against expected.tsv (see ROSETTA-MISMATCH)",
            self.runner,
            self.source,
            self.mismatches.len()
        );
    }
}
