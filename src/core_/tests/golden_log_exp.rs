// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Bit-for-bit regression against the Kotlin-legacy implementation. The golden
// file (resources/rosetta/golden/kotlin_logexp.txt) is in Intel readtest.in
// format, but RESULT and FLAGS are Kotlin's own output. Each case is run
// through the op with the line's rounding mode; value (bitwiseEQ) and flags
// must match exactly.
//
// Faithful-port oracle: where this port is more accurate than Kotlin, a
// last-digit divergence is reported here rather than hidden. Lines where the
// Kotlin result is known to be wrong are listed in KOTLIN_ERRORS with the
// correctly rounded result, which this port must give instead.

use std::path::PathBuf;

use crate::core_::tests::codec_hex::bid128ParseIntelHex;
use crate::core_::*;

/// Golden lines whose Kotlin result is wrong, with the correct BID result.
/// exp of a tiny positive x under round-toward-positive: e^x > 1, so the result
/// is the next decimal128 above 1 (1.000…001, coefficient 10^33 + 1), not 1.
/// Kotlin's 38-digit exp rounded 1 + x to exactly 1; Rust's multiple-precision
/// exp rounds it correctly.
const KOTLIN_ERRORS: [(&str, &str); 5] = [
    (
        "bid128_exp 2 [00000000000000000000000000000001] [2ffe314dc6448d9338c15b0a00000000] 20",
        "[2ffe314dc6448d9338c15b0a00000001]",
    ),
    (
        "bid128_exp 2 [00000000000000000000000000000003] [2ffe314dc6448d9338c15b0a00000000] 20",
        "[2ffe314dc6448d9338c15b0a00000001]",
    ),
    (
        "bid128_exp 2 [0000106f4216d9dbbd95c90355555555] [2ffe314dc6448d9338c15b0a00000000] 20",
        "[2ffe314dc6448d9338c15b0a00000001]",
    ),
    (
        "bid128_exp 2 [00420000000000000000000000000001] [2ffe314dc6448d9338c15b0a00000000] 20",
        "[2ffe314dc6448d9338c15b0a00000001]",
    ),
    (
        "bid128_exp 2 [00420000000000000000000000000003] [2ffe314dc6448d9338c15b0a00000000] 20",
        "[2ffe314dc6448d9338c15b0a00000001]",
    ),
];

// Intel rounding codes: 0 nearest-even, 1 down, 2 up, 3 toward zero, 4 nearest-away.
const ROUNDING_MAP: [Round; 5] = [
    Round::ROUND_TIES_TO_EVEN,
    Round::ROUND_TOWARD_NEGATIVE,
    Round::ROUND_TOWARD_POSITIVE,
    Round::ROUND_TOWARD_ZERO,
    Round::ROUND_TIES_TO_AWAY,
];

// Intel readtest flag bits -> exceptions.
const FLAG_BITS: [(i64, Exception754); 5] = [
    (0x01, Exception754::INVALID_OPERATION),
    (0x04, Exception754::DIVISION_BY_ZERO),
    (0x08, Exception754::OVERFLOW),
    (0x10, Exception754::UNDERFLOW),
    (0x20, Exception754::INEXACT),
];

struct GoldenCase {
    text: String,
    rounding: Round,
    op1: D128,
    expected: D128,
    flags: i64,
}

fn parse_bid(hex: &str) -> D128 {
    d128_from_bid128(bid128ParseIntelHex(hex).unwrap_or_else(|| panic!("bad golden hex {hex}")))
}

fn load_cases(op: &str) -> Vec<GoldenCase> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources/rosetta/golden/kotlin_logexp.txt");
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("golden resource missing: {e}"));
    let mut cases = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("--") {
            continue;
        }
        // <op> <rounding> [<op1>] [<res>] <flags>
        let t: Vec<&str> = line.split_whitespace().collect();
        if t.len() < 5 || t[0] != op {
            continue;
        }
        cases.push(GoldenCase {
            text: t.join(" "),
            rounding: ROUNDING_MAP[t[1].parse::<usize>().unwrap()],
            op1: parse_bid(t[2]),
            expected: parse_bid(t[3]),
            flags: i64::from_str_radix(t[4], 16).unwrap(),
        });
    }
    cases
}

fn run(op: &str, f: fn(D128, &Context) -> D128) {
    let cases = load_cases(op);
    assert!(!cases.is_empty(), "no golden cases for {op}");
    let mut fails = Vec::new();
    for c in &cases {
        let ctx = Context::with_rounding(c.rounding);
        let actual = f(c.op1, &ctx);
        let expected = KOTLIN_ERRORS
            .iter()
            .find(|(line, _)| *line == c.text)
            .map(|(_, fix)| parse_bid(fix))
            .unwrap_or(c.expected);
        let values_match = d128_bitwiseEQ(actual, expected);
        let flags_match = FLAG_BITS
            .iter()
            .all(|&(bit, e)| ctx.isSet(e) == ((c.flags & bit) != 0));
        if !values_match || !flags_match {
            fails.push(format!("Golden {op} mismatch: {}", c.text));
        }
    }
    println!("GOLDEN {op}: {}/{} mismatched", fails.len(), cases.len());
    assert!(fails.is_empty(), "{}", fails.join("\n"));
}

#[test]
fn test_ln() {
    run("bid128_log", d128_log_ctx);
}

#[test]
fn test_log10() {
    run("bid128_log10", d128_log10_ctx);
}

#[test]
fn test_exp() {
    run("bid128_exp", d128_exp_ctx);
}

#[test]
fn test_exp10() {
    run("bid128_exp10", d128_exp10_ctx);
}
