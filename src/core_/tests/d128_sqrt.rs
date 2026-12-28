// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// d128_sqrt — IEEE 754-2019 §5.4.1 squareRoot.
//
// The value/flags coverage — exact perfect squares, the special non-finite /
// negative dispatch, and the correctly-rounded reference table — lives as
// native Rosetta cases (sqrt.txt). What remains here is structural, not an
// (op, operands, result) tuple: the directed-rounding bracket property over a
// large pseudo-random sweep. (root−1ulp)² rounded toward zero and (root+1ulp)²
// rounded toward +∞ must straddle the radicand. Directed rounding only widens
// the bracket, so a correctly-rounded root never false-fails; a root off by
// >1 ulp is still caught.

use crate::core_::*;

const BRACKET_CASES: [&str; 21] = [
    "1",
    "2",
    "3",
    "4",
    "5",
    "7",
    "11",
    "1.5",
    "0.5",
    "0.25",
    "1E-100",
    "1E+100",
    "1E-6000",
    "1E+6000",
    "7E-5000",
    "3E+5000",
    "1234567890123456789012345678901234",
    "9999999999999999999999999999999999",
    "1000000000000000000000000000000000",
    "9.999999999999999999999999999999999E+6144",
    "1E-6143",
];

#[test]
fn test_bracket_fixed() {
    for s in BRACKET_CASES {
        bracket(s);
    }
}

#[test]
fn test_bracket_pseudo_random() {
    // Deterministic LCG — reproducible, no clock/random dependency.
    let mut state: u64 = 0x2545F4914F6CDD1D;
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        state
    };
    for _ in 0..20000 {
        let digit_len = (next() % 34) as usize + 1;
        let mut sb = String::new();
        sb.push((b'1' + (next() % 9) as u8) as char); // 1-9
        for _ in 1..digit_len {
            sb.push((b'0' + (next() % 10) as u8) as char); // 0-9
        }
        let exp = (next() % (6111 + 6176)) as i64 - 6176;
        bracket(&format!("{sb}E{exp}"));
    }
}

/// A correctly-rounded sqrt s of r satisfies (s−1ulp)² ≤ r ≤ (s+1ulp)².
/// The squares are rounded *outward* (minus toward zero, plus toward +∞)
/// so the bracket only ever widens — no false failures, while a root off
/// by more than 1 ulp still escapes the bracket.
fn bracket(s: &str) {
    let radicand = d128_parse(s).unwrap();
    let root = d128_sqrt_tte(radicand);

    let minus = d128_nextDown_ctxnull(root, None);
    let minus_squared = d128_multiply_rnd(minus, minus, Round::ROUND_TOWARD_ZERO);
    let plus = d128_nextUp_ctxnull(root, None);
    let plus_squared = d128_multiply_rnd(plus, plus, Round::ROUND_TOWARD_POSITIVE);

    // "≤" is LT or EQ, i.e. compare code ≤ CMP754_EQ (excludes GT, UNORDERED).
    assert!(
        d128_cmp754Quiet(minus_squared, radicand) <= CMP754_EQ,
        "sqrt too high for {s}: root={}, (root−1ulp)²={}",
        d128_format(root, FORMAT_AUTO),
        d128_format(minus_squared, FORMAT_AUTO)
    );
    assert!(
        d128_cmp754Quiet(radicand, plus_squared) <= CMP754_EQ,
        "sqrt too low for {s}: root={}, (root+1ulp)²={}",
        d128_format(root, FORMAT_AUTO),
        d128_format(plus_squared, FORMAT_AUTO)
    );
}
