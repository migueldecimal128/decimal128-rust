// IEEE 754 multiply and square. `d128_multiply_rnd_ctxnull` is the general body; the
// `_tte` (bare), `_rnd`, and `_ctx` forms are thin specializations of it (rounding/ctx
// folded in). Fast/slow split (as in add): the fast entry carries the cheap 64x64
// compact-product guard inline and tail-calls the slow entry
// `d128_multiply_slow_rnd_ctxnull` for every other case. The slow entry does the full
// 128x128->256 product (with its own fits-in-112 early-out before finalize), plus the
// FNZ and non-finite cases. Square's fast entry carries an x^2-specialized guard and
// tail-calls the same slow entry.

use super::*;
use crate::primitive::*;

#[inline(always)]
pub(crate) fn d128_multiply_tte(x: D128, y: D128) -> D128 {
    d128_multiply_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None)
}

#[inline(always)]
pub(crate) fn d128_multiply_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    d128_multiply_rnd_ctxnull(x, y, rnd, None)
}

#[inline(always)]
pub(crate) fn d128_multiply_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_multiply_rnd_ctxnull(x, y, ctx.round, Some(ctx))
}

/// Fast entry: both coefficients fit in 64 bits, the exponent sum is in range,
/// and the 64*64 product fits in 112 bits (a canonical coefficient): returns
/// directly, no rounding, no flags. Every other case tail-calls the out-of-line
/// d128_multiply_slow_rnd_ctxnull.
#[inline(always)]
pub(crate) fn d128_multiply_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Fast path: both coefficients fit in 64 bits (compact product), so the
    // product is a cheap 64x64->128. The exponent sum stays in range and the
    // product fits in 112 bits (canonical significand) => return directly, no
    // rounding, no flags. Otherwise tail-call the slow entry.
    // ubdHi64 is [ qExp:14 | sign:1 | coeffHi:49 ]; a 15-bit left shift drops
    // sign+qExp, so the OR is zero iff both coeffHi49 fields are zero (both
    // coefficients fit in 64 bits) => no per-operand mask needed.
    let all_hi_bits = (x.ubdHi64 | y.ubdHi64) << 15;
    let prod_q_exp = d128_qExp(x).wrapping_add(d128_qExp(y));
    if all_hi_bits == 0 && prod_q_exp >= -6176 && prod_q_exp <= 6111 {
        let prod_sign_flag = d128_signFlag(x) != d128_signFlag(y);
        let prod = mul_128_64x64(x.ubdLo64, y.ubdLo64);
        if ushr_64_64(prod.dw1(), 48) == 0 {
            return D128::from_sign_qexp_coeff(prod_sign_flag, prod_q_exp, prod);
        }
    }
    d128_multiply_slow_rnd_ctxnull(x, y, rounding, ctxnull)
}

/// Slow entry: the wide 128*128->256 product (with its own fits-in-112
/// early-out before finalize), plus the zero and non-finite cases. Kept out of
/// line so the fast entry stays small; square's fast entry also tail-calls
/// it.
#[inline(never)]
pub(crate) fn d128_multiply_slow_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let x_hi49 = d128_hi49(x);
    let y_hi49 = d128_hi49(y);
    let prod = mul_256_128x128(x.ubdLo64, x_hi49, y.ubdLo64, y_hi49);
    let hi49_sum = x_hi49.wrapping_add(y_hi49);
    let prod_q_exp = d128_qExp(x).wrapping_add(d128_qExp(y));
    let prod_sign_flag = d128_signFlag(x) != d128_signFlag(y);
    // Secondary fast return: coefficients too wide for the 64x64 guard, but the
    // full product still fits in 112 bits canonical => skip finalize.
    if ushr_64_64(hi49_sum, 48) == 0
        && prod_q_exp >= -6176
        && prod_q_exp <= 6111
        && (prod.dw3 | prod.dw2) == 0
        && ushr_64_64(prod.dw1, 48) == 0
    {
        return D128::from_sign_qexp_coeff(prod_sign_flag, prod_q_exp, U128(prod.lo()));
    }
    if bothFinite(x, y) {
        // Reuse the product computed above (no recompute) and round.
        return finalize_256_ctxnull(
            prod_sign_flag,
            prod_q_exp,
            prod,
            RESIDUE_EXACT,
            rounding,
            ctxnull,
        );
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    verify!("", d128_isINF(x) || d128_isINF(y));
    if (d128_isINF(x) && d128_isZER(y)) || (d128_isINF(y) && d128_isZER(x)) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::MUL_ZERO_BY_INFINITY,
            D128_QNAN0,
        );
    }
    d128_infinity(prod_sign_flag)
}

// MARK: - Square
//
// `x²` is `x · x`; the square fast entry carries an x²-specialized compact
// guard (single operand check, sign always non-negative) and tail-calls the
// shared multiply slow entry for everything else.

#[inline(always)]
pub(crate) fn d128_square_tte(x: D128) -> D128 {
    d128_square_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}

#[inline(always)]
pub(crate) fn d128_square_rnd(x: D128, rnd: Round) -> D128 {
    d128_square_rnd_ctxnull(x, rnd, None)
}

#[inline(always)]
pub(crate) fn d128_square_ctx(x: D128, ctx: &Context) -> D128 {
    d128_square_rnd_ctxnull(x, ctx.round, Some(ctx))
}

/// Square: x*x. The fast entry carries a square-specialized compact guard (one
/// operand to check; the sign is always non-negative) and tail-calls the
/// multiply slow entry for everything else.
#[inline(always)]
pub(crate) fn d128_square_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    // See d128_multiply_rnd_ctxnull: the 15-bit left shift drops sign+qExp, so
    // this is zero iff x's coeffHi49 is zero (x fits in 64 bits).
    let all_hi_bits = x.ubdHi64 << 15;
    let x_q = d128_qExp(x);
    let prod_q_exp = x_q.wrapping_add(x_q);
    if all_hi_bits == 0 && prod_q_exp >= -6176 && prod_q_exp <= 6111 {
        let prod = mul_128_64x64(x.ubdLo64, x.ubdLo64);
        if ushr_64_64(prod.dw1(), 48) == 0 {
            return D128::from_sign_qexp_coeff(false, prod_q_exp, prod); // a square is non-negative
        }
    }
    d128_multiply_slow_rnd_ctxnull(x, x, rounding, ctxnull)
}
