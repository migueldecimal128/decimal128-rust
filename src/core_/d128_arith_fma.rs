// Fused multiply-add: x * y + a with a single rounding (IEEE 754-2019).
// `d128_fma_rnd_ctxnull` is the general body; the `_tte`, `_rnd` and `_ctx` forms are
// thin specializations. The fast path (product fits in 128 bits, exponent in range, a
// finite) makes the product an exact D128 and reuses add. The slow path keeps the
// product as a wide U256, widens a to U256, aligns, adds and finalizes once, so the
// whole fma rounds exactly once.

use super::*;
use crate::primitive::*;

/// `d128_fma_rnd_ctxnull` is the general body; the `_tte` (bare), `_rnd`,
/// and `_ctx` forms are thin specializations.
#[inline(never)]
pub(crate) fn d128_fma_rnd_ctxnull(
    x: D128,
    y: D128,
    a: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let prod = mul_256_128x128(x.ubdLo64, d128_hi49(x), y.ubdLo64, d128_hi49(y));
    let prod_q_exp = d128_qExp(x).wrapping_add(d128_qExp(y));
    let prod_sign_flag = d128_signFlag(x) != d128_signFlag(y);
    // Fast path: product fits in 128 bits, exponent in range, x, y and a finite.
    // x and y must be checked too: a special's qExp is an encoding code, and a
    // zero coefficient makes the product "fit", so the range test alone lets
    // Inf/NaN times a low-exponent zero through (CairoVectorsWorkOrder.md §3.2).
    if (prod.dw3 | prod.dw2) == 0
        && ushr_64_64(prod.dw1, 48) == 0
        && prod_q_exp >= -6176
        && prod_q_exp <= 6111
        && d128_isFIN(x)
        && d128_isFIN(y)
        && d128_isFIN(a)
    {
        let product = D128::from_sign_qexp_coeff(prod_sign_flag, prod_q_exp, U128(prod.lo()));
        return d128_add_rnd_ctxnull(product, a, rounding, ctxnull);
    }
    fmaSlow_rnd_ctxnull(x, y, a, U128(prod.hi()), U128(prod.lo()), rounding, ctxnull)
}

pub(crate) fn d128_fma_tte(x: D128, y: D128, a: D128) -> D128 {
    d128_fma_rnd_ctxnull(x, y, a, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_fma_rnd(x: D128, y: D128, a: D128, rnd: Round) -> D128 {
    d128_fma_rnd_ctxnull(x, y, a, rnd, None)
}
pub(crate) fn d128_fma_ctx(x: D128, y: D128, a: D128, ctx: &Context) -> D128 {
    d128_fma_rnd_ctxnull(x, y, a, ctx.round, Some(ctx))
}

#[inline(never)]
fn fmaSlow_rnd_ctxnull(
    x: D128,
    y: D128,
    a: D128,
    prodHi: U128,
    prodLo: U128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if d128_isNAN(x) || d128_isNAN(y) || d128_isNAN(a) {
        return fmaNanOperand_ctxnull(x, y, a, ctxnull);
    }

    if d128_isINF(a) {
        if (d128_isZER(x) && d128_isINF(y)) || (d128_isINF(x) && d128_isZER(y)) {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::MUL_ZERO_BY_INFINITY,
                D128_QNAN0,
            );
        }
        if d128_isINF(x) || d128_isINF(y) {
            let prod_sign = d128_signFlag(x) != d128_signFlag(y);
            if prod_sign != d128_signFlag(a) {
                return ctxSignalInvalidOperation_ctxnull(
                    ctxnull,
                    InvalidCause::MAGNITUDE_SUBTRACTION_OF_INFINITIES,
                    D128_QNAN0,
                );
            }
        }
        return a;
    }

    // a is FIN past this point.
    if (d128_isZER(x) && d128_isINF(y)) || (d128_isINF(x) && d128_isZER(y)) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::MUL_ZERO_BY_INFINITY,
            D128_QNAN0,
        );
    }
    if d128_isZER(x) || d128_isZER(y) {
        return fmaZeroProd_ctxnull(x, y, a, rounding, ctxnull);
    }
    if d128_isINF(x) || d128_isINF(y) {
        let prod_sign = d128_signFlag(x) != d128_signFlag(y);
        return fmaInfProdCtx(prod_sign, a);
    }

    // x, y both FNZ; a is FIN.
    let prod_sign = d128_signFlag(x) != d128_signFlag(y);
    let prod_q = d128_qExp(x).wrapping_add(d128_qExp(y));

    if d128_isZER(a) {
        return fmaFnzFnzZer_ctxnull(prod_sign, prod_q, prodHi, prodLo, a, rounding, ctxnull);
    }

    let prod_u256 = U256::from_hi_lo(prodHi.0, prodLo.0);
    let zero_sign = rounding == Round::ROUND_TOWARD_NEGATIVE;
    addWideAndFinalize_rnd_ctxnull(
        prod_sign,
        prod_q,
        prod_u256,
        d128_signFlag(a),
        d128_qExp(a),
        U256::from_lo(d128_u128(a).0),
        zero_sign,
        rounding,
        ctxnull,
    )
}

/// NaN propagation across three operands. sNaN priority: if any operand is
/// sNaN, signal invalid-op and pick an sNaN to quiet; otherwise pick the
/// first qNaN in (x, y, a) order. IEEE 754 also requires invalid-op to be
/// raised if the product would have been 0*INF, even when a NaN is being
/// propagated.
#[inline(never)]
fn fmaNanOperand_ctxnull(x: D128, y: D128, a: D128, ctxnull: Option<&Context>) -> D128 {
    let has_snan = d128_isSNAN(x) || d128_isSNAN(y) || d128_isSNAN(a);

    let picked_nan: D128 = if has_snan {
        if d128_isSNAN(x) {
            x
        } else if d128_isSNAN(y) {
            y
        } else {
            a
        }
    } else if d128_isNAN(x) {
        x
    } else if d128_isNAN(y) {
        y
    } else {
        a
    };

    let quieted = d128_quieted(picked_nan);

    if has_snan {
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::SNAN_OPERAND, quieted);
    }

    let a_is_the_only_nan = !d128_isNAN(x) && !d128_isNAN(y) && d128_isNAN(a);
    if a_is_the_only_nan && ((d128_isZER(x) && d128_isINF(y)) || (d128_isINF(x) && d128_isZER(y))) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::MUL_ZERO_BY_INFINITY,
            quieted,
        );
    }
    quieted
}

/// Product is zero (x or y is ZER, both finite). a is FIN. Determine the
/// signed-zero or scaled-FNZ result per IEEE 754.
#[inline(never)]
fn fmaZeroProd_ctxnull(
    x: D128,
    y: D128,
    a: D128,
    rounding: Round,
    _ctxnull: Option<&Context>,
) -> D128 {
    let prod_sign = d128_signFlag(x) != d128_signFlag(y);
    let prod_q = d128_qExp(x).wrapping_add(d128_qExp(y));

    if d128_isZER(a) {
        let fma_sign = if prod_sign == d128_signFlag(a) {
            prod_sign
        } else {
            rounding == Round::ROUND_TOWARD_NEGATIVE
        };
        return d128_zero(fma_sign, prod_q.min(d128_qExp(a)));
    }

    if prod_q < d128_qExp(a) {
        return preferMinimumQExp_exact(a, prod_q);
    }
    a
}

// Product is infinite. a is FIN. The product dominates; result is the
// signed infinity.
#[cfg_attr(not(feature = "verify"), allow(unused_variables))]
fn fmaInfProdCtx(infSign: bool, a: D128) -> D128 {
    verify!("", !d128_isNAN(a) && d128_isFIN(a));
    d128_infinity(infSign)
}

/// FNZ * FNZ + (signed zero). Result equals the product with preferred-
/// exponent rule: result qExp = min(prodQ, aQ) when achievable.
#[inline(never)]
fn fmaFnzFnzZer_ctxnull(
    prodSign: bool,
    prodQ: i64,
    prodHi: U128,
    prodLo: U128,
    a: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let prod_u256 = U256::from_hi_lo(prodHi.0, prodLo.0);
    let product_d128 =
        finalize_256_ctxnull(prodSign, prodQ, prod_u256, RESIDUE_EXACT, rounding, ctxnull);
    if d128_isFIN(product_d128) && !d128_isZER(product_d128) {
        return preferMinimumQExp_exact(product_d128, d128_qExp(a));
    }
    product_d128
}

fn addWideAndFinalize_rnd_ctxnull(
    prodSign: bool,
    prodQ: i64,
    prodCoeff: U256,
    aSign: bool,
    aQ: i64,
    aCoeff: U256,
    zeroSign: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let m_sign: bool;
    let m_q: i64;
    let m_coeff: U256;
    let n_sign: bool;
    let n_q: i64;
    let n_coeff: U256;
    if prodQ >= aQ {
        m_sign = prodSign;
        m_q = prodQ;
        m_coeff = prodCoeff;
        n_sign = aSign;
        n_q = aQ;
        n_coeff = aCoeff;
    } else {
        m_sign = aSign;
        m_q = aQ;
        m_coeff = aCoeff;
        n_sign = prodSign;
        n_q = prodQ;
        n_coeff = prodCoeff;
    }

    if m_sign == n_sign {
        addWideAndFinalizeLikeSign_rnd_ctxnull(
            m_sign, m_q, m_coeff, n_q, n_coeff, rounding, ctxnull,
        )
    } else {
        addWideAndFinalizeUnlikeSign_rnd_ctxnull(
            m_sign, m_q, m_coeff, n_sign, n_q, n_coeff, zeroSign, rounding, ctxnull,
        )
    }
}

// FMA_EXACT_ALIGN_DIGITS is how far the larger-exponent operand may be scaled up so
// that alignment is exact. If scaling m by the whole exponent gap keeps it within
// this many digits, m is scaled all the way, nothing is shifted off n, and
// finalize_256 does the one and only divide. Any bound up to 76 is correct (both
// aligned operands are then below 10^76, so their sum is below 2*10^76 < 2^256);
// 69 covers the product's 68 digits plus one, and measured the same as 71.
// Past it, m is scaled only toward the 34-digit result precision and n is shifted
// right with a residue, which keeps the far-addend case on finalize's 128-bit path.
const FMA_EXACT_ALIGN_DIGITS: i64 = 69;

/// Like-sign path. Result magnitude is |m| + |n| >= |m|.
/// shiftLeft cap = max(0, targetDigits - m.digitLen()). Truncated bits of n
/// are at most half an ULP at qAlign, absorbed by residue.
#[inline(always)]
fn addWideAndFinalizeLikeSign_rnd_ctxnull(
    sign: bool,
    mQ: i64,
    mCoeff: U256,
    nQ: i64,
    nCoeff: U256,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let q_delta = mQ - nQ;
    verify!("", q_delta >= 0);

    let m_digit_len = digitLen_int_256(mCoeff.dw0, mCoeff.dw1, mCoeff.dw2, mCoeff.dw3);
    let mut shift_left = q_delta;
    if q_delta > FMA_EXACT_ALIGN_DIGITS - m_digit_len {
        shift_left = q_delta.min((34 - m_digit_len).max(0));
    }

    let m_aligned = if shift_left == 0 {
        mCoeff
    } else {
        mulPow10_256_256(mCoeff.dw0, mCoeff.dw1, mCoeff.dw2, mCoeff.dw3, shift_left)
    };
    let q_align = mQ - shift_left;
    let gap = q_align - nQ;
    verify!("", gap >= 0);

    let qr = div_256_pow10_checked_q256res(nCoeff, gap);
    let n_aligned = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
    let coeff_sum = add_256_256x256(
        m_aligned.dw0,
        m_aligned.dw1,
        m_aligned.dw2,
        m_aligned.dw3,
        n_aligned.dw0,
        n_aligned.dw1,
        n_aligned.dw2,
        n_aligned.dw3,
    );
    finalize_256_ctxnull(sign, q_align, coeff_sum, qr.residue, rounding, ctxnull)
}

#[inline(always)]
fn addWideAndFinalizeUnlikeSign_rnd_ctxnull(
    mSign: bool,
    mQ: i64,
    mCoeff: U256,
    nSign: bool,
    nQ: i64,
    nCoeff: U256,
    zeroSign: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let q_delta = mQ - nQ;
    verify!("", q_delta >= 0);

    let m_digit_len = digitLen_int_256(mCoeff.dw0, mCoeff.dw1, mCoeff.dw2, mCoeff.dw3);
    let mut shift_left = q_delta;
    if q_delta > FMA_EXACT_ALIGN_DIGITS - m_digit_len {
        let n_digit_len = digitLen_int_256(nCoeff.dw0, nCoeff.dw1, nCoeff.dw2, nCoeff.dw3);
        let max_cancellation = m_digit_len.min(n_digit_len);
        let guard_digit = 1;
        shift_left = q_delta.min((34 + max_cancellation + guard_digit - m_digit_len).max(0));
    }

    let m_aligned = if shift_left == 0 {
        mCoeff
    } else {
        mulPow10_256_256(mCoeff.dw0, mCoeff.dw1, mCoeff.dw2, mCoeff.dw3, shift_left)
    };
    let q_align = mQ - shift_left;
    let gap = q_align - nQ;
    verify!("", gap >= 0);

    let qr = div_256_pow10_checked_q256res(nCoeff, gap);
    let n_aligned = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
    let residue = qr.residue;

    let ds = subAbs_d256swap_256x256(
        m_aligned.dw0,
        m_aligned.dw1,
        m_aligned.dw2,
        m_aligned.dw3,
        n_aligned.dw0,
        n_aligned.dw1,
        n_aligned.dw2,
        n_aligned.dw3,
    );
    let diff = ds.diff256();
    let swap = ds.swap;
    if diff == U256::zero() && residue == RESIDUE_EXACT {
        return d128_zero(zeroSign, q_align);
    }
    if swap {
        // |n| > |m|. Result takes n's sign; m exact, no inversion.
        return finalize_256_ctxnull(nSign, q_align, diff, residue, rounding, ctxnull);
    }
    if residue == RESIDUE_EXACT {
        return finalize_256_ctxnull(mSign, q_align, diff, RESIDUE_EXACT, rounding, ctxnull);
    }
    let one = U256::one();
    let dec = sub_256_256x256(
        diff.dw0, diff.dw1, diff.dw2, diff.dw3, one.dw0, one.dw1, one.dw2, one.dw3,
    );
    finalize_256_ctxnull(
        mSign,
        q_align,
        dec,
        residueSubtractionInverse(residue),
        rounding,
        ctxnull,
    )
}
