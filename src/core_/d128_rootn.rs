// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 9.2 rootn(x, n) = x^(1/n) for an integer n != 0. n = 1 is x
// itself, n = 2 a square root and n = -1 a reciprocal: one correctly rounded operation
// each. Any other n is computed in multiple precision to as many digits as the rounding
// needs (multi_precision_elementary.rs, Go's math/decimal method), then rounded once:
// correctly rounded in every rounding direction. An exact root takes the preferred
// exponent floor(Q(x) / n).
//
// In Rust: n is i64 and every value of it is valid: |n| is u64 (unsigned_abs), so
// n = i64::MIN needs no special case.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

const D128_ROOTN_ONE: D128 = d128_fromInt64(1);

pub(crate) fn d128_rootn_tte(x: D128, n: i64) -> D128 {
    d128_rootn_rnd_ctxnull(x, n, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_rootn_rnd(x: D128, n: i64, rnd: Round) -> D128 {
    d128_rootn_rnd_ctxnull(x, n, rnd, None)
}
pub(crate) fn d128_rootn_ctx(x: D128, n: i64, ctx: &Context) -> D128 {
    d128_rootn_rnd_ctxnull(x, n, ctx.round, Some(ctx))
}

/// IEEE 754-2019 Section 9.2 rootn(x, n) = x^(1/n) for integer n != 0: correctly
/// rounded in every rounding direction.
pub(crate) fn d128_rootn_rnd_ctxnull(
    x: D128,
    n: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_rootn_rnd_ctxnull(x, n, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if n == 0 {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::ROOTN_BAD_ARGS,
            D128_QNAN0,
        );
    }
    let x_sign = d128_signFlag(x);
    let n_is_odd = (n & 1) != 0;

    if d128_isFinite(x) {
        if d128_isZero(x) {
            // rootn(±0, n): n < 0 → ±∞ (divideByZero); n > 0 → ±0. Sign carries
            // only for odd n.
            let result_sign = n_is_odd && x_sign;
            if n < 0 {
                return ctxSignalDivByZero_ctxnull(ctxnull, result_sign);
            }
            return d128_zero(result_sign, 0);
        }
        // Finite non-zero.
        if x_sign && !n_is_odd {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::ROOTN_BAD_ARGS,
                D128_QNAN0,
            ); // even root of a negative
        }
        return rootnFNZ(x, n, rounding, ctxnull);
    }
    if d128_isNaN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isInfinite(x));
    // x = ±∞.
    if x_sign && n_is_odd {
        return if n < 0 {
            d128_zero(true, 0)
        } else {
            D128_NEG_INFINITY
        }; // -∞, odd n
    }
    if x_sign {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::ROOTN_BAD_ARGS,
            D128_QNAN0,
        ); // -∞, even n
    }
    if n < 0 {
        d128_zero(false, 0)
    } else {
        D128_POS_INFINITY
    } // +∞
}

fn rootnFNZ(x: D128, n: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    match n {
        1 => return x,
        2 => return d128_sqrt_rnd_ctxnull(x, rounding, ctxnull),
        -1 => return d128_divide_rnd_ctxnull(D128_ROOTN_ONE, x, rounding, ctxnull),
        _ => {}
    }
    roundUnroundedResult_ctxnull(
        multiPrecisionRootn128(unpackedFromD128(x), n),
        rounding,
        ctxnull,
    )
}
