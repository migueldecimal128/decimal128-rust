// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754 multiply and square. `d128_multiply_rnd_ctxnull` is the general body; the
// `_rnd` and `_ctx` forms are thin specializations of it (rounding/ctx folded in). The
// bare `_tte` multiply has its own compact entry and one-frame wide path
// (d128_multiply_slow_tte); `d128_square_tte` is the general body at ties to even. Fast/slow split (as in add): the fast entry carries the cheap 64x64
// compact-product guard inline and tail-calls the slow entry
// `d128_multiply_slow_rnd_ctxnull` for every other case. The slow entry does the full
// 128x128->256 product (with its own fits-in-112 early-out before finalize), plus the
// FNZ and non-finite cases. Square's fast entry carries an x^2-specialized guard and
// tail-calls the same slow entry.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

/// The ties-to-even multiply without a context. The compact product (both
/// coefficients one word, the 64x64 product below 2^112, the exponent sum in
/// [-4096, 4095]) is three tests folded into one, without a branch, with the sign
/// XORed in place; everything else goes to d128_multiply_slow_tte. Go writes both
/// into one frame; Rust keeps the compact product inline in the caller, as its other
/// fast entries do (GoUbdKernelGapWorkOrder.md L1, C's measurement).
#[inline(always)]
pub(crate) fn d128_multiply_tte(x: D128, y: D128) -> D128 {
    let prod = mul_128_64x64(x.ubdLo64, y.ubdLo64);
    let prod_q_exp = d128_qExp(x) + d128_qExp(y);
    if ((((x.ubdHi64 | y.ubdHi64) as u64) << 15)
        | ((prod.dw1() as u64) >> 48)
        | (((prod_q_exp + 4096) as u64) >> 13))
        == 0
    {
        // The sign is the XOR of the operands' sign bits (bit 49), taken in place.
        return D128::new(
            prod.dw0(),
            (prod_q_exp << 50) | ((x.ubdHi64 ^ y.ubdHi64) & (1 << 49)) | prod.dw1(),
        );
    }
    d128_multiply_slow_tte(x, y)
}

/// d128_multiply_slow_tte is the ties-to-even multiply without a context past the
/// compact product (d128_multiply_tte), in one frame: the 128x128 product and its
/// rounding. The general rounding (finalize_256_ctxnull: a digit count, a reciprocal
/// division that classifies the discarded digits as a residue, then roundAndPack)
/// serves every rounding mode and the context flags; ties to even without a context
/// needs neither. Half of the divisor is added first, so the rounded quotient is the
/// truncated one, and a tie is exactly a zero remainder, whose quotient is made even.
/// Anything that is not a plain finite result in range (a special operand, an
/// exponent that overflows or reaches the subnormal range) goes to
/// d128_multiply_slow_rnd_ctxnull, which gives the same value there and handles those.
/// GoUbdKernelGapWorkOrder.md L1.
#[inline(never)]
pub(crate) fn d128_multiply_slow_tte(x: D128, y: D128) -> D128 {
    if !d128_bothFinite(x, y) {
        return d128_multiply_slow_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None);
    }
    let sign_bit = (x.ubdHi64 ^ y.ubdHi64) & (1 << 49); // the product's sign, at bit 49
    let q_exp = d128_qExp(x) + d128_qExp(y); // the product's exponent

    // The product, four words.
    let (x0, x1) = (x.ubdLo64 as u64, d128_hi49(x) as u64);
    let (y0, y1) = (y.ubdLo64 as u64, d128_hi49(y) as u64);
    let (g00, p0) = mul64(x0, y0);
    let (g01, f01) = mul64(x0, y1);
    let (g10, f10) = mul64(x1, y0);
    let (g11, f11) = mul64(x1, y1);
    let (p1, k1) = add64(g00, f01, 0);
    let (p1, k2) = add64(p1, f10, 0);
    let (p2, k1) = add64(g01, g10, k1);
    let (p2, k2) = add64(p2, f11, k2);
    let p3 = g11.wrapping_add(k1).wrapping_add(k2);

    // The digits of p, by the bit length and a borrow compare.
    let j = digitLen_u256(p0, p1, p2, p3) - 34;
    if j <= 0 {
        // Fewer than 35 digits: exact.
        if q_exp < -6176 || q_exp > 6111 {
            return d128_multiply_slow_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None);
        }
        return D128::new(p0 as i64, (q_exp << 50) | sign_bit | p1 as i64);
    }
    if q_exp + j < -6176 {
        // The subnormal range removes more digits than the precision does.
        return d128_multiply_slow_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None);
    }

    // Biased by half of d = 10^j.
    let (d0, d1) = (pow10_128_dw0(j) as u64, pow10_128_dw1(j) as u64);
    let (p0, c) = add64(p0, (d0 >> 1) | (d1 << 63), 0);
    let (p1, c) = add64(p1, d1 >> 1, c);
    let (p2, c) = add64(p2, 0, c);
    let p3 = p3.wrapping_add(c);

    // a = floor(p / 2^s), below 2^127.
    let s = recip10_128_s(j & 63) as u32;
    let (u0, u1, u2) = if s >= 64 { (p1, p2, p3) } else { (p0, p1, p2) };
    let sh = s & 63;
    let a0 = (u0 >> sh) | shl64(u1, 64 - sh);
    let a1 = (u1 >> sh) | shl64(u2, 64 - sh);

    // qe = floor(a * m / 2^128).
    let m0 = recip10_128_m((j << 1) & 127);
    let m1 = recip10_128_m(((j << 1) | 1) & 127);
    let (h00, _) = mul64(a0, m0);
    let (h01, l01) = mul64(a0, m1);
    let (h10, l10) = mul64(a1, m0);
    let (h11, l11) = mul64(a1, m1);
    let (mid, c1) = add64(h00, l01, 0);
    let (_, c2) = add64(mid, l10, 0);
    let (q0, c1) = add64(h01, h10, c1);
    let (q0, c2) = add64(q0, l11, c2);
    let q1 = h11.wrapping_add(c1).wrapping_add(c2);

    // r = p - qe * d, exact in 128 bits; one correction when r >= d.
    let (rh, rl) = mul64(q0, d0);
    let rh = rh
        .wrapping_add(q0.wrapping_mul(d1))
        .wrapping_add(q1.wrapping_mul(d0));
    let (rl, c) = sub64(p0, rl, 0);
    let (rh, _) = sub64(p1, rh, c);
    let (_, lt) = sub64(rl, d0, 0);
    let (_, lt) = sub64(rh, d1, lt);
    let ge = lt ^ 1; // 1 when r >= d
    let (mut q0, c) = add64(q0, ge, 0);
    let mut q1 = q1.wrapping_add(c);
    let (rl, c) = sub64(rl, d0 & ge.wrapping_neg(), 0);
    let (rh, _) = sub64(rh, d1 & ge.wrapping_neg(), c);
    if (rl | rh) == 0 {
        q0 &= !1; // a tie: the even neighbour
    }

    let mut exp = q_exp + j;
    if q0 == pow10_128_dw0(34) as u64 && q1 == pow10_128_dw1(34) as u64 {
        // Rounded up to 10^34: one digit too many.
        q0 = pow10_128_dw0(33) as u64;
        q1 = pow10_128_dw1(33) as u64;
        exp += 1;
    }
    if exp > 6111 {
        return d128_multiply_slow_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None);
    }
    D128::new(q0 as i64, (exp << 50) | sign_bit | q1 as i64)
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
    if rounding == Round::ROUND_TIES_TO_EVEN && ctxnull.is_none() {
        // A caller whose rounding direction is a variable: ties to even without a
        // context takes d128_multiply_tte's wide product. The test above takes every
        // product d128_multiply_tte's own test does, so it need not be repeated.
        return d128_multiply_slow_tte(x, y);
    }
    if rounding == Round::ROUND_05_UP {
        // Checked here, not in the slow entry, so that entry stays as it was.
        return d128_multiply05Up_ctxnull(x, y, ctxnull);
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
    if d128_bothFinite(x, y) {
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
    if d128_isNaN(x) || d128_isNaN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    verify!("", d128_isInfinite(x) || d128_isInfinite(y));
    if (d128_isInfinite(x) && d128_isZero(y)) || (d128_isInfinite(y) && d128_isZero(x)) {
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
    if rounding == Round::ROUND_05_UP {
        // Checked here, not in the slow entry, so that entry stays as it was.
        return d128_multiply05Up_ctxnull(x, x, ctxnull);
    }
    d128_multiply_slow_rnd_ctxnull(x, x, rounding, ctxnull)
}

/// The round-05up route for multiply (round05_up.rs): toward zero, then fix the last
/// digit.
#[inline(never)]
pub(crate) fn d128_multiply05Up_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
    let t = d128_multiply_slow_rnd_ctxnull(x, y, Round::ROUND_TOWARD_ZERO, Some(&tz));
    round05Up_finish_ctxnull(t, &tz, ctxnull)
}
