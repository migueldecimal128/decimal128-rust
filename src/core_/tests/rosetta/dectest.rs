// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Port of the Swift dectest parser (DectestEnv / DectestParser / DectestCase),
// reduced to the subset the Rust Rosetta gate consumes. Test-only code, so this
// is written in idiomatic Rust (snake_case, usize indices) rather than the
// constrained transliteration style of the shippable core.
//
// Directive lines (`key: value`) update a running environment. Test lines
// (containing `->`) are parsed against the current env. Only precision-34
// (decimal128) blocks under a supported rounding mode emit a `Case`; everything
// else is a parse-time vector filter, matching DectestRosetta.toRosettaCase.

use super::case::{Case, Source};
use super::shared;
use crate::core_::Round;

#[derive(Clone, Copy)]
struct Env {
    precision: i64,
    rounding: Option<Round>,
}

impl Env {
    fn new() -> Env {
        Env {
            precision: 34,
            rounding: Some(Round::ROUND_TIES_TO_EVEN),
        }
    }
}

/// Map a dectest rounding-mode name to a library `Round`. `None` marks the
/// mode this library does not implement (`half_down`); cases under such a
/// directive are dropped.
pub(super) fn rounding_from_name(name: &str) -> Option<Round> {
    match name {
        "half_even" => Some(Round::ROUND_TIES_TO_EVEN),
        "half_up" => Some(Round::ROUND_TIES_TO_AWAY),
        "ceiling" => Some(Round::ROUND_TOWARD_POSITIVE),
        "floor" => Some(Round::ROUND_TOWARD_NEGATIVE),
        "down" => Some(Round::ROUND_TOWARD_ZERO),
        "up" => Some(Round::ROUND_AWAY_FROM_ZERO),
        "05up" => Some(Round::ROUND_05_UP),
        _ => None, // half_down (and any unknown): skip
    }
}

/// dectest condition token -> the exception letter it contributes, or `None`
/// for the recognized-but-unmapped conditions (clamped, rounded, subnormal, …).
fn condition_letter(c: &str) -> Option<char> {
    match c {
        "invalid_operation"
        | "division_undefined"
        | "division_impossible"
        | "conversion_syntax" => Some('i'),
        "division_by_zero" => Some('z'),
        "overflow" => Some('o'),
        "underflow" => Some('u'),
        "inexact" => Some('x'),
        _ => None,
    }
}

/// Build the canonical `xuozi`-ordered expected-flag string from the RHS tokens.
fn expected_flags(rhs: &str) -> String {
    let (mut x, mut u, mut o, mut z, mut i) = (false, false, false, false, false);
    for tok in rhs.split_whitespace() {
        match condition_letter(&tok.to_lowercase()) {
            Some('x') => x = true,
            Some('u') => u = true,
            Some('o') => o = true,
            Some('z') => z = true,
            Some('i') => i = true,
            _ => {}
        }
    }
    let mut s = String::new();
    if x {
        s.push('x');
    }
    if u {
        s.push('u');
    }
    if o {
        s.push('o');
    }
    if z {
        s.push('z');
    }
    if i {
        s.push('i');
    }
    s
}

/// Parse a whole dectest file's contents into in-scope cases.
pub(super) fn parse(input: &str) -> Vec<Case> {
    let mut env = Env::new();
    let mut out: Vec<Case> = Vec::new();

    for line in input.lines() {
        let raw = strip_comment(line).trim().to_string();
        if raw.is_empty() {
            continue;
        }

        // Directive? ("key: value", and not a test case)
        if raw.contains(':') && !raw.contains("->") {
            apply_directive(&mut env, &raw);
            continue;
        }

        // Test case?
        let Some(rounding) = env.rounding else {
            continue;
        };
        // dectest.map's `precision` scope rule: other precisions (the
        // multi-precision ln/exp/log10 blocks) are vector-filtered.
        if Some(env.precision)
            != shared::scope("dectest", "precision").and_then(|p| p.parse::<i64>().ok())
        {
            continue;
        }
        if !raw.contains("->") {
            continue;
        }

        if let Some(case) = parse_case(&raw, rounding) {
            // Drop encoding-placeholder cases (bare `#` operand).
            if case.operands.iter().any(|o| o == "#") {
                continue;
            }
            out.push(case);
        }
    }
    out
}

fn apply_directive(env: &mut Env, line: &str) {
    let Some(colon) = line.find(':') else { return };
    let key = line[..colon].trim().to_lowercase();
    let value = line[colon + 1..].trim().to_lowercase();
    match key.as_str() {
        "precision" => {
            if let Ok(n) = value.parse::<i64>() {
                env.precision = n;
            }
        }
        "rounding" => env.rounding = rounding_from_name(&value),
        // extended / clamp / maxexponent / minexponent: not needed by the gate.
        _ => {}
    }
}

fn parse_case(line: &str, rounding: Round) -> Option<Case> {
    let arrow = line.find("->")?;
    let lhs = &line[..arrow];
    let rhs = &line[arrow + 2..];

    // LHS: "<id> <op> <operandText...>"
    let lhs_tokens = split_whitespace_limit(lhs, 3);
    if lhs_tokens.len() < 3 {
        return None;
    }
    let token = lhs_tokens[1].to_lowercase();
    let operation = shared::op_for("dectest", &token)?.to_string();
    let operands = extract_operands(&lhs_tokens[2], 3);
    if operands.is_empty() {
        return None;
    }

    let rhs_trim = rhs.trim();
    let result = extract_operands(rhs_trim, 1).into_iter().next()?;

    Some(Case {
        source: Source::Dectest,
        text: line.to_string(),
        token,
        operation,
        operands,
        result,
        expected_flags: expected_flags(rhs_trim),
        rounding,
        traps: String::new(),
    })
}

// MARK: - Text helpers (port of the relevant DectestCase tokenizers)

/// Strip a trailing `--` comment: the leftmost `--` outside a single- or
/// double-quoted operand (dqbas504 toSci '--1', dqbas555 toSci '1E--1';
/// RosettaHarnessAlignmentWorkOrder.md Phase 4). A doubled quote toggles twice.
fn strip_comment(line: &str) -> &str {
    let b = line.as_bytes();
    let mut quote: Option<u8> = None;
    for i in 0..b.len() {
        match quote {
            None if b[i] == b'\'' || b[i] == b'"' => quote = Some(b[i]),
            None if b[i] == b'-' && i + 1 < b.len() && b[i + 1] == b'-' => return &line[..i],
            Some(q) if b[i] == q => quote = None,
            _ => {}
        }
    }
    line
}

/// Split `s` on whitespace into at most `limit` tokens; the final token retains
/// any trailing text (including embedded whitespace) verbatim.
fn split_whitespace_limit(s: &str, limit: usize) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut result: Vec<String> = Vec::with_capacity(limit);
    let n = chars.len();
    let mut i = 0;

    while i < n && result.len() < limit - 1 {
        while i < n && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= n {
            break;
        }
        let start = i;
        while i < n && !chars[i].is_whitespace() {
            i += 1;
        }
        result.push(chars[start..i].iter().collect());
    }

    while i < n && chars[i].is_whitespace() {
        i += 1;
    }
    if i < n {
        let tail: String = chars[i..n].iter().collect();
        result.push(tail.trim().to_string());
    }
    result
}

/// Extract up to `max` operands from a whitespace-separated string. Tokens may
/// be single-quoted, double-quoted, or bare; a doubled quote inside a quoted
/// token is a literal quote.
fn extract_operands(text: &str, max: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut result: Vec<String> = Vec::with_capacity(max);
    let mut i = 0;

    while i < n && result.len() < max {
        while i < n && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= n {
            break;
        }
        let (token, next) = parse_quoted_token(&chars, i);
        result.push(token);
        i = next;
    }
    result
}

fn parse_quoted_token(chars: &[char], start: usize) -> (String, usize) {
    let n = chars.len();
    let first = chars[start];

    if first != '\'' && first != '"' {
        let mut i = start;
        while i < n && !chars[i].is_whitespace() {
            i += 1;
        }
        return (chars[start..i].iter().collect(), i);
    }

    let quote = first;
    let mut sb = String::new();
    let mut i = start + 1;
    while i < n {
        let c = chars[i];
        if c == quote {
            if i + 1 < n && chars[i + 1] == quote {
                sb.push(quote);
                i += 2;
                continue;
            }
            return (sb, i + 1);
        }
        sb.push(c);
        i += 1;
    }
    panic!(
        "unterminated quoted token: {}",
        chars[start..n].iter().collect::<String>()
    );
}
