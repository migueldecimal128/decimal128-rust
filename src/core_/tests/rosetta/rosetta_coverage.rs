// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Rosetta — what this port checks about the shared run set
// (RosettaHarnessAlignmentWorkOrder.md R-2).
//
// The partition itself (every corpus token in exactly one of include / exclude,
// no stale keys, every skip matching a case, file lists matching the corpus
// directories) is checked once, in resources/rosetta/check_rosetta.py, run by
// the resources CI. This port checks the part only it can:
//
//   - the shared data loads, every include value has a CANONICAL entry, and
//     every dispatch token CANONICAL names has an arm (an arity), standing in
//     for Swift's compiler check, since Rust dispatches on strings;
//   - the scope rules this port's dectest parser applies itself agree with the
//     data.

use super::{dectest, dispatch, shared};

#[test]
fn shared_data_loads() {
    let errors = shared::errors();
    assert!(
        errors.is_empty(),
        "shared Rosetta data:\n  {}",
        errors.join("\n  ")
    );
    for src in shared::MAPPED_SOURCES {
        assert!(
            !shared::files(src).is_empty(),
            "files.index lists no {src} files"
        );
        assert!(
            shared::map(src).is_some_and(|m| !m.include.is_empty()),
            "{src}.map includes nothing"
        );
    }
    // Every token an include value maps to has a dispatch arm with an arity, so
    // an included operator can't reach the runner unrunnable (Swift's compiler
    // checks this through CanonicalOp's exhaustive switch).
    let missing: Vec<&str> = shared::included_tokens()
        .into_iter()
        .filter(|t| dispatch::arity(t).is_none())
        .collect();
    assert!(
        missing.is_empty(),
        "include target(s) with no arity: {}",
        missing.join(", ")
    );
    assert!(!shared::included_tokens().is_empty(), "no include targets");
}

/// The dectest parser applies dectest.map's `rounding` and `null-operand` scope
/// rules itself; they must be exactly the data's. (`precision` it reads from
/// the data, as does the fptest parser its `format`.)
#[test]
fn dectest_scope_matches_parser() {
    let gdas = [
        "ceiling",
        "down",
        "floor",
        "half_down",
        "half_even",
        "half_up",
        "up",
        "05up",
    ];
    let parser_runs: std::collections::BTreeSet<&str> = gdas
        .iter()
        .copied()
        .filter(|m| dectest::rounding_from_name(m).is_some())
        .collect();
    let listed: std::collections::BTreeSet<&str> = shared::scope("dectest", "rounding")
        .unwrap_or("")
        .split(',')
        .collect();
    assert_eq!(parser_runs, listed, "dectest.map rounding vs the parser's");

    assert_eq!(
        shared::scope("dectest", "null-operand"),
        Some("#"),
        "dectest.map null-operand is not '#'"
    );
    assert!(
        dectest::parse("rounding: half_even\nt1 add # 1 -> NaN\n").is_empty(),
        "the parser no longer drops a bare '#' operand"
    );
    assert_eq!(
        shared::scope("dectest", "precision"),
        Some("34"),
        "dectest.map precision is not 34"
    );
}
