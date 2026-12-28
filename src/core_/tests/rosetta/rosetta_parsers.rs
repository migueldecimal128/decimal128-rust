// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Rosetta — parser smoke tests: each source parses its real corpus into
// canonical cases, every included operator is actually reached, every produced
// op is an included one (no stray keys), and operands/result survive.

use std::collections::BTreeSet;

use super::case::{Case, Source};
use super::{dectest, fptest, intel, shared};

fn load(source: &str, file: &str) -> String {
    let path = shared::rosetta_root().join(source).join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

fn parse_all(source: &str, parse: fn(&str) -> Vec<Case>) -> Vec<Case> {
    shared::files(source)
        .iter()
        .flat_map(|f| parse(&load(source, f)))
        .collect()
}

/// Shared assertions for a source's emitted cases against its include map.
fn check(cases: &[Case], source_name: &str, source: Source) {
    assert!(!cases.is_empty(), "{source_name} produced no Rosetta cases");
    // Every case is tagged with the right source and carries real content.
    for c in cases {
        assert!(c.source == source, "wrong source: {}", c.text);
        assert!(!c.operands.is_empty(), "empty operands: {}", c.text);
        assert!(!c.result.is_empty(), "empty result: {}", c.text);
    }
    // No stray ops: every produced op is an included one. And every included
    // operator is actually reached by the corpus.
    let produced: BTreeSet<&str> = cases.iter().map(|c| c.operation.as_str()).collect();
    let include = &shared::map(source_name).expect("source map").include;
    let expected: BTreeSet<&str> = include
        .values()
        .filter_map(|v| shared::token_for_canonical(v))
        .collect();
    let stray: Vec<&&str> = produced.difference(&expected).collect();
    assert!(stray.is_empty(), "op(s) not in include map: {stray:?}");
    let unreached: Vec<&&str> = expected.difference(&produced).collect();
    assert!(
        unreached.is_empty(),
        "included operator(s) produced no cases: {unreached:?}"
    );
}

#[test]
fn fptest_parser_emits_canonical_cases() {
    check(
        &parse_all("fptest", fptest::parse),
        "fptest",
        Source::Fptest,
    );
}

#[test]
fn intel_parser_emits_canonical_cases() {
    check(
        &intel::parse(&load("intel", "readtest.in")),
        "intel",
        Source::Intel,
    );
}

#[test]
fn dectest_parser_emits_canonical_cases() {
    check(
        &parse_all("dectest", dectest::parse),
        "dectest",
        Source::Dectest,
    );
}
