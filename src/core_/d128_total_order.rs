// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754 Section 5.10 totalOrder, and totalOrderMag on |x| and |y|. Ordering (least
// to greatest):
//   -qNaN < -sNaN < -Inf < -finite < -0 < +0 < +finite < +Inf < +sNaN < +qNaN
// Within a finite cohort: for positives, smaller exponent comes first (1.0 < 1.00);
// for negatives, larger exponent comes first (-1.00 < -1.0). NaNs are ordered by
// payload (sign-adjusted).

use super::*;
use crate::primitive::*;

/// Returns `true` iff `x` totalOrders before-or-equal-to `other`.
pub(crate) fn d128_isTotallyOrdered(x: D128, other: D128) -> bool {
    d128_cmpTotal(x, other) <= 0
}

/// Returns `true` iff `|x|` totalOrders before-or-equal-to `|other|`.
pub(crate) fn d128_isTotallyOrderedMag(x: D128, other: D128) -> bool {
    d128_cmpTotalMag(x, other) <= 0
}

/// Internal: returns negative / 0 / positive, like memcmp.
pub(crate) fn d128_cmpTotal(x: D128, y: D128) -> i64 {
    let x_sign_mask = d128_signMask(x); // 0 or -1
    let y_sign_mask = d128_signMask(y);
    if x_sign_mask != y_sign_mask {
        // x negative -> x first (-1); x non-negative -> y first (+1).
        return (x_sign_mask << 1) + 1;
    }
    let cmp_mag = d128_cmpTotalMag(x, y);
    negateForSign(cmp_mag, x_sign_mask)
}

pub(crate) fn d128_cmpTotalMag(x: D128, y: D128) -> i64 {
    let x_nan = d128_isNaN(x);
    let y_nan = d128_isNaN(y);
    if !x_nan && !y_nan {
        return cmpTotalMagNotNaN(x, y);
    }
    cmpTotalMagNaN(x, y, x_nan, y_nan)
}

fn cmpTotalMagNotNaN(x: D128, y: D128) -> i64 {
    if d128_isFiniteNonzero(x) && d128_isFiniteNonzero(y) {
        return cmpTotalMagFnzFnz(x, y);
    }
    // INF beats everything else in magnitude.
    if d128_isInfinite(x) {
        return if d128_isInfinite(y) { 0 } else { 1 };
    }
    if d128_isInfinite(y) {
        return -1;
    }
    // No INF, no NaN: FNZ has greater magnitude than ZER.
    if d128_isFiniteNonzero(x) {
        return 1;
    }
    if d128_isFiniteNonzero(y) {
        return -1;
    }
    verify!("", d128_isZero(x) && d128_isZero(y));
    cmp_int(d128_qExp(x), d128_qExp(y))
}

fn cmpTotalMagFnzFnz(x: D128, y: D128) -> i64 {
    let cmp_mag = cmpMagFnzFnz(x, y);
    let cmp_exp = cmp_int(d128_qExp(x), d128_qExp(y));
    // Equal magnitudes (same cohort) tie-break on exponent. Branchless:
    // mask = -1 iff cmp_mag == 0, else 0.
    let cmp_mag_is_zero_mask = !(cmp_mag | cmp_mag.wrapping_neg()) >> 63;
    cmp_mag | (cmp_exp & cmp_mag_is_zero_mask)
}

fn cmpTotalMagNaN(x: D128, y: D128, xNaN: bool, yNaN: bool) -> i64 {
    verify!("", xNaN || yNaN);
    if !xNaN {
        return -1; // non-NaN < NaN in magnitude
    }
    if !yNaN {
        return 1;
    }
    // Both NaN. sNaN sorts after qNaN in the positive half (larger magnitude).
    let x_snan = d128_isSignaling(x);
    let y_snan = d128_isSignaling(y);
    if x_snan != y_snan {
        return if x_snan { -1 } else { 1 };
    }
    // Same NaN kind: order by payload.
    let x_payload = d128_nanPayload(x);
    let y_payload = d128_nanPayload(y);
    cmp_int_128x128(
        x_payload.dw0(),
        x_payload.dw1(),
        y_payload.dw0(),
        y_payload.dw1(),
    )
}

#[inline(always)]
fn cmp_int(a: i64, b: i64) -> i64 {
    if a < b {
        return -1;
    }
    if a > b {
        return 1;
    }
    0
}

/// (cmp ^ signMask) - signMask: cmp when signMask == 0, -cmp when signMask ==
/// -1.
#[inline(always)]
fn negateForSign(cmp: i64, signMask: i64) -> i64 {
    (cmp ^ signMask).wrapping_sub(signMask)
}
