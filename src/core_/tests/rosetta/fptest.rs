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
use crate::core_::Round;

/// The fptest corpus files shipped under tests/resources/fptest.
pub(super) const CORPUS_FILES: &[&str] = &[
    "Decimal-Basic-Types-Inputs.fptest",
    "Decimal-Basic-Types-Intermediate.fptest",
    "Decimal-Clamping.fptest",
    "Decimal-Mul-Trailing-Zeros.fptest",
    "Decimal-Overflow-correctedByMTH.fptest",
    "Decimal-Rounding.fptest",
    "Decimal-Trailing-And-Leading-Zeros-Input.fptest",
    "Decimal-Trailing-And-Leading-Zeros-Result.fptest",
    "Decimal-Underflow.fptest",
];

/// Map an fptest operator symbol to the canonical op token. `None` for an
/// out-of-scope operator (none currently — fptest carries only `+ - * /`).
fn operation_for(symbol: &str) -> Option<&'static str> {
    return match symbol {
        "+" => Some("add"),
        "-" => Some("subtract"),
        "*" => Some("multiply"),
        "/" => Some("divide"),
        _ => None,
    };
}

fn rounding_for(round: &str) -> Round {
    return match round {
        "=0" => Round::TIES_TO_EVEN,
        "=^" => Round::TIES_TO_AWAY,
        ">" => Round::TOWARD_POSITIVE,
        "<" => Round::TOWARD_NEGATIVE,
        "0" => Round::TOWARD_ZERO,
        _ => panic!("unknown fptest rounding '{round}'"),
    };
}

/// A trap column is a non-empty run of exception letters (xuozi).
fn is_trapped_exception(s: &str) -> bool {
    return !s.is_empty() && s.chars().all(|c| "xuozi".contains(c));
}

/// Parse a whole fptest file's text into in-scope cases.
pub(super) fn parse(input: &str) -> Vec<Case> {
    let mut out: Vec<Case> = Vec::new();
    for line in input.lines() {
        if let Some(case) = parse_line(line) {
            out.push(case);
        }
    }
    return out;
}

fn parse_line(line: &str) -> Option<Case> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let head = tokens[0];
    let is_d128 = head.starts_with("d128");
    let is_d64 = head.starts_with("d64");
    if !is_d128 && !is_d64 {
        return None;
    }
    // Coarse width pre-filter: only decimal128 survives.
    if !is_d128 {
        return None;
    }
    let prefix_len = 4; // "d128"
    let symbol = &head[prefix_len..];
    let operation = operation_for(symbol)?;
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

    return Some(Case {
        source: Source::Fptest,
        text: line.to_string(),
        operation: operation.to_string(),
        operands,
        result,
        expected_flags: flag_letters_canonical(exceptions),
        rounding: rounding_for(round),
        traps: traps.to_string(),
    });
}
