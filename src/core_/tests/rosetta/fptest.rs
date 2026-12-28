// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// fptest (IBM FPgen) parser. Transliterated from the Swift FptestParser +
// RosettaFptestMaps. Line shape:
//
//     <format><op> <round> [<traps>] <op1> [<op2>] -> <result> [<exceptions>]
//
// A coarse width pre-filter keeps only `d128` lines (d64/d32 are the wrong
// width). The operator half carries only the four basic arithmetic ops, all in
// scope. The optional trap column (xuozi letters between rounding and operands)
// is carried for the runner's trap-unwrap step; the exceptions column renders to
// the canonical flag string.

use super::case::{Case, Source, flag_letters_canonical};
use super::shared;
use crate::core_::Round;

fn rounding_for(round: &str, source: Source) -> Round {
    match round {
        // Cairo spells ties-to-away `h>`; fptest has no such token.
        "h>" if source == Source::Cairo => Round::ROUND_TIES_TO_AWAY,
        "=0" => Round::ROUND_TIES_TO_EVEN,
        "=^" => Round::ROUND_TIES_TO_AWAY,
        ">" => Round::ROUND_TOWARD_POSITIVE,
        "<" => Round::ROUND_TOWARD_NEGATIVE,
        "0" => Round::ROUND_TOWARD_ZERO,
        _ => panic!("unknown fptest rounding '{round}'"),
    }
}

/// A trap column is a non-empty run of exception letters (xuozi).
fn is_trapped_exception(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| "xuozi".contains(c))
}

/// Parse a whole fptest file's text into in-scope cases.
pub(super) fn parse(input: &str) -> Vec<Case> {
    parse_lines(input.lines(), Source::Fptest)
}

/// The in-scope cases of `lines` for `source` (fptest or cairo: the two share
/// this line syntax; the source picks the map and the rounding-token dialect).
pub(super) fn parse_lines<'a>(lines: impl Iterator<Item = &'a str>, source: Source) -> Vec<Case> {
    let mut out: Vec<Case> = Vec::new();
    for line in lines {
        if let Some(case) = parse_line(line, source) {
            out.push(case);
        }
    }
    out
}

fn parse_line(line: &str, source: Source) -> Option<Case> {
    let map = if source == Source::Cairo {
        "cairo"
    } else {
        "fptest"
    };
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    // Coarse width pre-filter: only lines of fptest.map's `format` (d128).
    let symbol = tokens[0].strip_prefix(shared::scope(map, "format")?)?;
    let operation = shared::op_for(map, symbol)?;
    let round = tokens[1];

    let mut i = 2;
    let traps = if is_trapped_exception(tokens[2]) {
        let t = tokens[2];
        i += 1;
        t
    } else {
        ""
    };

    let mut operands: Vec<String> = Vec::new();
    while tokens[i] != "->" {
        operands.push(tokens[i].to_string());
        i += 1;
    }
    i += 1;
    let result = tokens[i].to_string();
    i += 1;

    let exceptions = if i < tokens.len() { tokens[i] } else { "" };

    Some(Case {
        source,
        text: line.to_string(),
        token: symbol.to_string(),
        operation: operation.to_string(),
        operands,
        result,
        expected_flags: flag_letters_canonical(exceptions),
        rounding: rounding_for(round, source),
        traps: traps.to_string(),
    })
}
