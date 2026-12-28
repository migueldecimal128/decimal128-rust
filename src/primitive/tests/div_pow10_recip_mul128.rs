// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Validates `divPow10_q128res_128_recipmul` (the single-multiply reciprocal
// kernel for `U128 / 10^pow10`, `pow10 ∈ 1…38`) against an independent `u128`
// divide/mod reference. The reference is the definition of the result, so any
// disagreement is a kernel (or M/S table) defect. The random sweep is the real
// exercise of the table: large dividends are the worst case for reciprocal
// exactness.

use crate::primitive::*;
use crate::test_support::*;

// MARK: - Reference

/// The defining result: floor quotient plus the residue of the discarded
/// remainder relative to half an ulp. Uses only exact u128 arithmetic — no
/// overflow, since for k≥1 the divisor is even so `tenK/2` is exact and
/// `r < tenK < 2^127`.
fn reference(x: u128, k: i64) -> (u128, Residue) {
    let ten_k = 10u128.pow(k as u32);
    let q = x / ten_k;
    let r = x % ten_k;
    if r == 0 {
        return (q, RESIDUE_EXACT);
    }
    let half = ten_k >> 1; // exact: tenK is even for k ≥ 1
    if r < half {
        return (q, RESIDUE_LT_HALF);
    }
    if r == half {
        return (q, RESIDUE_HALF);
    }
    (q, RESIDUE_GT_HALF)
}

fn check(x: u128, k: i64, label: &str) {
    let (exp_q, exp_res) = reference(x, k);
    let got = divPow10_q128res_128_recipmul(x as i64, (x >> 64) as i64, k);
    let got_q = fromLoHi_128_64x64(got.quotDw0, got.quotDw1).0;
    assert_eq!(got_q, exp_q, "quotient mismatch [{label}] x={x} k={k}");
    assert_eq!(
        got.residue,
        exp_res,
        "residue mismatch [{label}] x={x} k={k}: got {}, want {}",
        residueName(got.residue),
        residueName(exp_res)
    );
}

// MARK: - Explicit edge vectors

#[test]
fn explicit_edges() {
    // Each residue class at k=1, plus k=0-adjacent magnitudes.
    check(0, 1, "zero");
    check(100, 2, "exact_100/100");
    check(102, 2, "ltHalf_102/100");
    check(150, 2, "half_150/100");
    check(107, 2, "gtHalf_107/100");
    check(u64::MAX as u128, 1, "u64max");
    check(u128::MAX, 1, "u128max/10");
    check(u128::MAX, 38, "u128max/1e38");
    // Quotient that just spills past 64 bits.
    check(1u128 << 70, 3, "2^70/1000");
}

// MARK: - Per-k boundary vectors

/// Around each residue boundary `m·10^k + {0, 1, half-1, half, half+1, tenK-1}`,
/// for several multipliers `m` including the largest that keeps x ≤ U128.max.
#[test]
fn boundaries_all_k() {
    for k in 1..=38 {
        let ten_k = 10u128.pow(k as u32);
        let half = ten_k >> 1;
        let max_m = (u128::MAX - (ten_k - 1)) / ten_k;
        let ms: [u128; 7] = [0, 1, 2, 3, max_m / 2, max_m.wrapping_sub(1), max_m];
        for m in ms {
            let base = m.wrapping_mul(ten_k); // base + (tenK-1) ≤ U128.max by maxM construction
            check(base, k, &format!("exact m={m}"));
            check(base.wrapping_add(1), k, &format!("lt-low m={m}"));
            check(
                base.wrapping_add(half.wrapping_sub(1)),
                k,
                &format!("lt-near m={m}"),
            );
            check(base.wrapping_add(half), k, &format!("half m={m}"));
            check(
                base.wrapping_add(half.wrapping_add(1)),
                k,
                &format!("gt-near m={m}"),
            );
            check(
                base.wrapping_add(ten_k.wrapping_sub(1)),
                k,
                &format!("gt-high m={m}"),
            );
        }
    }
}

// MARK: - Deterministic random sweep

#[test]
fn random_sweep_all_k() {
    let mut rng = SplitMix64(0x1234_5678_9ABC_DEF0);
    let per_k = 3000;
    for k in 1..=38 {
        for i in 0..per_k {
            // Vary magnitude: mask to a random bit length so small
            // dividends are covered alongside full-width ones.
            let bits = (rng.next() % 128) as u32 + 1; // 1...128
            let raw = rng.next_u128();
            let x = if bits >= 128 {
                raw
            } else {
                raw & ((1u128 << bits) - 1)
            };
            check(x, k, &format!("rand#{i}"));
        }
    }
}
