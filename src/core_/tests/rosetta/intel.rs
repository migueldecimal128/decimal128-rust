// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Intel `readtest.in` (bid128) parser. Transliterated from the Swift IntelCase /
// IntelParser + RosettaIntelMaps + RosettaIntelSkips. Line shape:
//
//     <func> <rnd-int> <op1> [<op2>] [<op3>] <result> <flags-hex> [tail-attrs]
//
// A coarse `bid128_` width pre-filter drops bid32/bid64/binary-interchange ops;
// the include map then partitions the surviving bid128_ universe. Operands and
// results are `[hex]` BID encodings (or `[hi,lo]`), or plain decimal strings
// (scalbn's shift count). The flag column is an Intel hex bit-field; the trailing
// attributes (ulp=, str_prefix=|…|) are ignored — the flag register is located as
// the rightmost bare 1–2 hex-digit token, so the tail needs no parsing.

use super::case::{Case, Source};
use super::shared;
use crate::core_::Round;

/// Intel rounding integer → library Round. 0 nearest-even, 1 toward-negative,
/// 2 toward-positive, 3 toward-zero, 4 nearest-away.
fn rounding_for(code: i64) -> Round {
    match code {
        0 => Round::ROUND_TIES_TO_EVEN,
        1 => Round::ROUND_TOWARD_NEGATIVE,
        2 => Round::ROUND_TOWARD_POSITIVE,
        3 => Round::ROUND_TOWARD_ZERO,
        4 => Round::ROUND_TIES_TO_AWAY,
        _ => panic!("bad Intel rounding code {code}"),
    }
}

/// Intel hex flag register → canonical xuozi string. 0x01 invalid, 0x04
/// divByZero, 0x08 overflow, 0x10 underflow, 0x20 inexact (0x02 unnormal: no
/// mapping, ignored).
fn flag_letters(reg: i64) -> String {
    let mut s = String::new();
    if reg & 0x20 != 0 {
        s.push('x');
    }
    if reg & 0x10 != 0 {
        s.push('u');
    }
    if reg & 0x08 != 0 {
        s.push('o');
    }
    if reg & 0x04 != 0 {
        s.push('z');
    }
    if reg & 0x01 != 0 {
        s.push('i');
    }
    s
}

/// A bare flag-register token: 1–2 hex digits, optionally `0x`-prefixed.
fn is_flag_register(tok: &str) -> bool {
    let t = tok
        .strip_prefix("0x")
        .or_else(|| tok.strip_prefix("0X"))
        .unwrap_or(tok);
    (1..=2).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Parse a whole readtest.in into in-scope cases.
pub(super) fn parse(input: &str) -> Vec<Case> {
    let mut out: Vec<Case> = Vec::new();
    for line in input.lines() {
        if let Some(case) = parse_line(line) {
            out.push(case);
        }
    }
    out
}

fn parse_line(line: &str) -> Option<Case> {
    // Strip a trailing `--` comment.
    let body = match line.find("--") {
        Some(i) => &line[..i],
        None => line,
    };
    let tokens: Vec<&str> = body.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let operation = shared::op_for("intel", tokens[0])?;

    // Locate the flag register: the rightmost bare 1–2 hex-digit token. Anything
    // after it is the ignored tail (ulp=, str_prefix=, …).
    let flag_idx = (0..tokens.len())
        .rev()
        .find(|&i| is_flag_register(tokens[i]))?;
    if flag_idx < 4 {
        return None; // need at least func rnd op1 result flags
    }

    let rounding = rounding_for(tokens[1].parse::<i64>().ok()?);
    let flag_reg = i64::from_str_radix(
        tokens[flag_idx]
            .strip_prefix("0x")
            .or_else(|| tokens[flag_idx].strip_prefix("0X"))
            .unwrap_or(tokens[flag_idx]),
        16,
    )
    .ok()?;
    let result = tokens[flag_idx - 1].to_string();
    let operands: Vec<String> = tokens[2..flag_idx - 1]
        .iter()
        .map(|s| s.to_string())
        .collect();

    Some(Case {
        source: Source::Intel,
        text: line.trim().to_string(),
        token: tokens[0].to_string(),
        operation: operation.to_string(),
        operands,
        result,
        expected_flags: flag_letters(flag_reg),
        rounding,
        traps: String::new(),
    })
}
