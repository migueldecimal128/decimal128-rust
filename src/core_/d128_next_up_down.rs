// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 5.3.1 nextUp / nextDown, plus the extreme finite-magnitude
// factories (maxFiniteMagnitude, minFiniteMagnitude). nextUp / nextDown return the
// immediately-larger / immediately-smaller representable value. The two are duals:
// nextDown(x) == -nextUp(-x). For finite values, the operation walks one ulp in the
// chosen direction. To handle decade boundaries cleanly (so that nextUp(0.99999...) ->
// 1.00000... in the natural cohort), the coefficient is first promoted to full
// precision (34 digits) by absorbing headroom from the representation, then the +-1
// step is applied. Carry across a decade boundary increments the exponent; underflow
// below the smallest subnormal collapses to zero or saturates depending on direction.

use super::*;
use crate::primitive::*;

/// The largest finite magnitude, (10^34 - 1) * 10^6111, with the given sign
/// (also finalize's overflow saturation value).
pub(crate) fn maxFiniteMagnitude(sign: bool) -> D128 {
    // (10^34 - 1) x 10^6111
    decimalFNZ_128(
        sign,
        6111,
        sub_128_128x128(pow10_128_dw0(34), pow10_128_dw1(34), 1, 0),
    )
}

/// The smallest finite (subnormal) magnitude, 1 * 10^-6176, with the given
/// sign.
pub(crate) fn minFiniteMagnitude(sign: bool) -> D128 {
    // 1 x 10^-6176
    decimalFNZ_64x64(sign, -6176, 1, 0)
}

/// Returns the smallest representable value greater than `x`.
/// IEEE 754-2019 Section 5.3.1 `nextUp`.
///
/// - For finite values, walks one ulp toward +inf.
/// - `+inf` returns `+inf`; `-inf` returns the most-negative finite.
/// - `+0` and `-0` return the smallest positive subnormal.
/// - A quiet NaN is returned unchanged.
/// - A signaling NaN is quieted; under a context, `invalidOperation`
///   is signaled. Under Quiet (`ctx == nil`), no flag is raised.
pub(crate) fn d128_nextUp_ctxnull(x: D128, ctxnull: Option<&Context>) -> D128 {
    nextUpOrDown_ctxnull(x, true, ctxnull)
}

/// Returns the largest representable value smaller than `x`.
/// IEEE 754-2019 Section 5.3.1 `nextDown`.
///
/// - For finite values, walks one ulp toward -inf.
/// - `-inf` returns `-inf`; `+inf` returns the most-positive finite.
/// - `+0` and `-0` return the smallest negative subnormal magnitude.
/// - A quiet NaN is returned unchanged.
/// - A signaling NaN is quieted; under a context, `invalidOperation`
///   is signaled. Under Quiet (`ctx == nil`), no flag is raised.
pub(crate) fn d128_nextDown_ctxnull(x: D128, ctxnull: Option<&Context>) -> D128 {
    nextUpOrDown_ctxnull(x, false, ctxnull)
}

fn nextUpOrDown_ctxnull(x: D128, isUp: bool, ctxnull: Option<&Context>) -> D128 {
    let sign_x = d128_signFlag(x);
    if d128_isFinite(x) {
        if d128_isZero(x) {
            // nextUp(±0) -> +minFinite; nextDown(±0) -> -minFinite.
            return minFiniteMagnitude(!isUp);
        }
        // Walk "toward zero" when sign matches direction, else "away".
        if sign_x == isUp {
            return nextFnzTowardZero(x);
        }
        return nextFnzAwayFromZero(x);
    }
    if d128_isInfinite(x) {
        if sign_x == isUp {
            // -∞ nextUp / +∞ nextDown -> maxFinite of that sign.
            return maxFiniteMagnitude(sign_x);
        }
        return x;
    }
    // NaN: qNaN as-is; sNaN quieted (and signaled under ctx).
    verify!("", d128_isNaN(x));
    if d128_isQuietNaN(x) {
        return x;
    }
    if let Some(c) = ctxnull {
        return ctxSignalSNanOperandFound_ctxnull(Some(c), x);
    }
    signalSNanOperandFound_quiet(x)
}

/// Walk one ulp away from zero (increase magnitude).
fn nextFnzAwayFromZero(x: D128) -> D128 {
    verify!("", d128_isFiniteNonzero(x));
    let sign_x = d128_signFlag(x);
    let mut q_exp = d128_qExp(x);
    let mut coeff = d128_u128(x);

    // Promote to full precision so the ±1 step is at the smallest ulp permitted.
    let headroom = (34 - d128_digitLen(x)).min(q_exp - (-6176));
    if headroom > 0 {
        coeff = mulPow10_128_128(coeff.dw0(), coeff.dw1(), headroom);
        q_exp -= headroom;
    }

    coeff = add_128_128x128(coeff.dw0(), coeff.dw1(), 1, 0);

    // Carry across the decade boundary: 10^34 -> 10^33 with qExp+1.
    if cmp_int_128x128_pow10(coeff.dw0(), coeff.dw1(), 34) == 0 {
        coeff = fromLoHi_128_64x64(pow10_128_dw0(33), pow10_128_dw1(33));
        q_exp += 1;
        if q_exp > 6111 {
            return d128_infinity(sign_x);
        }
    }
    decimalFNZ_128(sign_x, q_exp, coeff)
}

/// Walk one ulp toward zero (decrease magnitude).
fn nextFnzTowardZero(x: D128) -> D128 {
    verify!("", d128_isFiniteNonzero(x));
    let sign_x = d128_signFlag(x);
    let mut q_exp = d128_qExp(x);
    let mut coeff = d128_u128(x);

    let headroom = (34 - d128_digitLen(x)).min(q_exp - (-6176));
    if headroom > 0 {
        coeff = mulPow10_128_128(coeff.dw0(), coeff.dw1(), headroom);
        q_exp -= headroom;
    }

    // If coefficient is exactly 10^33 with exponent room, drop a decade to the
    // full 34-digit form before decrementing.
    if cmp_int_128x128_pow10(coeff.dw0(), coeff.dw1(), 33) == 0 && q_exp > -6176 {
        coeff = fromLoHi_128_64x64(pow10_128_dw0(34), pow10_128_dw1(34));
        q_exp -= 1;
    }
    coeff = sub_128_128x128(coeff.dw0(), coeff.dw1(), 1, 0);
    // Stepping from the smallest subnormal lands on zero.
    if isZero_bool_128(coeff.dw0(), coeff.dw1()) {
        return d128_zero(sign_x, q_exp);
    }
    decimalFNZ_128(sign_x, q_exp, coeff)
}
