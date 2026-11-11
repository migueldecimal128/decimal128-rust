// Rosetta operator-coverage meta-tests (Rosetta.md §9). For each corpus source,
// every distinct operator token the corpus contains must be in exactly one of
// that source's INCLUDE / EXCLUDE tables:
//
//   - in NEITHER -> "undecided operator(s)" (corpus drift, e.g. a refreshed
//                   readtest.in adds a new bid128_ op)
//   - in BOTH    -> "contradictory decision"
//   - a table key the corpus no longer contains -> "stale", prune it
//
// INCLUDE = what runs; EXCLUDE = what doesn't, with a reason. Mirrors the Swift
// TestRosettaCoverage. `native` is exempt: its tokens are canonical names, and
// an unknown one already fails.

use std::collections::BTreeSet;
use std::path::PathBuf;

use super::{dectest, dispatch, fptest, intel};

fn rosetta_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/rosetta")
}

fn read(path: PathBuf) -> String {
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read corpus file {}: {e}", path.display()))
}

/// The partition check. Returns one message per violation (empty = pass).
fn partition_errors(
    source: &str,
    corpus: &BTreeSet<String>,
    include: &[(&str, &str)],
    exclude: &[(&str, &str)],
) -> Vec<String> {
    let inc: BTreeSet<&str> = include.iter().map(|(k, _)| *k).collect();
    let exc: BTreeSet<&str> = exclude.iter().map(|(k, _)| *k).collect();
    let mut errors = Vec::new();

    if corpus.is_empty() {
        errors.push(format!(
            "{source}: no operators found in the corpus — path or parser broken?"
        ));
    }
    let both: Vec<&str> = inc.intersection(&exc).copied().collect();
    if !both.is_empty() {
        errors.push(format!(
            "{source}: contradictory decision for: {}",
            both.join(", ")
        ));
    }
    let undecided: Vec<&str> = corpus
        .iter()
        .map(|s| s.as_str())
        .filter(|t| !inc.contains(t) && !exc.contains(t))
        .collect();
    if !undecided.is_empty() {
        errors.push(format!(
            "{source}: undecided operator(s) — add to INCLUDE or EXCLUDE:\n  {}",
            undecided.join("\n  ")
        ));
    }
    let stale: Vec<&str> = inc
        .union(&exc)
        .copied()
        .filter(|k| !corpus.contains(*k))
        .collect();
    if !stale.is_empty() {
        errors.push(format!(
            "{source}: table key(s) not in the corpus — prune from INCLUDE/EXCLUDE:\n  {}",
            stale.join("\n  ")
        ));
    }
    let no_reason: Vec<&str> = exclude
        .iter()
        .filter(|(_, why)| why.trim().is_empty())
        .map(|(k, _)| *k)
        .collect();
    if !no_reason.is_empty() {
        errors.push(format!(
            "{source}: exclusion(s) with no reason: {}",
            no_reason.join(", ")
        ));
    }
    errors
}

#[test]
fn intel_operator_coverage() {
    let text = read(rosetta_root().join("intel").join(intel::CORPUS_FILE));
    let corpus = intel::corpus_tokens(&text);
    let errors = partition_errors("intel", &corpus, intel::INCLUDE, intel::EXCLUDE);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn dectest_operator_coverage() {
    let mut corpus = BTreeSet::new();
    for file in dispatch::CORPUS_FILES {
        corpus.extend(dectest::corpus_tokens(&read(
            rosetta_root().join("dectest").join(file),
        )));
    }
    let errors = partition_errors("dectest", &corpus, dectest::INCLUDE, dectest::EXCLUDE);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn fptest_operator_coverage() {
    let mut corpus = BTreeSet::new();
    for file in fptest::CORPUS_FILES {
        corpus.extend(fptest::corpus_tokens(&read(
            rosetta_root().join("fptest").join(file),
        )));
    }
    let errors = partition_errors("fptest", &corpus, fptest::INCLUDE, fptest::EXCLUDE);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

/// Every token an INCLUDE table maps to has a dispatch arm with an arity, so an
/// included operator can't reach the runner unrunnable.
#[test]
fn include_targets_have_arity() {
    let mut missing = Vec::new();
    for (src, table) in [
        ("intel", intel::INCLUDE),
        ("dectest", dectest::INCLUDE),
        ("fptest", fptest::INCLUDE),
    ] {
        for (k, v) in table {
            if dispatch::arity(v).is_none() {
                missing.push(format!("{src}: {k} -> {v}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "include target(s) with no arity:\n  {}",
        missing.join("\n  ")
    );
}
