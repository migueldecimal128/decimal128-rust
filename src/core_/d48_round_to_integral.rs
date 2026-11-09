// D48 round-to-integral (ties-to-away and toward-negative) and the exact
// D48 -> i64 conversion used by the integer-exponent math kernels (Swift
// D48RoundToIntegral.swift, C D48RoundToIntegral.c).

use super::d48::*;
use crate::primitive::{
    RESIDUE_EXACT, RESIDUE_GT_HALF, RESIDUE_HALF, U192, U320, add_320_320x64,
    divPow10_checked_q320res, divPow10_q320res, mulPow10_320,
};

/// Rounds x to an integral value, ties away from zero (the exp range reduction).
pub(crate) fn d48_roundToIntegralTiesToAway(x: D48) -> D48 {
    let q = d48_qExp(x);
    if q >= 0 {
        return x; // already integral
    }
    let sign = d48_signFlag(x);
    if d48_isZero(x) {
        return d48_fromSignQExp_160(sign, 0, U192::zero());
    }
    let qr = divPow10_checked_q320res(d48_u320(x), -q);
    let mut quot = qr.quot();
    if (qr.residue == RESIDUE_HALF) || (qr.residue == RESIDUE_GT_HALF) {
        quot = add_320_320x64(quot, 1); // ties away from zero
    }
    d48_fromSignQExp_160(sign, 0, quot.to_u192())
}

/// floor(x): positive truncates toward zero; negative with any remainder steps
/// one more negative (magnitude + 1).
pub(crate) fn d48_roundToIntegralTowardNegative(x: D48) -> D48 {
    let q = d48_qExp(x);
    if q >= 0 {
        return x; // already integral
    }
    let sign = d48_signFlag(x);
    if d48_isZero(x) {
        return d48_fromSignQExp_160(sign, 0, U192::zero());
    }
    let qr = divPow10_checked_q320res(d48_u320(x), -q);
    let mut quot = qr.quot();
    if sign && (qr.residue != RESIDUE_EXACT) {
        quot = add_320_320x64(quot, 1);
    }
    d48_fromSignQExp_160(sign, 0, quot.to_u192())
}

/// Returns x's exact integer value when x is an exact integer in i64 range;
/// otherwise the sentinel `i64::MIN`.
pub(crate) fn d48_toLongOrMin(x: D48) -> i64 {
    if d48_isZero(x) {
        return 0;
    }
    let q = d48_qExp(x);
    let sign = d48_signFlag(x);
    let digit_len = d48_digitLen(x);
    let c = d48_u320(x);

    let mag: U320 = if q == 0 {
        c
    } else if q > 0 {
        if q > 18 {
            return i64::MIN;
        }
        mulPow10_320(c, q) // <= 66 digits, fits U320
    } else {
        let drop_digits = -q;
        if drop_digits >= digit_len {
            return i64::MIN; // |x| < 1
        }
        let qr = divPow10_q320res(c, drop_digits);
        if qr.residue != RESIDUE_EXACT {
            return i64::MIN;
        }
        qr.quot()
    };

    if (mag.dw1 | mag.dw2 | mag.dw3 | mag.dw4) != 0 {
        return i64::MIN; // >= 2^64
    }
    let m = mag.dw0 as u64;
    if sign {
        if m > (i64::MAX as u64) + 1 {
            return i64::MIN;
        }
        return (!m).wrapping_add(1) as i64; // -m
    }
    if m > (i64::MAX as u64) {
        return i64::MIN;
    }
    m as i64
}
