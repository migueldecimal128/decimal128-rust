// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// One runner over the shared run set (RosettaHarnessAlignmentWorkOrder.md): the
// body of each per-source test, for the core runner (dispatch::run_case) and
// the wrapper runner (wrapper::evaluate). Rust's test harness has no
// parameterized tests, so native is one test per runner that runs every selected
// file, each checked against its own row, with no source total (R-4).

use std::collections::{BTreeSet, HashSet};

use super::case::{Case, Source};
use super::report::Report;
use super::{dectest, dispatch, fptest, intel, native, native_corpus, shared, wrapper};

pub(super) const CORE: &str = "core";
pub(super) const WRAPPER: &str = "wrapper";

/// The cases one runner runs from one corpus file, minus its runner.exclude
/// tokens.
fn cases(source: &str, file: &str, excluded: &HashSet<String>) -> Vec<Case> {
    let path = shared::rosetta_root().join(source).join(file);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read corpus file {}: {e}", path.display()));
    let all = match source {
        "dectest" => dectest::parse(&text),
        "fptest" => fptest::parse(&text),
        "intel" => intel::parse(&text),
        "native" => native::parse(&text, file),
        other => panic!("unknown Rosetta source '{other}'"),
    };
    all.into_iter()
        .filter(|c| !excluded.contains(&c.token))
        .collect()
}

/// Cairo lines are parsed and run in batches of this many, so a large file (the
/// biggest has 402,130 cases) never sits in memory as cases whole.
const CAIRO_BATCH: usize = 8192;

/// One cairo file, parsed and run a batch at a time; its counts are the file's.
fn run_cairo_file(
    runner: &'static str,
    file: &str,
    excluded: &HashSet<String>,
    report: &mut Report,
) {
    let path = shared::rosetta_root().join("cairo").join(file);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read corpus file {}: {e}", path.display()));
    let lines: Vec<&str> = text.lines().collect();
    let mut core_out = dispatch::Outcome::default();
    let mut wrapper_out = wrapper::Outcome::default();
    for chunk in lines.chunks(CAIRO_BATCH) {
        let cases: Vec<Case> = fptest::parse_lines(chunk.iter().copied(), Source::Cairo)
            .into_iter()
            .filter(|c| !excluded.contains(&c.token))
            .collect();
        for case in &cases {
            if runner == CORE {
                dispatch::run_case(case, &mut core_out);
            } else {
                wrapper::evaluate(case, &mut wrapper_out);
            }
        }
    }
    if runner == CORE {
        report.file(
            file,
            core_out.passed,
            core_out.skipped,
            core_out.failed,
            &core_out.skip_reasons,
            &core_out.failures,
        );
    } else {
        report.file(
            file,
            wrapper_out.passed,
            wrapper_out.skipped,
            wrapper_out.failed,
            &wrapper_out.skip_reasons,
            &wrapper_out.failures,
        );
    }
}

fn run_file(
    runner: &'static str,
    source: &'static str,
    file: &str,
    excluded: &HashSet<String>,
    report: &mut Report,
) {
    if source == "cairo" {
        run_cairo_file(runner, file, excluded, report);
        return;
    }
    let cases = cases(source, file, excluded);
    if runner == CORE {
        let mut out = dispatch::Outcome::default();
        for case in &cases {
            dispatch::run_case(case, &mut out);
        }
        report.file(
            file,
            out.passed,
            out.skipped,
            out.failed,
            &out.skip_reasons,
            &out.failures,
        );
    } else {
        let mut out = wrapper::Outcome::default();
        for case in &cases {
            wrapper::evaluate(case, &mut out);
        }
        report.file(
            file,
            out.passed,
            out.skipped,
            out.failed,
            &out.skip_reasons,
            &out.failures,
        );
    }
}

/// dectest, fptest, Intel or cairo: every file in files.index, then the source total.
pub(super) fn source(runner: &'static str, source: &'static str) {
    let excluded = shared::excluded_tokens(runner, source);
    let mut report = Report::new(runner, source);
    for file in shared::files(source) {
        run_file(runner, source, file, &excluded, &mut report);
    }
    report.finish();
    report.assert_clean();
}

fn native_files(runner: &'static str) -> Vec<String> {
    native_corpus::files(&shared::rosetta_root(), runner)
        .iter()
        .map(|p| native_corpus::file_name(p))
        .collect()
}

/// The native files this runner runs (native.index minus native.exclude) are
/// exactly expected.tsv's native rows.
pub(super) fn native_selection(runner: &'static str) {
    let mut report = Report::new(runner, "native");
    let selected: BTreeSet<String> = native_files(runner).into_iter().collect();
    report.check_rows(&selected);
    report.assert_rows_match();
}

/// Every native file this runner runs, each checked against its own row.
pub(super) fn native(runner: &'static str) {
    let excluded = shared::excluded_tokens(runner, "native");
    let mut report = Report::new(runner, "native");
    for name in native_files(runner) {
        run_file(runner, "native", &name, &excluded, &mut report);
    }
    report.assert_clean();
}

/// Native lines given inline, through the core dispatch: every line must pass.
pub(super) fn native_lines(lines: &[&str]) {
    let mut out = dispatch::Outcome::default();
    for case in native::parse(&lines.join("\n"), "inline") {
        dispatch::run_case(&case, &mut out);
    }
    assert!(
        out.failed == 0,
        "native lines failed:\n{}",
        out.failures.join("\n")
    );
    assert_eq!(
        out.passed as usize,
        lines.len(),
        "every inline line runs and passes"
    );
}
