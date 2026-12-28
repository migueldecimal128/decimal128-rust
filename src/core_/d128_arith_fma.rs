// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Fused multiply-add: x * y + a with a single rounding (IEEE 754-2019).
// `d128_fma_rnd_ctxnull` is the general body; the `_tte`, `_rnd` and `_ctx` forms are
// thin specializations. The fast path (product fits in 128 bits, exponent in range, a
// finite) makes the product an exact D128 and reuses add. The slow path keeps the
// product as a wide U256, widens a to U256, aligns, adds and finalizes once, so the
// whole fma rounds exactly once.

use super::round05_up::round05Up_finish_ctxnull;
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
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_fma_rnd_ctxnull(x, y, a, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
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
        && d128_isFinite(x)
        && d128_isFinite(y)
        && d128_isFinite(a)
    {
        let product = D128::from_sign_qexp_coeff(prod_sign_flag, prod_q_exp, U128(prod.lo()));
        return d128_add_rnd_ctxnull(product, a, rounding, ctxnull);
    }
    fmaSlow_rnd_ctxnull(x, y, a, U128(prod.hi()), U128(prod.lo()), rounding, ctxnull)
}

/// d128_fma_tte is the ties-to-even x * y + a without a context, in one frame for
/// finite nonzero operands (GoUbdKernelGapWorkOrder.md, FMA). The product p is formed
/// exactly (up to 68 digits); m is the operand with the larger exponent and n the
/// other, G apart.
///
///   - Exact alignment (digits(m) + G <= 76): m * 10^G +- n is exact in four words at
///     n's exponent, and is rounded once to 34 digits: half of 10^j is added and one
///     reciprocal division by 10^j (divRemPow10_256) gives the quotient; a zero
///     remainder is a tie (made even). An exact cancellation is +0.
///   - The addend far above the product (m = a, past exact alignment): a is scaled to
///     34 digits and p / 10^d, rounded half up the same way, is added or subtracted,
///     as in d128_add_tte's rounding path; a sum of 35 digits is rounded once more
///     from the truncated sum and whether anything below is nonzero.
///
/// A product of at most 112 bits is packed and added by d128_add_tte. Everything else
/// (specials, zeros, a product far above the addend, results that leave the format
/// or lose a digit) goes to d128_fma_rnd_ctxnull, which gives the same value there.
pub(crate) fn d128_fma_tte(x: D128, y: D128, a: D128) -> D128 {
    let (xl, xh, yl, yh) = (
        x.ubdLo64 as u64,
        d128_hi49(x) as u64,
        y.ubdLo64 as u64,
        d128_hi49(y) as u64,
    );
    let (al, ah) = (a.ubdLo64 as u64, d128_hi49(a) as u64);
    if !d128_bothFinite(x, y)
        || !d128_isFinite(a)
        || (xl | xh) == 0
        || (yl | yh) == 0
        || (al | ah) == 0
    {
        return d128_fma_rnd_ctxnull(x, y, a, Round::ROUND_TIES_TO_EVEN, None);
    }
    // The product, four words.
    let (g00, p0) = mul64(xl, yl);
    let (g01, f01) = mul64(xl, yh);
    let (g10, f10) = mul64(xh, yl);
    let (g11, f11) = mul64(xh, yh);
    let (p1, k1) = add64(g00, f01, 0);
    let (p1, k2) = add64(p1, f10, 0);
    let (p2, k1) = add64(g01, g10, k1);
    let (p2, k2) = add64(p2, f11, k2);
    let p3 = g11.wrapping_add(k1).wrapping_add(k2);
    let ep = d128_qExp(x) + d128_qExp(y);
    let ea = d128_qExp(a);
    let p_sign = (x.ubdHi64 ^ y.ubdHi64) & (1 << 49);
    let a_sign = a.ubdHi64 & (1 << 49);
    if p3 | p2 == 0 && p1 >> 48 == 0 && ep >= -6176 && ep <= 6111 {
        return d128_add_tte(D128::new(p0 as i64, (ep << 50) | p_sign | p1 as i64), a);
    }
    let dp = digitLen_u256(p0, p1, p2, p3);
    let da = digitLen_u128(al, ah);

    // The exact sum, or a scaled to 34 digits.
    let (mut s0, mut s1): (u64, u64);
    let (mut s2, mut s3) = (0u64, 0u64);
    let mut exp;
    let mut sign;
    if (ep >= ea && dp + ep - ea <= 76) || (ea > ep && da + ea - ep <= 76) {
        // Exact alignment: m * 10^G at n's exponent, then +- n.
        let (mut m0, mut m1, mut m2, mut m3, n0, n1, n2, n3, g, m_sign);
        if ep >= ea {
            (m0, m1, m2, m3, n0, n1, n2, n3, m_sign, g) =
                (p0, p1, p2, p3, al, ah, 0, 0, p_sign, ep - ea);
            exp = ea;
        } else {
            (m0, m1, m2, m3, n0, n1, n2, n3, m_sign, g) =
                (al, ah, 0, 0, p0, p1, p2, p3, a_sign, ea - ep);
            exp = ep;
        }
        let n_sign = (p_sign ^ a_sign) ^ m_sign;
        if g > 0 {
            let sc = mulPow10_256_256(m0 as i64, m1 as i64, m2 as i64, m3 as i64, g);
            (m0, m1, m2, m3) = (sc.dw0 as u64, sc.dw1 as u64, sc.dw2 as u64, sc.dw3 as u64);
        }
        sign = m_sign;
        if p_sign == a_sign {
            let (v0, c) = add64(m0, n0, 0);
            let (v1, c) = add64(m1, n1, c);
            let (v2, c) = add64(m2, n2, c);
            (s0, s1, s2, s3) = (v0, v1, v2, m3.wrapping_add(n3).wrapping_add(c));
        } else {
            let (v0, c) = sub64(m0, n0, 0);
            let (v1, c) = sub64(m1, n1, c);
            let (v2, c) = sub64(m2, n2, c);
            let (v3, c) = sub64(m3, n3, c);
            (s0, s1, s2, s3) = (v0, v1, v2, v3);
            if c != 0 {
                // n was the larger: negate, take its sign.
                let (v0, c) = sub64(0, s0, 0);
                let (v1, c) = sub64(0, s1, c);
                let (v2, c) = sub64(0, s2, c);
                let (v3, _) = sub64(0, s3, c);
                (s0, s1, s2, s3) = (v0, v1, v2, v3);
                sign = n_sign;
            }
            if s0 | s1 | s2 | s3 == 0 && exp >= -6176 && exp <= 6111 {
                return D128::new(0, exp << 50); // an exact cancellation: +0
            }
        }
        // Rounded once to 34 digits.
        let j = digitLen_u256(s0, s1, s2, s3) - 34;
        if j > 0 {
            if exp + j < -6176 {
                // The subnormal range removes more digits than the precision does.
                return d128_fma_rnd_ctxnull(x, y, a, Round::ROUND_TIES_TO_EVEN, None);
            }
            let (h0, h1, h2, h3) = pow10_4(j);
            let (h0, h1, h2, h3) = (
                (h0 >> 1) | (h1 << 63),
                (h1 >> 1) | (h2 << 63),
                (h2 >> 1) | (h3 << 63),
                h3 >> 1,
            );
            let (v0, c) = add64(s0, h0, 0);
            let (v1, c) = add64(s1, h1, c);
            let (v2, c) = add64(s2, h2, c);
            let v3 = s3.wrapping_add(h3).wrapping_add(c);
            let (q0, q1, r0, r1, r2, r3) = divRemPow10_256(v0, v1, v2, v3, j);
            (s0, s1, s2, s3) = (q0, q1, 0, 0); // the quotient is below 10^34 + 1
            if r0 | r1 | r2 | r3 == 0 {
                s0 &= !1; // a tie: the even neighbour
            }
            exp += j;
            if s1 == pow10_128_dw1(34) as u64 && s0 == pow10_128_dw0(34) as u64 {
                s0 = pow10_128_dw0(33) as u64;
                s1 = pow10_128_dw1(33) as u64;
                exp += 1;
            }
        }
    } else if ea > ep {
        // The addend far above the product: a scaled to 34 digits, p / 10^d rounded
        // half up beside it (d > 42 here, so the quotient is small; past 76, p is below
        // half a unit and only says the result is inexact).
        let m = 34 - da;
        let (t0, t1) = (pow10_128_dw0(m) as u64, pow10_128_dw1(m) as u64);
        let (h, l) = mul64(al, t0);
        s1 = h
            .wrapping_add(al.wrapping_mul(t1))
            .wrapping_add(ah.wrapping_mul(t0));
        s0 = l;
        exp = ea - m;
        let d = exp - ep;
        let (mut q0, mut q1) = (0u64, 0u64);
        let (mut rb_zero, mut rb_below_half, mut rb_half) = (false, false, false);
        if d <= 76 {
            let (h0, h1, h2, h3) = pow10_4(d);
            let (h0, h1, h2, h3) = (
                (h0 >> 1) | (h1 << 63),
                (h1 >> 1) | (h2 << 63),
                (h2 >> 1) | (h3 << 63),
                h3 >> 1,
            );
            let (t0, c) = add64(p0, h0, 0);
            let (t1, c) = add64(p1, h1, c);
            let (t2, c) = add64(p2, h2, c);
            let t3 = p3.wrapping_add(h3).wrapping_add(c);
            let (v0, v1, r0, r1, r2, r3) = divRemPow10_256(t0, t1, t2, t3, d);
            (q0, q1) = (v0, v1);
            rb_zero = r0 | r1 | r2 | r3 == 0;
            let (_, lt) = sub64(r0, h0, 0);
            let (_, lt) = sub64(r1, h1, lt);
            let (_, lt) = sub64(r2, h2, lt);
            let (_, lt) = sub64(r3, h3, lt);
            rb_below_half = lt != 0;
            rb_half = r0 == h0 && r1 == h1 && r2 == h2 && r3 == h3;
        }
        sign = a_sign; // a scaled is the larger magnitude
        if p_sign == a_sign {
            let (v0, c) = add64(s0, q0, 0);
            s0 = v0;
            s1 = s1.wrapping_add(q1).wrapping_add(c);
            let (_, bw) = sub64(s0, pow10_128_dw0(34) as u64, 0);
            let (_, bw) = sub64(s1, pow10_128_dw1(34) as u64, bw);
            if bw == 0 {
                // 35 digits: rounded once more, at exp + 1, from the truncated sum and
                // whether anything below it is nonzero.
                if d <= 76 && rb_below_half {
                    let (v0, c) = sub64(s0, 1, 0);
                    s0 = v0;
                    s1 = s1.wrapping_sub(c);
                }
                let sticky = d > 76 || !rb_half;
                let (v0, v1, u, _) = divRemPow10_recip128(s0, s1, 1);
                (s0, s1) = (v0, v1);
                if u > 5 || (u == 5 && (sticky || s0 & 1 != 0)) {
                    let (v0, c) = add64(s0, 1, 0);
                    s0 = v0;
                    s1 = s1.wrapping_add(c);
                }
                exp += 1;
            } else if rb_zero {
                s0 &= !1; // a tie: the even neighbour
            }
        } else {
            let (v0, c) = sub64(s0, q0, 0);
            s0 = v0;
            s1 = s1.wrapping_sub(q1).wrapping_sub(c);
            if rb_zero {
                let (v0, c) = add64(s0, s0 & 1, 0); // halfway: the even one
                s0 = v0;
                s1 = s1.wrapping_add(c);
            }
            let (_, bw) = sub64(pow10_128_dw0(33) as u64, s0, 0);
            let (_, bw) = sub64(pow10_128_dw1(33) as u64, s1, bw);
            if bw == 0 {
                // At most 10^33: a digit was lost to the scale.
                return d128_fma_rnd_ctxnull(x, y, a, Round::ROUND_TIES_TO_EVEN, None);
            }
        }
    } else {
        return d128_fma_rnd_ctxnull(x, y, a, Round::ROUND_TIES_TO_EVEN, None);
    }
    if s3 | s2 != 0 || exp < -6176 || exp > 6111 {
        return d128_fma_rnd_ctxnull(x, y, a, Round::ROUND_TIES_TO_EVEN, None);
    }
    let (_, bw) = sub64(s0, pow10_128_dw0(34) as u64, 0);
    let (_, bw) = sub64(s1, pow10_128_dw1(34) as u64, bw);
    if bw == 0 {
        return d128_fma_rnd_ctxnull(x, y, a, Round::ROUND_TIES_TO_EVEN, None);
    }
    D128::new(s0 as i64, (exp << 50) | sign | s1 as i64)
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
    if d128_isNaN(x) || d128_isNaN(y) || d128_isNaN(a) {
        return fmaNanOperand_ctxnull(x, y, a, ctxnull);
    }

    if d128_isInfinite(a) {
        if (d128_isZero(x) && d128_isInfinite(y)) || (d128_isInfinite(x) && d128_isZero(y)) {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::MUL_ZERO_BY_INFINITY,
                D128_QNAN0,
            );
        }
        if d128_isInfinite(x) || d128_isInfinite(y) {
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
    if (d128_isZero(x) && d128_isInfinite(y)) || (d128_isInfinite(x) && d128_isZero(y)) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::MUL_ZERO_BY_INFINITY,
            D128_QNAN0,
        );
    }
    if d128_isZero(x) || d128_isZero(y) {
        return fmaZeroProd_ctxnull(x, y, a, rounding, ctxnull);
    }
    if d128_isInfinite(x) || d128_isInfinite(y) {
        let prod_sign = d128_signFlag(x) != d128_signFlag(y);
        return fmaInfProdCtx(prod_sign, a);
    }

    // x, y both FNZ; a is FIN.
    let prod_sign = d128_signFlag(x) != d128_signFlag(y);
    let prod_q = d128_qExp(x).wrapping_add(d128_qExp(y));

    if d128_isZero(a) {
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
    let has_snan = d128_isSignaling(x) || d128_isSignaling(y) || d128_isSignaling(a);

    let picked_nan: D128 = if has_snan {
        if d128_isSignaling(x) {
            x
        } else if d128_isSignaling(y) {
            y
        } else {
            a
        }
    } else if d128_isNaN(x) {
        x
    } else if d128_isNaN(y) {
        y
    } else {
        a
    };

    let quieted = d128_quieted(picked_nan);

    if has_snan {
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::SNAN_OPERAND, quieted);
    }

    let a_is_the_only_nan = !d128_isNaN(x) && !d128_isNaN(y) && d128_isNaN(a);
    if a_is_the_only_nan
        && ((d128_isZero(x) && d128_isInfinite(y)) || (d128_isInfinite(x) && d128_isZero(y)))
    {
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

    if d128_isZero(a) {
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
    verify!("", !d128_isNaN(a) && d128_isFinite(a));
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
    if d128_isFinite(product_d128) && !d128_isZero(product_d128) {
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
