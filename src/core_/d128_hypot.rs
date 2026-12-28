// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 9.2 hypot(x, y) = sqrt(x^2 + y^2), correctly rounded in every
// rounding direction (decimal128-c-libbid's method: the exact whole-number root of the exact
// sum of squares). An exact result takes the preferred exponent min(Q(x), Q(y)).
//
// Ported from decimal128-c 423c4ed (core/src/D128Hypot.c), which ported it from
// decimal128-c-libbid 7180e91 (src/bid128_hypot.c, d128bid_hypot): both operands as whole
// numbers of a common power of ten, below 10^54, their squares summed exactly, and the
// whole-number square root of the sum with whether it is exact. That decides every result,
// rounded once: correctly rounded in every rounding direction. An exact result takes the
// preferred exponent min(Q(x), Q(y)) (IEEE 754-2019 9.2.2), or as near to it as 34 digits
// allow.
//
// In Rust: C's out-parameters are return values or slices, C's u128 is u128, and C's
// double sqrt is f64::sqrt with std, or the same correctly rounded square root in software
// without it (the crate is no_std without libm).

use super::fixed_point_exp_log::{
    FixedThreeWords, fixedAdd, fixedMultiply, fixedSquare, fixedSubtract, fixedThree,
    unsigned128DividedByPow10, wordsMultiply, wordsShiftRight, wordsSquare, wordsToUnsigned128,
};
use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

// MARK: - hypot ladder

pub(crate) fn d128_hypot_tte(x: D128, y: D128) -> D128 {
    d128_hypot_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_hypot_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    d128_hypot_rnd_ctxnull(x, y, rnd, None)
}
pub(crate) fn d128_hypot_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_hypot_rnd_ctxnull(x, y, ctx.round, Some(ctx))
}

/// IEEE 754-2019 Section 9.2 hypot(x, y) = sqrt(x^2 + y^2), correctly rounded in every
/// rounding direction.
pub(crate) fn d128_hypot_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_hypot_rnd_ctxnull(x, y, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isFiniteNonzero(x) && d128_isFiniteNonzero(y) {
        return hypotFnzFnz(x, y, rounding, ctxnull);
    }
    hypotSpecial(x, y, ctxnull)
}

/// NaNs, infinities and zeros (IEEE 754-2019 9.2.1): hypot(+-inf, qNaN) and hypot(qNaN,
/// +-inf) are +inf; a signaling NaN signals invalid; hypot(+-0, +-0) is +0. A zero gives the
/// other operand's magnitude, exactly.
fn hypotSpecial(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if d128_isNaN(x) || d128_isNaN(y) {
        if (d128_isInfinite(x) && d128_isQuietNaN(y)) || (d128_isQuietNaN(x) && d128_isInfinite(y))
        {
            return D128_POS_INFINITY;
        }
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    if d128_isInfinite(x) || d128_isInfinite(y) {
        return D128_POS_INFINITY;
    }
    // A zero: the other operand's magnitude, with the smaller of the two exponents, or as
    // near to it as 34 digits allow.
    let qx = d128_qExp(x);
    let qy = d128_qExp(y);
    let low = if qx < qy { qx } else { qy };
    if d128_isZero(x) && d128_isZero(y) {
        return d128_zero(false, low);
    }
    let other = if d128_isZero(x) { y } else { x };
    let c = d128_u128(other).0;
    let q = d128_qExp(other);
    let mut pad = q - low;
    let room = 34 - digitLen_u128(c as u64, (c >> 64) as u64);
    if pad > room {
        pad = room;
    }
    let mut padded = c;
    if pad > 0 {
        let t = timesPow10(padded, pad);
        padded = wordsToUnsigned128(t[1], t[0]);
    }
    D128::from_sign_qexp_coeff(false, q - pad, U128(padded))
}

/// c * 10^k, below 2^256.
#[inline(always)]
fn timesPow10(c: u128, k: i64) -> [u64; 4] {
    let (t0, t1, t2, t3) = pow10_4(k);
    let mut p = [0u64; 6];
    wordsMultiply(
        &mut p,
        &[t0, t1, t2, t3],
        4,
        &[c as u64, (c >> 64) as u64],
        2,
    );
    [p[0], p[1], p[2], p[3]]
}

/// The correctly rounded square root of a positive normal double: f64::sqrt with std.
#[cfg(feature = "std")]
#[inline(always)]
fn sqrtDouble(v: f64) -> f64 {
    v.sqrt()
}

/// The correctly rounded square root of a positive normal double, in whole numbers: v = m
/// 2^k with k even, sqrt(v) = sqrt(m 2^52) 2^((k - 52)/2), sqrt(m 2^52) having 53 bits,
/// rounded to nearest (no tie is possible).
#[cfg(not(feature = "std"))]
fn sqrtDouble(v: f64) -> f64 {
    sqrtDoubleInWholeNumbers(v)
}

#[cfg(any(test, not(feature = "std")))]
pub(crate) fn sqrtDoubleInWholeNumbers(v: f64) -> f64 {
    let bits = v.to_bits();
    let mut m = (bits & ((1u64 << 52) - 1)) | (1u64 << 52);
    let mut k = ((bits >> 52) & 0x7ff) as i64 - 1075; // v = m 2^k
    if (k & 1) != 0 {
        m <<= 1;
        k -= 1;
    }
    let big: u128 = (m as u128) << 52; // in [2^104, 2^106)
    // floor(sqrt(big)), bit by bit
    let mut root: u128 = 0;
    let mut rem: u128 = big;
    let mut bit: u128 = 1u128 << 106;
    while bit > big {
        bit >>= 2;
    }
    while bit != 0 {
        if rem >= root + bit {
            rem -= root + bit;
            root = (root >> 1) + bit;
        } else {
            root >>= 1;
        }
        bit >>= 2;
    }
    // rem = big - root^2; above root + 1/4 rounds up
    if rem > root {
        root += 1;
    }
    let e = (k - 52) / 2;
    (root as u64 as f64) * f64::from_bits(((e + 1023) as u64) << 52)
}

/// floor(sqrt(n)), of at most 188 bits, and whether it is exact.
fn rootExact(r: &mut [u64; 3], n: &[u64; 6]) -> bool {
    let mut top = 5usize;
    while n[top] == 0 {
        top -= 1;
    }
    let sh = (384 - 64 * top as i64 - bitLen_u64(n[top])) & !1; // n 2^sh / 2^384 is in [1/4, 1)
    let mut m = [0u64; 6];
    for i in (0..6i64).rev() {
        let ws = sh >> 6;
        let bs = (sh & 63) as u32;
        let hi = if i >= ws { n[(i - ws) as usize] } else { 0 };
        let lo = if i > ws { n[(i - ws - 1) as usize] } else { 0 };
        m[i as usize] = if bs == 0 {
            hi
        } else {
            (hi << bs) | (lo >> (64 - bs))
        };
    }
    let a = fixedThree(m[3], m[4], m[5]);
    // q = 1 / (2 sqrt a), in (1/2, 1]: from 50 bits by two Newton steps
    let d = 0.5 / sqrtDouble((a.w2 as f64) * f64::from_bits((1023 - 64) << 52));
    let mut q = fixedThree(
        0,
        0,
        if d >= 0.99999999999999 {
            u64::MAX
        } else {
            (d * f64::from_bits((1023 + 64) << 52)) as u64
        },
    );
    let quarter = fixedThree(0, 0, 1u64 << 62);
    for _ in 0..2 {
        let u = fixedMultiply(fixedSquare(q), a); // near 1/4
        let low = u.w2 < quarter.w2;
        let mut t: FixedThreeWords = if low {
            fixedSubtract(quarter, u)
        } else {
            fixedSubtract(u, quarter)
        };
        t = fixedMultiply(t, q);
        t = fixedAdd(t, t).0;
        q = if low {
            fixedAdd(q, t).0
        } else {
            fixedSubtract(q, t)
        };
    }
    let s = fixedMultiply(a, q); // sqrt(a) / 2, low by a few last bits
    wordsShiftRight(r, 3, &[s.w0, s.w1, s.w2], 3, sh / 2 - 1);
    let mut p = [0u64; 6];
    loop {
        // r is right, or off by one
        wordsSquare(&mut p, &r[..], 3);
        let mut b: u64 = 0;
        let mut e = [0u64; 6];
        let mut any: u64 = 0;
        for i in 0..6 {
            (e[i], b) = sub64(n[i], p[i], b);
            any |= e[i];
        }
        if b != 0 {
            (r[0], b) = sub64(r[0], 1, 0);
            (r[1], b) = sub64(r[1], 0, b);
            r[2] = r[2].wrapping_sub(b);
            continue;
        }
        if any == 0 {
            return true;
        }
        let two = [
            r[0] << 1,
            (r[1] << 1) | (r[0] >> 63),
            (r[2] << 1) | (r[1] >> 63),
        ];
        if (e[5] | e[4] | e[3]) == 0 {
            let more = if e[2] != two[2] {
                e[2] > two[2]
            } else if e[1] != two[1] {
                e[1] > two[1]
            } else {
                e[0] > two[0]
            };
            if !more {
                return false;
            }
        }
        let c: u64;
        (r[0], c) = add64(r[0], 1, 0);
        (r[1], b) = add64(r[1], 0, c);
        r[2] = r[2].wrapping_add(b);
    }
}

/// z * 10^e, and residue for what follows it, rounded.
#[inline(always)]
fn hypotResult(
    z: u128,
    e: i64,
    residue: Residue,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    finalize_128_ctxnull(false, e, U128(z), residue, rounding, ctxnull)
}

fn hypotFnzFnz(x: D128, y: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let mut a = d128_u128(x).0;
    let mut b = d128_u128(y).0;
    let mut qa = d128_qExp(x);
    let mut qb = d128_qExp(y);
    // The power of ten just above each operand's first digit.
    let mut sa = qa + digitLen_u128(a as u64, (a >> 64) as u64);
    let mut sb = qb + digitLen_u128(b as u64, (b >> 64) as u64);
    if sa < sb {
        core::mem::swap(&mut a, &mut b);
        core::mem::swap(&mut qa, &mut qb);
        core::mem::swap(&mut sa, &mut sb);
    }
    if sa - sb >= 20 {
        // a, and a relative 10^-38 at most
        let k = 34 - (sa - qa);
        let t = timesPow10(a, k);
        return hypotResult(
            wordsToUnsigned128(t[1], t[0]),
            qa - k,
            RESIDUE_LT_HALF,
            rounding,
            ctxnull,
        );
    }
    // Both as whole numbers of 10^e, below 10^54, with at least 36 digits in the larger.
    let low = if qa < qb { qa } else { qb };
    let mut e = low;
    if sa - e < 36 {
        e = sa - 36;
    }
    let u = timesPow10(a, qa - e);
    let v = timesPow10(b, qb - e);
    let mut p = [0u64; 6];
    let mut s = [0u64; 6];
    wordsSquare(&mut p, &u, 3);
    wordsSquare(&mut s, &v, 3);
    let mut c: u64 = 0;
    for i in 0..6 {
        (s[i], c) = add64(p[i], s[i], c);
    }
    let mut r = [0u64; 3];
    let exact = rootExact(&mut r, &s);
    let mut drop = sa - e - 36; // the root has sa - e or sa - e + 1 digits; keep 36 or 37
    if exact && (drop == 0) {
        // Back to the exponent 10^low, or as near as 34 digits allow
        let mut z = wordsToUnsigned128(r[1], r[0]);
        while e < low {
            let (q10, rem) = unsigned128DividedByPow10(z, 1);
            if rem != 0 {
                break;
            }
            z = q10;
            e += 1;
        }
        return hypotResult(z, e, RESIDUE_EXACT, rounding, ctxnull);
    }
    let mut sticky: u64 = (!exact) as u64;
    while drop > 0 {
        let step = if drop < 18 { drop } else { 18 };
        let mut rem: u64 = 0;
        for i in (0..3).rev() {
            (r[i], rem) = udiv128_pow10(rem, r[i], step);
        }
        sticky |= rem;
        e += step;
        drop -= 18;
    }
    hypotResult(
        wordsToUnsigned128(r[1], r[0]),
        e,
        if sticky != 0 {
            RESIDUE_LT_HALF
        } else {
            RESIDUE_EXACT
        },
        rounding,
        ctxnull,
    )
}

#[cfg(test)]
mod tests {
    use super::sqrtDoubleInWholeNumbers;

    /// The software square root (the no_std build's) is the correctly rounded one: the
    /// same bits as f64::sqrt over the inputs rootExact gives it, [1/4, 1), and beyond.
    #[test]
    fn software_sqrt_matches_f64_sqrt() {
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        for i in 0..200_000u64 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let w = state | (1u64 << 62); // as rootExact's top word: at least 2^62
            let v = if i % 2 == 0 {
                (w as f64) * f64::from_bits((1023 - 64) << 52)
            } else {
                f64::from_bits((state >> 12) | (((1023 + (i % 40) as i64 - 20) as u64) << 52))
            };
            assert_eq!(
                sqrtDoubleInWholeNumbers(v).to_bits(),
                v.sqrt().to_bits(),
                "{v}"
            );
        }
    }
}
