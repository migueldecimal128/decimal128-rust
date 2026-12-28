// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 §9.2 pown(x, n) = x^n, Go's math/decimal Pown: the special cases and
// the exact powers decided from the coefficients, and the rest computed in multiple
// precision (multi_precision_elementary.rs) and rounded once, so that the results are
// Go's bit for bit under ties to even. Go rounds only to nearest with ties to even; the
// other rounding directions round the same 37 digits and sticky bit, which serve any
// direction. The flags are the port's: zero to a negative power is a division by zero,
// and the rounding signals inexact, overflow and underflow. Ported from decimal128-c
// (core/src/D128Pown.c).
//
// In Rust: n is i64 and every value of it is valid: |n| is taken as u64
// (unsigned_abs), so n = i64::MIN needs no special case.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

// MARK: - small n: the exact power, rounded once

/// The exact path keeps c^|n| whole when it fits in this many bits (16 words).
const EXACT_POWER_MAX_BITS: u64 = 1024;
const EXACT_POWER_MAX_U64_COUNT: usize = (EXACT_POWER_MAX_BITS / 64) as usize;

/// The digits the exact path hands to the rounding: the format's 34 and 3 more, as the
/// multiple-precision path does, so a nonzero remainder below them only needs to be
/// marked (RESIDUE_LT_HALF), never compared with a half.
const EXACT_POWER_KEPT_DIGITS: i64 = 37;

fn trimmedU64Count(words: &[u64]) -> usize {
    let mut count = words.len();
    while count > 0 && words[count - 1] == 0 {
        count -= 1;
    }
    count
}

fn u64StringBitLength(words: &[u64]) -> i64 {
    match words.last() {
        None => 0,
        Some(&top) => 64 * (words.len() as i64 - 1) + bitLen_u64(top),
    }
}

/// multiplyU64Strings sets product[..a.len() + b.len()] to a * b, for a nonempty a,
/// and returns its word count without leading zero words. The first row is stored, not
/// added, so product needs no clearing; each later row adds into its own subslice, so
/// the word loops carry no bounds checks. A word times a word plus two words fits in
/// 128 bits.
fn multiplyU64Strings(product: &mut [u64], a: &[u64], b: &[u64]) -> usize {
    let product = &mut product[..a.len() + b.len()];
    for (i, &ai) in a.iter().enumerate() {
        let (row, above) = product[i..].split_at_mut(b.len());
        let mut carry: u64 = 0;
        if i == 0 {
            for (p, &bj) in row.iter_mut().zip(b) {
                let t = (ai as u128) * (bj as u128) + carry as u128;
                *p = t as u64;
                carry = (t >> 64) as u64;
            }
        } else {
            for (p, &bj) in row.iter_mut().zip(b) {
                let t = (ai as u128) * (bj as u128) + *p as u128 + carry as u128;
                *p = t as u64;
                carry = (t >> 64) as u64;
            }
        }
        above[0] = carry;
    }
    trimmedU64Count(product)
}

/// multiplyU64StringBySmall multiplies words[..count] (room for one more word) by factor
/// in place and returns the new count.
fn multiplyU64StringBySmall(words: &mut [u64], count: usize, factor: u64) -> usize {
    let (low, top) = words[..count + 1].split_at_mut(count);
    let mut carry: u64 = 0;
    for w in low.iter_mut() {
        let t = (*w as u128) * (factor as u128) + carry as u128;
        *w = t as u64;
        carry = (t >> 64) as u64;
    }
    top[0] = carry;
    if carry != 0 {
        count + 1
    } else {
        trimmedU64Count(low)
    }
}

/// powerOfTenU64String sets words (room for U64_STRING_MAX_COUNT) to 10^digits and returns
/// its word count.
fn powerOfTenU64String(words: &mut [u64], digitsIn: i64) -> usize {
    let mut digits = digitsIn;
    words[0] = 1;
    let mut count = 1;
    while digits >= 19 {
        count = multiplyU64StringBySmall(words, count, p10lo(19));
        digits -= 19;
    }
    if digits > 0 {
        count = multiplyU64StringBySmall(words, count, p10lo(digits));
    }
    count
}

/// exactCoefficientPower returns coefficient^count, by squaring and multiplying, in
/// buffers[k][..words], as (k, words). The caller has checked that the power fits in
/// EXACT_POWER_MAX_BITS; the two buffers take turns as the product.
fn exactCoefficientPower(
    buffers: &mut [[u64; 2 * EXACT_POWER_MAX_U64_COUNT]; 2],
    coefficient: &[u64],
    count: u64,
) -> (usize, usize) {
    let [first, second] = buffers;
    let (mut current, mut next) = (first, second);
    current[..coefficient.len()].copy_from_slice(coefficient);
    let mut currentU64Count = coefficient.len();
    let mut inSecond = false;
    let mut bit = bitLen_u64(count) - 2;
    while bit >= 0 {
        let square = &current[..currentU64Count];
        currentU64Count = multiplyU64Strings(next, square, square);
        core::mem::swap(&mut current, &mut next);
        inSecond = !inSecond;
        if ((count >> bit) & 1) != 0 {
            currentU64Count = multiplyU64Strings(next, &current[..currentU64Count], coefficient);
            core::mem::swap(&mut current, &mut next);
            inSecond = !inSecond;
        }
        bit -= 1;
    }
    (inSecond as usize, currentU64Count)
}

/// decimalDigitsAtMost returns a lower bound on the number of decimal digits of a
/// positive integer of bitLength bits: the true count or one less.
fn decimalDigitsAtMost(bitLength: i64) -> i64 {
    (((bitLength - 1) * 1233) >> 12) + 1
}

/// pownByExactPower computes x^n, for a finite nonzero x and |n| >= 2, from the exact
/// integer power of x's coefficient, rounded once: correctly rounded, so the result is
/// the one Go gives. It returns None, and leaves the work to the multiple-precision
/// path, when the power would not fit in EXACT_POWER_MAX_BITS or when the result is
/// exact (whose exponent then follows the preferred one).
fn pownByExactPower(x: D128, n: i64, rounding: Round, ctxnull: Option<&Context>) -> Option<D128> {
    let mut c = d128_u128(x).0;
    let mut exponent = d128_qExp(x);
    // Without trailing zeros, the power has none either, so a power longer than the kept
    // digits is never exact.
    loop {
        let (high, low, remainder) = udiv128by64_pow10((c >> 64) as u64, c as u64, 1);
        if remainder != 0 {
            break;
        }
        c = ((high as u128) << 64) | low as u128;
        exponent += 1;
    }
    let count = n.unsigned_abs();
    let coefficientU64Count = if (c >> 64) != 0 { 2 } else { 1 };
    let coefficientBits = 128 - c.leading_zeros() as u64;
    if count > EXACT_POWER_MAX_BITS || coefficientBits * count > EXACT_POWER_MAX_BITS {
        return None;
    }
    if n > 0 && coefficientBits * count <= 126 {
        // The power has at most coefficientBits * count bits: the check below, made
        // before the power is computed.
        return None;
    }
    let negative = d128_signFlag(x) && (n & 1) != 0;
    let coefficient = [c as u64, (c >> 64) as u64];
    let mut buffers = [[0u64; 2 * EXACT_POWER_MAX_U64_COUNT]; 2];
    let (which, powerU64Count) =
        exactCoefficientPower(&mut buffers, &coefficient[..coefficientU64Count], count);
    let power = &buffers[which][..powerU64Count];
    let powerBits = u64StringBitLength(power);
    let powerExponent = exponent * count as i64;
    let mut kept = [0u64; U64_STRING_MAX_COUNT + 2]; // dividend words - divisor words + 2
    let mut ten = [0u64; U64_STRING_MAX_COUNT];
    let remainderNonzero: bool;
    let keptExponent: i64;
    if n > 0 {
        if powerBits <= 126 {
            return None; // at most 38 digits: exact, or the multiple-precision path is as quick
        }
        // Drop all but the first 37 or 38 digits: power / 10^dropped.
        let dropped = decimalDigitsAtMost(powerBits) - EXACT_POWER_KEPT_DIGITS;
        let tenU64Count = powerOfTenU64String(&mut ten, dropped);
        remainderNonzero = divideU64Strings(&mut kept, power, powerU64Count, &ten, tenU64Count);
        keptExponent = powerExponent + dropped;
    } else {
        // 1 / (power * 10^powerExponent) = (10^scale / power) * 10^(-scale - powerExponent),
        // with scale such that the quotient has 36 or 37 digits.
        let scale = decimalDigitsAtMost(powerBits) + EXACT_POWER_KEPT_DIGITS - 1;
        let tenU64Count = powerOfTenU64String(&mut ten, scale);
        remainderNonzero = divideU64Strings(&mut kept, &ten, tenU64Count, power, powerU64Count);
        keptExponent = -scale - powerExponent;
    }
    if !remainderNonzero {
        return None; // exact: the multiple-precision path gives the preferred exponent
    }
    // keptExponent is within a few million of zero: |exponent| <= 6177 + 33 and count <=
    // EXACT_POWER_MAX_BITS; finalize overflows or underflows it as needed.
    Some(finalize_128_ctxnull(
        negative,
        keptExponent,
        U128(((kept[1] as u128) << 64) | kept[0] as u128),
        RESIDUE_LT_HALF,
        rounding,
        ctxnull,
    ))
}

// MARK: - ladder

pub(crate) fn d128_pown_tte(x: D128, n: i64) -> D128 {
    d128_pown_rnd_ctxnull(x, n, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_pown_rnd(x: D128, n: i64, rnd: Round) -> D128 {
    d128_pown_rnd_ctxnull(x, n, rnd, None)
}
pub(crate) fn d128_pown_ctx(x: D128, n: i64, ctx: &Context) -> D128 {
    d128_pown_rnd_ctxnull(x, n, ctx.round, Some(ctx))
}

/// IEEE 754-2019 Section 9.2 pown(x, n): x raised to a signed integer power, correctly
/// rounded in every rounding direction.
pub(crate) fn d128_pown_rnd_ctxnull(
    x: D128,
    n: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_pown_rnd_ctxnull(x, n, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isNaN(x) {
        // pown(x, 0) is 1 unless x is a signaling NaN (IEEE 754-2019 §9.2).
        if n == 0 && d128_isQuietNaN(x) {
            return d128_fromInt64(1);
        }
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    if d128_isFinite(x) && !d128_isZero(x) {
        // One correctly rounded operation, whose preferred exponent is pown's n * Q(x):
        // the same result as the evaluation below, without it.
        match n {
            1 => return x,
            2 => return d128_square_rnd_ctxnull(x, rounding, ctxnull),
            -1 => return d128_divide_rnd_ctxnull(d128_fromInt64(1), x, rounding, ctxnull),
            0 => return d128_fromInt64(1),
            _ => {
                if let Some(result) = pownByExactPower(x, n, rounding, ctxnull) {
                    return result;
                }
            }
        }
    }
    let dx = unpackedFromD128(x);
    let r = multiPrecisionPown128(dx, n);
    if r.value.kind == UnpackedKind::Infinity {
        if dx.kind == UnpackedKind::Finite {
            return ctxSignalDivByZero_ctxnull(ctxnull, r.value.negative); // 0^(n<0)
        }
        return d128_infinity(r.value.negative); // inf^(n>0)
    }
    // The coefficient has 37 digits when sticky is set, so the rounding drops at least
    // three and the fraction below its last digit only breaks a tie among them.
    roundUnroundedResult_ctxnull(r, rounding, ctxnull)
}

// MARK: - exact builders

/// +/-1 carrying quantum exponent `qExp` (in [-33, 0]); coefficient is 10^(-qExp).
pub(crate) fn d128_oneWithQExp(sign: bool, qExp: i64) -> D128 {
    let p = -qExp;
    let coeff = fromLoHi_128_64x64(pow10_128_dw0(p), pow10_128_dw1(p));
    D128::from_sign_qexp_coeff(sign, qExp, coeff)
}
