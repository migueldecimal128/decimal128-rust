// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 9.2 powr(x, y) = x^y as exp(y log(x)): no negative x, and its own
// special cases (9.2.1); otherwise pow, correctly rounded in every rounding direction, an
// exact result with the preferred exponent floor(y Q(x)).
//
// Ported from decimal128-c 423c4ed (core/src/D128Powr.c).

use super::round05_up::round05Up_finish_ctxnull;
use super::*;

const D128_POWR_ONE: D128 = d128_fromInt64(1);

// powr(x, y) = x^y as exp(y log(x)) (IEEE 754-2019 9.2): its domain excludes negative x, and
// its special cases are its own (9.2.1). For a finite x above zero and a finite nonzero y it
// is pow, whose value and preferred exponent floor(y Q(x)) it shares.

fn powrInvalid(ctxnull: Option<&Context>) -> D128 {
    ctxSignalInvalidOperation_ctxnull(
        ctxnull,
        InvalidCause::POWER_OF_NEG_BASE_NON_INTEGER_EXPONENT,
        D128_QNAN0,
    )
}

// MARK: - powr ladder

pub(crate) fn d128_powr_tte(x: D128, y: D128) -> D128 {
    d128_powr_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_powr_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    d128_powr_rnd_ctxnull(x, y, rnd, None)
}
pub(crate) fn d128_powr_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_powr_rnd_ctxnull(x, y, ctx.round, Some(ctx))
}

/// IEEE 754-2019 Section 9.2 powr(x, y) = x^y as exp(y log(x)), correctly rounded in
/// every rounding direction.
pub(crate) fn d128_powr_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_powr_rnd_ctxnull(x, y, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    // powr(qNaN, y) and powr(x, qNaN) are qNaN; a signaling NaN signals invalid.
    if d128_isNaN(x) || d128_isNaN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    let xZero = d128_isZero(x);
    let xInf = d128_isInfinite(x);
    if d128_signFlag(x) && !xZero {
        return powrInvalid(ctxnull); // x < 0, -inf included
    }
    if d128_isZero(y) {
        // powr(+-0, +-0) and powr(+inf, +-0) are invalid; powr(x, +-0) is 1 for finite x > 0.
        return if xZero || xInf {
            powrInvalid(ctxnull)
        } else {
            d128_fromInt64(1)
        };
    }
    let yNeg = d128_signFlag(y);
    let yInf = d128_isInfinite(y);
    if xZero {
        if yNeg {
            // powr(+-0, -inf) is +inf; powr(+-0, y) for finite y < 0 is +inf, a pole:
            // divideByZero.
            return if yInf {
                D128_POS_INFINITY
            } else {
                ctxSignalDivByZero_ctxnull(ctxnull, false)
            };
        }
        // powr(+-0, y) is +0 for y > 0: exact, with the preferred exponent floor(y Q(x)) for
        // a finite y.
        if yInf {
            return d128_zero(false, 0);
        }
        let e = multiPrecisionPreferredPowerExponent(unpackedFromD128(y), d128_qExp(x));
        return d128_zero(false, e); // within +-2^24 + 1; d128_zero clamps it to the range
    }
    if xInf {
        if yInf && !yNeg {
            return D128_POS_INFINITY;
        }
        return if yNeg {
            d128_zero(false, 0)
        } else {
            D128_POS_INFINITY
        };
    }
    // x is finite and above zero.
    if yInf {
        let cmp = cmpMagFnzFnz(x, D128_POWR_ONE);
        if cmp == 0 {
            return powrInvalid(ctxnull); // powr(+1, +-inf)
        }
        return if (cmp < 0) == yNeg {
            D128_POS_INFINITY
        } else {
            d128_zero(false, 0)
        };
    }
    d128_pow_rnd_ctxnull(x, y, rounding, ctxnull)
}
