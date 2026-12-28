// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 5.3.1 minimum / maximum operations. Eight variants from three
// orthogonal axes:
//   - min vs max
//   - numeric vs not (numeric: NaN treated as missing operand)
//   - magnitude vs not (compare |x| vs |y|; numeric value used to break ties)
// On magnitude ties, the numeric-value comparison determines the result (e.g.
// minimumMagnitude(-3, +3) returns -3). On numeric-value ties between distinct cohorts
// or signed zeros, totalOrder breaks the tie. These quiet forms raise no flags, even on
// a signaling NaN; the _ctx forms in D128CtxMinMax add flag observability.

use super::*;
use crate::primitive::*;

pub(crate) fn d128_minimum(x: D128, y: D128) -> D128 {
    minMaxImpl(x, y, MIN_OP)
}
pub(crate) fn d128_maximum(x: D128, y: D128) -> D128 {
    minMaxImpl(x, y, MAX_OP)
}
pub(crate) fn d128_minimumNumber(x: D128, y: D128) -> D128 {
    minMaxImpl(x, y, MIN_NUM_OP)
}
pub(crate) fn d128_maximumNumber(x: D128, y: D128) -> D128 {
    minMaxImpl(x, y, MAX_NUM_OP)
}
pub(crate) fn d128_minimumMagnitude(x: D128, y: D128) -> D128 {
    minMaxImpl(x, y, MIN_MAG_OP)
}
pub(crate) fn d128_maximumMagnitude(x: D128, y: D128) -> D128 {
    minMaxImpl(x, y, MAX_MAG_OP)
}
pub(crate) fn d128_minimumMagnitudeNumber(x: D128, y: D128) -> D128 {
    minMaxImpl(x, y, MIN_MAG_NUM_OP)
}
pub(crate) fn d128_maximumMagnitudeNumber(x: D128, y: D128) -> D128 {
    minMaxImpl(x, y, MAX_MAG_NUM_OP)
}

// MARK: - Op encoding (matches Kotlin)

const MAX_MASK: i64 = 1;
const MAG_MASK: i64 = 2;
const NUM_MASK: i64 = 4;

const MIN_OP: i64 = 0;
const MAX_OP: i64 = MAX_MASK;
const MIN_MAG_OP: i64 = MAG_MASK;
const MAX_MAG_OP: i64 = MAX_MASK | MAG_MASK;
const MIN_NUM_OP: i64 = NUM_MASK;
const MAX_NUM_OP: i64 = MAX_MASK | NUM_MASK;
const MIN_MAG_NUM_OP: i64 = MAG_MASK | NUM_MASK;
const MAX_MAG_NUM_OP: i64 = MAX_MASK | MAG_MASK | NUM_MASK;

// MARK: - Implementation

fn minMaxImpl(x: D128, y: D128, op: i64) -> D128 {
    if !d128_isNaN(x) && !d128_isNaN(y) {
        return minMaxNonNaN(x, y, op);
    }
    minMaxNaN(x, y, op)
}

fn minMaxNonNaN(x: D128, y: D128, op: i64) -> D128 {
    let mut cmp = if (op & MAG_MASK) != 0 {
        cmpNumericMagnitude(x, y)
    } else {
        cmpNumericSigned(x, y)
    };
    if cmp == 0 {
        cmp = d128_cmpTotal(x, y);
    }
    // cmp >= 0 means x >= y. For max we want x; for min we want y.
    let pick_x = (cmp >= 0) == ((op & MAX_MASK) != 0);
    if pick_x { x } else { y }
}

fn minMaxNaN(x: D128, y: D128, op: i64) -> D128 {
    verify!("", d128_isNaN(x) || d128_isNaN(y));
    if (op & NUM_MASK) != 0 {
        // numeric variant: NaN treated as a missing operand.
        if !d128_isNaN(x) {
            if d128_isSignaling(y) {
                signalInvalidCmp754_quiet();
            }
            return x;
        }
        if !d128_isNaN(y) {
            if d128_isSignaling(x) {
                signalInvalidCmp754_quiet();
            }
            return y;
        }
        // both NaN: fall through to propagation.
    }
    propagateNAN(x, y)
}

fn propagateNAN(x: D128, y: D128) -> D128 {
    verify!("", d128_isNaN(x) || d128_isNaN(y));
    if d128_isSignaling(x) {
        return d128_quieted(x);
    }
    if d128_isSignaling(y) {
        return d128_quieted(y);
    }
    if d128_isNaN(x) {
        return d128_quieted(x);
    }
    d128_quieted(y)
}

// MARK: - Numeric comparison (no NaN)

/// Signed numeric compare for min/max. Returns -1/0/1. Assumes no NaN.
/// Treats +0 == -0. Cohort differences yield 0.
fn cmpNumericSigned(x: D128, y: D128) -> i64 {
    verify!("", !d128_isNaN(x) && !d128_isNaN(y));
    if d128_bothFinite(x, y) {
        if d128_isZero(x) && d128_isZero(y) {
            return 0;
        }
        if d128_isZero(x) {
            return if d128_signFlag(y) { 1 } else { -1 };
        }
        if d128_isZero(y) {
            return if d128_signFlag(x) { -1 } else { 1 };
        }
        // both FNZ
        let x_sign_flag = d128_signFlag(x);
        if x_sign_flag != d128_signFlag(y) {
            return if x_sign_flag { -1 } else { 1 };
        }
        let cmp_mag = cmpMagFnzFnz(x, y);
        return if x_sign_flag { -cmp_mag } else { cmp_mag };
    }
    // at least one INF
    if d128_isInfinite(x) && d128_isInfinite(y) {
        if d128_signFlag(x) == d128_signFlag(y) {
            return 0;
        }
        return if d128_signFlag(x) { -1 } else { 1 };
    }
    if d128_isInfinite(x) {
        return if d128_signFlag(x) { -1 } else { 1 };
    }
    if d128_signFlag(y) { 1 } else { -1 }
}

/// Unsigned magnitude compare for min/max. Returns -1/0/1. Assumes no NaN.
fn cmpNumericMagnitude(x: D128, y: D128) -> i64 {
    verify!("", !d128_isNaN(x) && !d128_isNaN(y));
    if d128_isFiniteNonzero(x) && d128_isFiniteNonzero(y) {
        return cmpMagFnzFnz(x, y);
    }
    // INF/ZER combinations only: INF beats non-INF; ZER loses to non-ZER.
    let x_inf = d128_isInfinite(x) as i64;
    let y_inf = d128_isInfinite(y) as i64;
    let x_zer = d128_isZero(x) as i64;
    let y_zer = d128_isZero(y) as i64;
    (x_inf - y_inf) | (y_zer - x_zer)
}
