// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// stripTrailingZeros, an extended operation: removes up to maxToStrip trailing decimal
// zeros from a finite value's coefficient and raises its exponent by the same count,
// capped by the upward exponent room. The numeric value is unchanged; only the cohort
// representation differs. sqrt uses it for its GDAS ideal-exponent reduction.

use super::context::{Context, ctxNanOperand1_ctxnull};
use super::d128::{
    D128, d128_hi49, d128_isInfinite, d128_isNaN, d128_isZero, d128_qExp, d128_signFlag, d128_zero,
    decimalFNZ_64x64,
};
use crate::primitive::strip_s128sc_128;

/// Returns this value with up to `maxToStrip` trailing decimal zeros
/// removed from the coefficient, increasing `qExp` by the same count.
/// The numeric value is unchanged.
///
/// Non-finite values: infinities are returned unchanged; NaNs propagate
/// (with sNaN quieted -- no flag raised under Quiet).
/// Zeros collapse to the canonical zero with `qExp = 0`.
///
/// - Parameter maxToStrip: Upper bound on zeros to remove. Defaults
///   to 99 which effectively means "strip all available".
pub(crate) fn d128_stripTrailingZeros(x: D128, maxToStrip: i64) -> D128 {
    stripTrailingZerosImpl(x, maxToStrip, None)
}

pub(crate) fn d128_stripTrailingZeros_ctx(x: D128, maxToStrip: i64, ctx: &Context) -> D128 {
    stripTrailingZerosImpl(x, maxToStrip, Some(ctx))
}

/// Shared implementation. `ctx == nil` for Quiet, non-nil for ctx-aware.
fn stripTrailingZerosImpl(x: D128, maxToStrip: i64, _ctxnull: Option<&Context>) -> D128 {
    if d128_isNaN(x) {
        return ctxNanOperand1_ctxnull(None, x);
    }
    if d128_isInfinite(x) {
        return x;
    }
    if d128_isZero(x) {
        return d128_zero(d128_signFlag(x), 0);
    }
    if maxToStrip <= 0 {
        return x;
    }
    let x_q = d128_qExp(x);
    let effective_max = maxToStrip.min(6111 - x_q);
    if effective_max <= 0 {
        return x;
    }
    let ss = strip_s128sc_128(x.ubdLo64, d128_hi49(x), effective_max);
    if ss.stripCount == 0 {
        return x;
    }
    decimalFNZ_64x64(
        d128_signFlag(x),
        x_q + ss.stripCount,
        ss.stripped128().dw0(),
        ss.stripped128().dw1(),
    )
}
