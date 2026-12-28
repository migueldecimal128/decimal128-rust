// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 5.4.1 squareRoot. The dispatch handles the special classes;
// the finite non-zero magnitude is computed by sqrtMagnitudeFnz_ctxnull as an exact
// integer square root in the unsigned-integer domain, which yields a correctly-rounded
// result for every input. An exact (perfect-square) result is then reduced toward the
// GDAS ideal exponent floor(Q/2).

use super::context::{Context, ctxNanOperand1_ctxnull, ctxSignalInvalidOperation_ctxnull};
use super::d128::{
    D128, D128_POS_INFINITY, D128_QNAN0, d128_digitLen, d128_isFinite, d128_isInfinite, d128_isNaN,
    d128_isZero, d128_qExp, d128_signFlag, d128_u128, d128_zero,
};
use super::d128_strip_trailing_zeros::d128_stripTrailingZeros;
use super::finalize::finalize_256_ctxnull;
use super::invalid_cause::InvalidCause;
use super::round::Round;
use super::round05_up::round05Up_finish_ctxnull;
use super::u256_sqrt::sqrtFloorScaled;
use crate::primitive::udiv128_pow10;
use crate::primitive::{RESIDUE_EXACT, U128, U256, isZero_bool_128};

pub(crate) fn d128_sqrt_tte(x: D128) -> D128 {
    d128_sqrt_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_sqrt_rnd(x: D128, rnd: Round) -> D128 {
    d128_sqrt_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_sqrt_ctx(x: D128, ctx: &Context) -> D128 {
    d128_sqrt_rnd_ctxnull(x, ctx.round, Some(ctx))
}

pub(crate) fn d128_sqrt_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_sqrt_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isFinite(x) {
        if d128_isZero(x) {
            // sqrt(±0) = ±0; exponent is floor(Q/2).
            return d128_zero(d128_signFlag(x), d128_qExp(x) >> 1);
        }
        if d128_signFlag(x) {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::SQUARE_ROOT_OF_NEG_FINITE_NON_ZERO,
                D128_QNAN0,
            );
        }
        return sqrtMagnitudeFnz_ctxnull(x, rounding, ctxnull);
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
    D128_POS_INFINITY
}

/// Square root of a positive, finite, non-zero value, correctly rounded.
///
/// The coefficient is scaled to a 75-76 digit integer `R` (parity chosen so
/// `(scaleUp - rQExp)` is even, keeping the exponent halving exact). Its exact
/// integer floor root `s = floor(sqrtR)` then has 38 digits -- 34 for the result
/// plus 4 guard digits -- and the exact remainder `rem = R - s^2` gives the
/// residue for the final round. `R`, `s^2` and the Newton intermediates all
/// stay below U256's 1.157*10^77 ceiling.
fn sqrtMagnitudeFnz_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let f = sqrtFloorScaled(d128_u128(x), d128_qExp(x), d128_digitLen(x));
    let result = finalize_256_ctxnull(false, f.resultQExp, f.s, f.residue, rounding, ctxnull);

    // GDAS ideal exponent floor(Q/2): reduce toward it ONLY for exact results
    // (perfect square whose root fits in <=34 digits). Inexact results keep full
    // precision; their trailing zeros are significant.
    let is_exact = (f.residue == RESIDUE_EXACT) && isMultipleOfPow10_4(f.s);
    if is_exact {
        let max_to_strip = (d128_qExp(x) >> 1) - d128_qExp(result);
        if max_to_strip > 0 {
            return d128_stripTrailingZeros(result, max_to_strip);
        }
    }
    result
}

/// True iff `s` is divisible by 10^4. Since `s` is always exactly 38 digits,
/// this holds exactly when its root reduces to <=34 significant digits.
#[inline(always)]
fn isMultipleOfPow10_4(s: U256) -> bool {
    let w = [s.dw0 as u64, s.dw1 as u64, s.dw2 as u64, s.dw3 as u64];
    let mut rem: u64 = 0;
    for i in (0..4).rev() {
        rem = udiv128_pow10(rem, w[i], 4).1;
    }
    rem == 0
}
