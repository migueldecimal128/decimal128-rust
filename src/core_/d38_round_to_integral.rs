// D38 round-to-integral (ties-to-away, toward-negative) and exact integer
// extraction, used by the exp/exp10 and pow range reductions.

use super::d38::{D38, d38_digitLen, d38_isZero, d38_qExp, d38_signFlag, d38_u128};
use super::div_pow10::{div_128_pow10_checked_q128res, div_128_pow10_q128res};
use crate::primitive::{
    RESIDUE_EXACT, RESIDUE_GT_HALF, RESIDUE_HALF, U128, add_128_128x128, fromLoHi_128_64x64,
    isZero_bool_128, mulPow10_128_128,
};

/// Rounds x to an integral value, ties away from zero (exp range reduction).
pub(crate) fn d38_roundToIntegralTiesToAway(x: D38) -> D38 {
    let q = d38_qExp(x);
    if (q >= 0) {
        return x; // already integral
    }
    if (d38_isZero(x)) {
        return D38::from_sign_qexp(d38_signFlag(x), 0, 0, 0);
    }
    let sign = d38_signFlag(x);
    let drop_digits = -q;
    // `_checked_` handles dropDigits >= digitLen (e.g. 0.5 -> quot 0 + HALF).
    let qr = div_128_pow10_checked_q128res(d38_u128(x), drop_digits);
    let mut quot = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
    if (qr.residue == RESIDUE_HALF || qr.residue == RESIDUE_GT_HALF) {
        quot = add_128_128x128(quot.dw0(), quot.dw1(), 1, 0); // ties away from zero
    }
    if (isZero_bool_128(quot.dw0(), quot.dw1())) {
        return D38::from_sign_qexp(sign, 0, 0, 0);
    }
    return D38::from_sign_qexp(sign, 0, quot.dw0(), quot.dw1());
}

/// Rounds x to an integral value toward negative infinity (floor). Used by pow.
pub(crate) fn d38_roundToIntegralTowardNegative(x: D38) -> D38 {
    let q = d38_qExp(x);
    if (q >= 0) {
        return x;
    }
    if (d38_isZero(x)) {
        return D38::from_sign_qexp(d38_signFlag(x), 0, 0, 0);
    }
    let sign = d38_signFlag(x);
    let drop_digits = -q;
    let qr = div_128_pow10_checked_q128res(d38_u128(x), drop_digits);
    let mut quot = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
    // floor: positive truncates toward zero; negative with any remainder steps
    // one more negative (magnitude + 1).
    if (sign && qr.residue != RESIDUE_EXACT) {
        quot = add_128_128x128(quot.dw0(), quot.dw1(), 1, 0);
    }
    if (isZero_bool_128(quot.dw0(), quot.dw1())) {
        return D38::from_sign_qexp(sign, 0, 0, 0);
    }
    return D38::from_sign_qexp(sign, 0, quot.dw0(), quot.dw1());
}

/// Returns x's exact integer value when x is an exact integer in i64 range;
/// otherwise the sentinel i64::MIN.
pub(crate) fn d38_toLongOrMin(x: D38) -> i64 {
    if (d38_isZero(x)) {
        return 0;
    }
    let q = d38_qExp(x);
    let sign = d38_signFlag(x);
    let digit_len = d38_digitLen(x);
    let u128 = d38_u128(x);

    let mag: U128;
    if (q == 0) {
        mag = u128;
    } else if (q > 0) {
        if (q > 18) {
            return i64::MIN;
        }
        mag = mulPow10_128_128(u128.dw0(), u128.dw1(), q); // <=19 digits, fits U128
    } else {
        // q < 0: integral only if the low (-q) digits are all zero.
        let drop_digits = -q;
        if (drop_digits >= digit_len) {
            return i64::MIN; // |x| < 1
        }
        let qr = div_128_pow10_q128res(u128, drop_digits);
        if (qr.residue != RESIDUE_EXACT) {
            return i64::MIN;
        }
        mag = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
    }

    if (mag.dw1() != 0) {
        return i64::MIN; // >= 2^64
    }
    let m = mag.dw0() as u64;
    if (sign) {
        if (m > (i64::MAX as u64) + 1) {
            return i64::MIN;
        }
        return (!m).wrapping_add(1) as i64; // -m
    }
    if (m > i64::MAX as u64) {
        return i64::MIN;
    }
    return m as i64;
}
