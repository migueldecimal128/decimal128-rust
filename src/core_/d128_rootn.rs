// IEEE 754-2019 §9.2 rootn(x, n) = x^(1/n) for integer n ≠ 0. Transliterated
// from Swift D128Rootn: when |n| is a power of two, take √ repeatedly (then
// reciprocal for n < 0); otherwise |x|^(1/n) via pow, restoring the sign for odd
// n. Intermediate √ steps use the public correctly-rounded d128_sqrt.

use super::*;

pub(crate) fn d128_rootn_tte(x: D128, n: i64) -> D128 {
    return d128_rootn_rnd_ctxnull(x, n, Round::TIES_TO_EVEN, None);
}
pub(crate) fn d128_rootn_rnd(x: D128, n: i64, rnd: Round) -> D128 {
    return d128_rootn_rnd_ctxnull(x, n, rnd, None);
}
pub(crate) fn d128_rootn_ctx(x: D128, n: i64, ctx: &Context) -> D128 {
    return d128_rootn_rnd_ctxnull(x, n, ctx.round, Some(ctx));
}

pub(crate) fn d128_rootn_rnd_ctxnull(
    x: D128,
    n: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if (n == 0) {
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::ROOTN_BAD_ARGS);
    }
    let x_sign = d128_signFlag(x);
    let n_is_odd = (n & 1) != 0;

    if (d128_isFIN(x)) {
        if (d128_isZER(x)) {
            // rootn(±0, n): n < 0 → ±∞ (divideByZero); n > 0 → ±0. Sign carries
            // only for odd n.
            let result_sign = n_is_odd && x_sign;
            if (n < 0) {
                return ctxSignalDivByZero_ctxnull(ctxnull, result_sign);
            }
            return d128_zero(result_sign, 0);
        }
        // Finite non-zero.
        if (x_sign && !n_is_odd) {
            return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::ROOTN_BAD_ARGS); // even root of a negative
        }
        return rootnFNZ(x, n, rounding, ctxnull);
    }
    if (d128_isNAN(x)) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isINF(x));
    // x = ±∞.
    if (x_sign && n_is_odd) {
        return if (n < 0) {
            d128_zero(true, 0)
        } else {
            D128_NEG_INFINITY
        }; // -∞, odd n
    }
    if (x_sign) {
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::ROOTN_BAD_ARGS); // -∞, even n
    }
    return if (n < 0) {
        d128_zero(false, 0)
    } else {
        D128_POS_INFINITY
    }; // +∞
}

fn rootnFNZ(x: D128, n: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    // |n| as an unsigned magnitude (handles n == i64::MIN without overflow).
    let n_abs = n.unsigned_abs();

    if (n_abs.count_ones() == 1) {
        // |n| is a power of two: x^(1/n) = √ applied `shifts` times. Intermediate
        // roots are quiet/ties-to-even; the last honors the caller's rounding/flags.
        let shifts = n_abs.trailing_zeros() as i64;
        let mut z = x;
        let mut i = 0;
        while (i < shifts) {
            z = if (i == shifts - 1) {
                d128_sqrt_rnd_ctxnull(z, rounding, ctxnull)
            } else {
                d128_sqrt_tte(z)
            };
            i += 1;
        }
        if (n < 0) {
            z = d128_divide_rnd_ctxnull(d128_fromInt(1), z, rounding, ctxnull);
        }
        return z;
    }

    // General case: |x|^(1/n), with the sign restored for odd n.
    let abs_x = d128_abs(x);
    let n_reciprocal = d128_divide_tte(d128_fromInt(1), d128_fromInt(n));
    let z = d128_pow_rnd_ctxnull(abs_x, n_reciprocal, rounding, ctxnull);
    return if (d128_signFlag(x)) {
        d128_negate(z)
    } else {
        z
    };
}
