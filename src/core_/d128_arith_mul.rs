// D128 multiply / square. `_rnd_ctxnull` is the general body with a 113-bit
// fast path; `_tte` keeps a cheaper 64x64 prologue; the rest are thin
// specializations. Non-finite cases follow IEEE 754 (NaN propagation, 0*Inf
// invalid).

use super::*;
use crate::primitive::*;

#[inline(never)]
pub(crate) fn d128_multiply_rnd_ctxnull(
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
    if (ushr_64_64(hi49_sum, 48) == 0
        && prod_q_exp >= -6176
        && prod_q_exp <= 6111
        && (prod.dw3 | prod.dw2) == 0
        && ushr_64_64(prod.dw1, 48) == 0)
    {
        return D128::from_sign_qexp_coeff(prod_sign_flag, prod_q_exp, U128(prod.lo()));
    }
    if (bothFinite(x, y)) {
        return mulFnzFnz_rnd_ctxnull(x, y, rounding, ctxnull);
    }
    if (d128_isNAN(x) || d128_isNAN(y)) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    verify!("", d128_isINF(x) || d128_isINF(y));
    if ((d128_isINF(x) && d128_isZER(y)) || (d128_isINF(y) && d128_isZER(x))) {
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::MUL_ZERO_BY_INFINITY);
    }
    return d128_infinity(prod_sign_flag);
}

pub(crate) fn d128_multiply_tte(x: D128, y: D128) -> D128 {
    let x128 = d128_u128(x);
    let y128 = d128_u128(y);
    let all_hi_bits = x128.dw1() | y128.dw1();
    let prod_q_exp = d128_qExp(x).wrapping_add(d128_qExp(y));
    if (all_hi_bits == 0 && prod_q_exp >= -6176 && prod_q_exp <= 6111) {
        let prod_sign_flag = d128_signFlag(x) != d128_signFlag(y);
        let prod = mul_128_64x64(x128.dw0(), y128.dw0());
        if (ushr_64_64(prod.dw1(), 48) == 0) {
            return D128::from_sign_qexp_coeff(prod_sign_flag, prod_q_exp, prod);
        }
    }
    return d128_multiply_rnd_ctxnull(x, y, Round::TIES_TO_EVEN, None);
}

pub(crate) fn d128_multiply_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    return d128_multiply_rnd_ctxnull(x, y, rnd, None);
}
pub(crate) fn d128_multiply_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    return d128_multiply_rnd_ctxnull(x, y, ctx.round, Some(ctx));
}

// MARK: - Square

pub(crate) fn d128_square_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    return d128_multiply_rnd_ctxnull(x, x, rounding, ctxnull);
}

pub(crate) fn d128_square_tte(x: D128) -> D128 {
    let x128 = d128_u128(x);
    let x_q = d128_qExp(x);
    let prod_q_exp = x_q.wrapping_add(x_q);
    if (x128.dw1() == 0 && prod_q_exp >= -6176 && prod_q_exp <= 6111) {
        let prod = mul_128_64x64(x128.dw0(), x128.dw0());
        if (ushr_64_64(prod.dw1(), 48) == 0) {
            return D128::from_sign_qexp_coeff(false, prod_q_exp, prod); // a square is non-negative
        }
    }
    return d128_multiply_rnd_ctxnull(x, x, Round::TIES_TO_EVEN, None);
}

pub(crate) fn d128_square_rnd(x: D128, rnd: Round) -> D128 {
    return d128_multiply_rnd_ctxnull(x, x, rnd, None);
}
pub(crate) fn d128_square_ctx(x: D128, ctx: &Context) -> D128 {
    return d128_multiply_rnd_ctxnull(x, x, ctx.round, Some(ctx));
}

fn mulFnzFnz_rnd_ctxnull(x: D128, y: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let prod = mul_256_128x128(x.ubdLo64, d128_hi49(x), y.ubdLo64, d128_hi49(y));
    let prod_sign = d128_signFlag(x) != d128_signFlag(y);
    let prod_q_exp = d128_qExp(x).wrapping_add(d128_qExp(y));
    return finalize_256_ctxnull(
        prod_sign,
        prod_q_exp,
        prod,
        RESIDUE_EXACT,
        rounding,
        ctxnull,
    );
}
