// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 9.2 rSqrt(x) = 1/sqrt(x), correctly rounded in every rounding
// direction, in whole numbers as squareRoot is. An exact result takes the preferred
// exponent -floor(Q(x)/2). rSqrt(+-0) is +-inf with divideByZero; rSqrt(+inf) is +0.
//
// Ported from decimal128-c 423c4ed (core/src/D128RSqrt.c).
//
// rSqrt(x) = 1/sqrt(x), in whole numbers, as squareRoot is (u256_sqrt.rs): for x = c * 10^q
// with q even (an odd q gives 10c and q - 1), 1/sqrt(x) = sqrt(10^m / c) * 10^-((m + q)/2)
// for an even m chosen so that R = floor(10^m / c) has 75 or 76 digits. Its floor square
// root s has 38 or 39 digits, and the remainders of the division and of the root give where
// 1/sqrt(x) lies against s and s + 1/2 exactly: correctly rounded in every rounding
// direction, the exact results included. An exact result takes the preferred exponent
// -floor(Q(x)/2) (IEEE 754-2019 9.2.2), or as near to it as 34 digits allow. 1/sqrt(x) is
// between 10^-3073 and 10^3089, so it neither overflows nor underflows.

use super::fixed_point_exp_log::{
    unsigned128DividedBy64, wordsMultiply, wordsSquare, wordsToUnsigned128,
};
use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

// MARK: - rSqrt ladder

pub(crate) fn d128_rSqrt_tte(x: D128) -> D128 {
    d128_rSqrt_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_rSqrt_rnd(x: D128, rnd: Round) -> D128 {
    d128_rSqrt_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_rSqrt_ctx(x: D128, ctx: &Context) -> D128 {
    d128_rSqrt_rnd_ctxnull(x, ctx.round, Some(ctx))
}

/// IEEE 754-2019 Section 9.2 rSqrt(x) = 1/sqrt(x), correctly rounded in every rounding
/// direction.
pub(crate) fn d128_rSqrt_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_rSqrt_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isFinite(x) {
        if d128_isZero(x) {
            // rSqrt(+-0) = +-inf, a pole: divideByZero (IEEE 754-2019 9.2.1).
            return ctxSignalDivByZero_ctxnull(ctxnull, d128_signFlag(x));
        }
        if d128_signFlag(x) {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::SQUARE_ROOT_OF_NEG_FINITE_NON_ZERO,
                D128_QNAN0,
            );
        }
        return rSqrtFnz(x, rounding, ctxnull);
    }
    if d128_isNaN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isInfinite(x));
    if d128_signFlag(x) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::SQUARE_ROOT_OF_NEG_INFINITY,
            D128_QNAN0,
        );
    }
    d128_zero(false, 0) // rSqrt(+inf) = +0, no exception
}

/// The number of words of w[0 .. n) up to its top nonzero one. (C's wordCount)
#[inline(always)]
fn significantWordCount(w: &[u64], n: usize) -> usize {
    let mut n = n;
    while (n > 1) && (w[n - 1] == 0) {
        n -= 1;
    }
    n
}

/// Whether w (n words) is a multiple of 10^k, k at most 19.
#[inline(always)]
fn multipleOfPow10(w: &[u64], n: usize, k: i64) -> bool {
    let mut rem: u64 = 0;
    for i in (0..n).rev() {
        rem = udiv128_pow10(rem, w[i], k).1;
    }
    rem == 0
}

fn rSqrtFnz(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let cx = d128_u128(x).0;
    let q = d128_qExp(x);
    let mut c = [cx as u64, (cx >> 64) as u64];
    let mut qe = q;
    if (q & 1) != 0 {
        // 10c * 10^(q - 1), below 10^35 < 2^117
        let ten = (cx << 3).wrapping_add(cx << 1);
        c[0] = ten as u64;
        c[1] = (ten >> 64) as u64;
        qe = q - 1;
    }
    let d = digitLen_u128(c[0], c[1]);
    let m = 74 + d + ((74 + d) & 1); // even; 10^m / c is in (10^(m - d), 10^(m - d + 1)]
    // N = 10^m, m at most 110: below 2^366.
    let m1 = if m > 77 { 77 } else { m };
    let m2 = m - m1;
    let (a0, a1, a2, a3) = pow10_4(m1);
    let (b0, b1, b2, b3) = pow10_4(m2);
    let mut n = [0u64; 8];
    wordsMultiply(&mut n, &[a0, a1, a2, a3], 4, &[b0, b1, b2, b3], 4);
    let nn = significantWordCount(&n, 8);
    let nc = significantWordCount(&c, 2);
    // R = floor(N / c), below 10^76 < 2^253, and whether anything is left over.
    let mut quotient = [0u64; WORD_STRING_MAX_WORDS];
    let fraction = divideWordStrings(&mut quotient, &n, nn, &c, nc);
    let r = [quotient[0], quotient[1], quotient[2], quotient[3]];
    let bigR = U256 {
        dw0: r[0] as i64,
        dw1: r[1] as i64,
        dw2: r[2] as i64,
        dw3: r[3] as i64,
    };
    let sU = isqrtFloor(bigR); // s^2 <= R < (s + 1)^2
    let s = [sU.dw0 as u64, sU.dw1 as u64, sU.dw2 as u64, sU.dw3 as u64];
    // rem = R - s^2, at most 2s
    let mut sq = [0u64; 8];
    let mut rem = [0u64; 4];
    wordsSquare(&mut sq, &s, 4);
    let mut b: u64 = 0;
    for i in 0..4 {
        (rem[i], b) = sub64(r[i], sq[i], b);
    }
    // N / c - s^2 = rem + f, with f = (N mod c) / c in [0, 1). Against (s + 1/2)^2 - s^2 =
    // s + 1/4: rem < s is below a half, rem > s above; at rem = s it is f against 1/4.
    let mut cmp = 0;
    let mut i = 4;
    while i > 0 && cmp == 0 {
        i -= 1;
        cmp = if rem[i] < s[i] {
            -1
        } else if rem[i] > s[i] {
            1
        } else {
            0
        };
    }
    let remZero = (rem[0] | rem[1] | rem[2] | rem[3]) == 0;
    let residue = if remZero && !fraction {
        RESIDUE_EXACT
    } else if cmp < 0 {
        RESIDUE_LT_HALF
    } else if cmp > 0 {
        RESIDUE_GT_HALF
    } else {
        // N mod c = N - R c, below c < 2^117; 4 (N mod c) against c.
        let mut rc = [0u64; 6];
        wordsMultiply(&mut rc, &r, 4, &c, 2);
        let (left0, b) = sub64(n[0], rc[0], 0);
        let (left1, _) = sub64(n[1], rc[1], b);
        let four = wordsToUnsigned128(left1, left0) << 2;
        let cc = wordsToUnsigned128(c[1], c[0]);
        if four < cc {
            RESIDUE_LT_HALF
        } else if cc < four {
            RESIDUE_GT_HALF
        } else {
            RESIDUE_HALF
        }
    };
    let resultQExp = -((qe + m) / 2); // qe and m even
    let result = finalize_256_ctxnull(false, resultQExp, sU, residue, rounding, ctxnull);
    if residue == RESIDUE_EXACT {
        // Exact if the digits the rounding dropped were zeros; then the preferred exponent
        // -floor(Q(x)/2), or as near as 34 digits allow.
        let sd = digitLen_u128(s[0], s[1]); // s <= 10^38 < 2^127
        if sd > 34 && !multipleOfPow10(&s, 2, sd - 34) {
            return result;
        }
        let maxToStrip = -(q >> 1) - d128_qExp(result);
        if maxToStrip > 0 {
            return d128_stripTrailingZeros(result, maxToStrip);
        }
    }
    result
}
