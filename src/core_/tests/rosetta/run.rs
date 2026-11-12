// One runner over the shared run set (RosettaHarnessAlignmentWorkOrder.md): the
// body of each per-source test, for the core runner (dispatch::run_case) and
// the wrapper runner (wrapper::evaluate). Rust's test harness has no
// parameterized tests, so native is one test per runner that runs every selected
// file, each checked against its own row, with no source total (R-4).

use std::collections::{BTreeSet, HashSet};

use super::case::Case;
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

fn run_file(
    runner: &'static str,
    source: &'static str,
    file: &str,
    excluded: &HashSet<String>,
    report: &mut Report,
) {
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

/// dectest, fptest or Intel: every file in files.index, then the source total.
pub(super) fn source(runner: &'static str, source: &'static str) {
    let excluded = shared::excluded_tokens(runner, source);
    let mut report = Report::new(runner, source);
    for file in shared::files(source) {
        run_file(runner, source, file, &excluded, &mut report);
    }
    report.finish();
    report.assert_clean();
}

/// Every native file this runner runs (native.index minus native.exclude),
/// each checked against its row; the selection must be exactly the native rows.
pub(super) fn native(runner: &'static str) {
    let excluded = shared::excluded_tokens(runner, "native");
    let mut report = Report::new(runner, "native");
    let mut selected = BTreeSet::new();
    for path in native_corpus::files(&shared::rosetta_root(), runner) {
        let name = native_corpus::file_name(&path);
        run_file(runner, "native", &name, &excluded, &mut report);
        selected.insert(name);
    }
    report.check_rows(&selected);
    report.assert_clean();
}
