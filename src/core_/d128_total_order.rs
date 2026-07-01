// IEEE 754 §5.10 totalOrder. Transliterated from Swift D128TotalOrder.
//
// Order (least to greatest):
//   -qNaN < -sNaN < -Inf < -finite < -0 < +0 < +finite < +Inf < +sNaN < +qNaN
// Within a finite cohort: positives order by smaller exponent first (1.0 < 1.00),
// negatives by larger exponent first (-1.00 < -1.0). NaNs order by payload.

use super::*;
use crate::primitive::*;

pub(crate) fn d128_isTotallyOrdered(x: D128, other: D128) -> bool {
    return compareTotalOrder(x, other) <= 0;
}

pub(crate) fn d128_isTotallyOrderedMag(x: D128, other: D128) -> bool {
    return compareTotalOrderMag(x, other) <= 0;
}

/// Negative / 0 / positive, like memcmp.
pub(crate) fn compareTotalOrder(x: D128, y: D128) -> i64 {
    let x_sign_mask = d128_signMask(x); // 0 or -1
    let y_sign_mask = d128_signMask(y);
    if (x_sign_mask != y_sign_mask) {
        // x negative -> x first (-1); x non-negative -> y first (+1).
        return (x_sign_mask << 1) + 1;
    }
    let cmp_mag = compareTotalOrderMag(x, y);
    return negateForSign(cmp_mag, x_sign_mask);
}

pub(crate) fn compareTotalOrderMag(x: D128, y: D128) -> i64 {
    let x_nan = d128_isNAN(x);
    let y_nan = d128_isNAN(y);
    if (!x_nan && !y_nan) {
        return totalOrderCompareMagNonNaN(x, y);
    }
    return compareTotalOrderMagNaN(x, y, x_nan, y_nan);
}

fn totalOrderCompareMagNonNaN(x: D128, y: D128) -> i64 {
    if (d128_isFNZ(x) && d128_isFNZ(y)) {
        return compareTotalOrderMagFnzFnz(x, y);
    }
    // INF beats everything else in magnitude.
    if (d128_isINF(x)) {
        return if (d128_isINF(y)) { 0 } else { 1 };
    }
    if (d128_isINF(y)) {
        return -1;
    }
    // No INF, no NaN: FNZ has greater magnitude than ZER.
    if (d128_isFNZ(x)) {
        return 1;
    }
    if (d128_isFNZ(y)) {
        return -1;
    }
    verify!("", d128_isZER(x) && d128_isZER(y));
    return cmp_int(d128_qExp(x), d128_qExp(y));
}

fn compareTotalOrderMagFnzFnz(x: D128, y: D128) -> i64 {
    let cmp_mag = cmpMagFnzFnz(x, y);
    let cmp_exp = cmp_int(d128_qExp(x), d128_qExp(y));
    // Equal magnitudes (same cohort) tie-break on exponent. Branchless:
    // mask = -1 iff cmp_mag == 0, else 0.
    let cmp_mag_is_zero_mask = !(cmp_mag | cmp_mag.wrapping_neg()) >> 63;
    return cmp_mag | (cmp_exp & cmp_mag_is_zero_mask);
}

fn compareTotalOrderMagNaN(x: D128, y: D128, xNaN: bool, yNaN: bool) -> i64 {
    verify!("", xNaN || yNaN);
    if (!xNaN) {
        return -1; // non-NaN < NaN in magnitude
    }
    if (!yNaN) {
        return 1;
    }
    // Both NaN. sNaN sorts after qNaN in the positive half (larger magnitude).
    let x_snan = d128_isSNAN(x);
    let y_snan = d128_isSNAN(y);
    if (x_snan != y_snan) {
        return if (x_snan) { -1 } else { 1 };
    }
    // Same NaN kind: order by payload.
    let x_payload = d128_nanPayload(x);
    let y_payload = d128_nanPayload(y);
    return cmp_int_128x128(
        x_payload.dw0(),
        x_payload.dw1(),
        y_payload.dw0(),
        y_payload.dw1(),
    );
}

#[inline(always)]
fn cmp_int(a: i64, b: i64) -> i64 {
    return (a > b) as i64 - (a < b) as i64;
}

#[inline(always)]
fn negateForSign(cmp: i64, signMask: i64) -> i64 {
    return (cmp ^ signMask).wrapping_sub(signMask);
}
