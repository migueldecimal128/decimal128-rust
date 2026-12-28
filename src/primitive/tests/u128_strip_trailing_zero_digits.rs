// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use crate::primitive::*;
use crate::test_support::*;

struct TC {
    name: &'static str,
    c: String, // U128 input as a decimal string
    max_to_strip: i64,
    expected_stripped: String,
    expected_strip_count: i64,
}

fn tc(
    name: &'static str,
    c: String,
    max_to_strip: i64,
    expected_stripped: String,
    expected_strip_count: i64,
) -> TC {
    TC {
        name,
        c,
        max_to_strip,
        expected_stripped,
        expected_strip_count,
    }
}

fn zeros(n: usize) -> String {
    "0".repeat(n)
}

fn tcs() -> Vec<TC> {
    vec![
        // Move a case to the top to debug it easily.

        // --- no trailing zeros: nothing to strip ------------------------------
        tc("one_noZeros", "1".into(), 10, "1".into(), 0),
        tc("odd_noZeros", "12345".into(), 10, "12345".into(), 0),
        // --- maxToStrip = 0 short-circuit -------------------------------------
        tc(
            "budgetZero_evenWithZeros",
            "1000".into(),
            0,
            "1000".into(),
            0,
        ),
        // --- single-digit strips (< chunk boundary) ---------------------------
        tc("strip1", "10".into(), 5, "1".into(), 1),
        tc("strip3", "123000".into(), 5, "123".into(), 3),
        // --- budget limits the strip count below available --------------------
        tc(
            "budgetCapsBelowAvailable",
            "1000000".into(),
            2,
            "10000".into(),
            2,
        ),
        // --- exactly chunk-sized strip (14 digits) ----------------------------
        tc(
            "strip14_exact",
            format!("1{}", zeros(14)),
            14,
            "1".into(),
            14,
        ),
        // --- more than one chunk: loops twice ---------------------------------
        tc(
            "strip28_twoFullChunks",
            format!("7{}", zeros(28)),
            30,
            "7".into(),
            28,
        ),
        // --- rem != 0 path: chunk=14 tried but residue forces tail call -------
        // Trailing zeros = 5, but stripped128's low 64 bits have many factors of 2,
        // so ntzBits >= 14. divRemPow10(14) gives rem != 0 (residue has nonzero digits
        // above the 5 trailing zeros). u64StripTrailingZeroDigits must finish the job.
        tc(
            "remNonzero_tailStrips5",
            format!("12345{}", zeros(5)),
            20,
            "12345".into(),
            5,
        ),
        // --- budget exhausted exactly inside a chunk --------------------------
        tc(
            "budgetExactlyInsideChunk",
            format!("1{}", zeros(20)),
            7,
            format!("1{}", zeros(13)),
            7,
        ),
        // --- U128-sized values (> u64::MAX) -----------------------------------
        // 10^20 = 100_000_000_000_000_000_000, well above u64::MAX (~1.8e19).
        tc(
            "above_u64_strip20",
            format!("1{}", zeros(20)),
            25,
            "1".into(),
            20,
        ),
        // 10^38, near the top of U128 range.
        tc(
            "near_u128_max_strip38",
            format!("1{}", zeros(38)),
            38,
            "1".into(),
            38,
        ),
        // U128 value with leading nonzero digits and many trailing zeros.
        tc(
            "above_u64_mixed",
            format!("987654321{}", zeros(25)),
            30,
            "987654321".into(),
            25,
        ),
    ]
}

#[test]
fn test_case() {
    for tc in tcs() {
        let c = u128_from_decimal(&tc.c);
        let expected_stripped = u128_from_decimal(&tc.expected_stripped);
        let ss = strip_s128sc_128(c.dw0(), c.dw1(), tc.max_to_strip);
        let stripped = fromLoHi_128_64x64(ss.strippedDw0, ss.strippedDw1);
        assert!(
            stripped == expected_stripped,
            "stripped mismatch: {}, got {}",
            tc.name,
            stripped.0
        );
        assert_eq!(
            ss.stripCount, tc.expected_strip_count,
            "stripCount mismatch: {}",
            tc.name
        );
    }
}

/// Reference strip: trailing zeros removed up to the cap.
fn check(c: &BI, max_to_strip: i64) {
    let ten1 = BI::from(10);
    let mut v = c.clone();
    let mut count = 0;
    while count < max_to_strip && !is_zero(&v) && is_zero(&(&v % &ten1)) {
        v /= &ten1;
        count += 1;
    }
    let l = limbs_of(c, 2);
    let r = strip_s128sc_128(l[0], l[1], max_to_strip);
    assert_eq!(
        big128(r.strippedDw0, r.strippedDw1),
        v,
        "stripped {c} max={max_to_strip}"
    );
    assert_eq!(r.stripCount, count, "count {c} max={max_to_strip}");
}

#[test]
fn strip_across_digits_and_caps() {
    let leaders: [u64; 5] = [1, 7, 123, 99_999, 1_000_000_007];
    let zeros = [0, 1, 2, 5, 13, 20, 30, 36];
    let caps = [0, 1, 3, 8, 13, 20, 40];
    let mod128 = BI::from(1) << 128;
    for d in leaders {
        for k in zeros {
            let c = BI::from(d) * ten(k);
            if is_zero(&c) || c >= mod128 {
                continue; // nonzero, fits 128 bits
            }
            for cap in caps {
                check(&c, cap);
            }
        }
    }
}

#[test]
fn strip_max_magnitude_no_trailing_zero() {
    // 2^128 - 1 ends in ...455 (no trailing zero): nothing stripped.
    check(&((BI::from(1) << 128) - 1), 40);
}
