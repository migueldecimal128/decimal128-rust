// IEEE 754 divide, divideInteger, and remainderTrunc / remainderNear.
// `d128_divide_rnd_ctxnull` is the general divide body; the `_tte`, `_rnd` and `_ctx`
// forms fold in rounding/context. divideInteger and the remainders never round: the
// result is exact or NaN.

use super::*;
use crate::primitive::*;

pub(crate) fn d128_divide_tte(x: D128, y: D128) -> D128 {
    d128_divide_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_divide_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    d128_divide_rnd_ctxnull(x, y, rnd, None)
}
pub(crate) fn d128_divide_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_divide_rnd_ctxnull(x, y, ctx.round, Some(ctx))
}

// MARK: - divideInteger
//
// divideInteger never rounds — `trunc(x/y)` is exact (or NaN/Inf), so there is
// no `_rnd`/`_tte` rung. `_ctxnull` is the general body; `_ctx`/bare forward.

/// divideInteger never rounds -- `trunc(x/y)` is exact (or NaN/Inf), so there
/// is no `_rnd`/`_tte` rung. `_ctxnull` is the general body; `_ctx` forwards
/// with a flag sink, and the bare form forwards with none. Mirrors remainder.
pub(crate) fn d128_divideInteger(x: D128, y: D128) -> D128 {
    d128_divideInteger_ctxnull(x, y, None)
}
pub(crate) fn d128_divideInteger_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_divideInteger_ctxnull(x, y, Some(ctx))
}

pub(crate) fn d128_divide_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let result_sign = d128_signFlag(x) != d128_signFlag(y);
    if bothFinite(x, y) {
        if d128_isNotZER(x) && d128_isNotZER(y) {
            return divFnzFnz_rnd_ctx(x, y, result_sign, rounding, ctxnull);
        }
        if d128_isZER(x) && d128_isZER(y) {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::DIV_ZERO_BY_ZERO,
                D128_QNAN0,
            );
        }
        if d128_isZER(x) {
            return d128_zero(result_sign, d128_qExp(x) - d128_qExp(y));
        }
        return ctxSignalDivByZero_ctxnull(ctxnull, result_sign);
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    verify!("", d128_isINF(x) || d128_isINF(y));
    if d128_isINF(x) && d128_isINF(y) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_INF_BY_INF,
            D128_QNAN0,
        );
    }
    if d128_isINF(y) {
        return d128_zero(result_sign, -6176);
    }
    d128_infinity(result_sign)
}

// MARK: - Remainder
//
// Remainder never rounds — its result is exact (|r| < |y|) or NaN. `_ctxnull`
// is the general body; `_ctx`/bare forward. Both forms build on the truncated
// remainder helper, which also reports the trunc-quotient parity for the
// tiesToEven choice in remainderNear.

pub(crate) fn d128_remainderTrunc(x: D128, y: D128) -> D128 {
    d128_remainderTrunc_ctxnull(x, y, None)
}
pub(crate) fn d128_remainderTrunc_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_remainderTrunc_ctxnull(x, y, Some(ctx))
}

pub(crate) fn d128_remainderTrunc_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if bothFinite(x, y) {
        if d128_isNotZER(x) && d128_isNotZER(y) {
            return remainderTruncFnzFnz(x, y);
        }
        if d128_isZER(x) && d128_isNotZER(y) {
            return d128_zero(d128_signFlag(x), d128_qExp(x).min(d128_qExp(y)));
        }
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_BY_ZERO_IN_REMAINDER_OP,
            D128_QNAN0,
        );
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    if d128_isINF(x) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::INF_NUMERATOR_IN_REMAINDER_OP,
            D128_QNAN0,
        );
    }
    // x is FIN, y is INF: remainder is x.
    x
}

pub(crate) fn d128_remainderNear(x: D128, y: D128) -> D128 {
    d128_remainderNear_ctxnull(x, y, None)
}
pub(crate) fn d128_remainderNear_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_remainderNear_ctxnull(x, y, Some(ctx))
}

pub(crate) fn d128_remainderNear_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if bothFinite(x, y) {
        if d128_isNotZER(x) && d128_isNotZER(y) {
            return remainderNearFnzFnz(x, y);
        }
        if d128_isZER(x) && d128_isNotZER(y) {
            return d128_zero(d128_signFlag(x), d128_qExp(x).min(d128_qExp(y)));
        }
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_BY_ZERO_IN_REMAINDER_OP,
            D128_QNAN0,
        );
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    if d128_isINF(x) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::INF_NUMERATOR_IN_REMAINDER_OP,
            D128_QNAN0,
        );
    }
    x
}

pub(crate) fn d128_divideInteger_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if bothFinite(x, y) {
        if d128_isNotZER(x) && d128_isNotZER(y) {
            return divIntFnzFnz_rnd_ctx(x, y, ctxnull);
        }
        let result_sign = d128_signFlag(x) != d128_signFlag(y);
        if d128_isZER(x) && d128_isZER(y) {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::DIV_ZERO_BY_ZERO,
                D128_QNAN0,
            );
        }
        if d128_isZER(x) {
            // 0 / y -> 0 (qExp = 0, the canonical integer form).
            return d128_zero(result_sign, 0);
        }
        // x is FNZ, y is ZER -> signed infinity.
        return ctxSignalDivByZero_ctxnull(ctxnull, result_sign);
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    let result_sign = d128_signFlag(x) != d128_signFlag(y);
    verify!("", d128_isINF(x) || d128_isINF(y));
    if d128_isINF(x) && d128_isINF(y) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_INF_BY_INF,
            D128_QNAN0,
        );
    }
    if d128_isINF(x) {
        return d128_infinity(result_sign);
    }
    // y is INF, x finite -> 0.
    d128_zero(result_sign, 0)
}

fn divFnzFnz_rnd_ctx(
    x: D128,
    y: D128,
    resultSign: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Power-of-ten divisor fast path (PT). When y is a power of ten,
    // x / y = Cx * 10^(qExp(x) - qExp(y) - m) is exact and coefficient-preserving
    // (m = digitLen(y) - 1), so skip the dividend scale + 256/128 divide and reuse
    // the exact trailing-zero strip + finalize. "Divisor coefficient is a power of ten"
    // is cohort-invariant, so one dword compare detects every representation of y.
    let m = d128_digitLen(y) - 1;
    let y_coeff = d128_u128(y);
    let q_preferred = d128_qExp(x) - d128_qExp(y);
    if y_coeff.dw0() == pow10_128_dw0(m) && y_coeff.dw1() == pow10_128_dw1(m) {
        return divPow10Divisor_rnd_ctx(x, resultSign, q_preferred, m, rounding, ctxnull);
    }

    // CD-width divisor (digitLen(y) <= 4, so m <= 3). Two sub-paths:
    //   (a) integer-exact: x_coeff / y_coeff has remainder 0, so qI already sits at the preferred
    //       exponent as the canonical cohort member -- return it directly, no scale and
    //       no trailing-zero strip. This is the ET band: one 128/64 divide.
    //   (b) inexact: the scaled dividend is exactly 34 + digitLen(y) <= 38 digits, so it
    //       fits 128 bits, and the divisor fits 64 bits -- the whole correctly-rounded
    //       result is a single 128/64 on the scaled numerator. This is the WD/XD
    //       scaled-numerator path (below) narrowed to 128-bit width; it stays 128 bits
    //       throughout rather than widening the dividend to 256 for a full-width divide.
    if m <= 3 {
        let x_coeff = d128_u128(x);
        let qint = divRem_q128r64_128x64(x_coeff.dw0(), x_coeff.dw1(), y_coeff.dw0());
        if qint.remDw0 == 0 && !isZero_bool_128(qint.quotDw0, qint.quotDw1) {
            return finalize_128_ctxnull(
                resultSign,
                q_preferred,
                fromLoHi_128_64x64(qint.quotDw0, qint.quotDw1),
                RESIDUE_EXACT,
                rounding,
                ctxnull,
            );
        }
        let digit_len_delta_cd = d128_digitLen(x) - (m + 1);
        let numerator_scale_cd = 34 - digit_len_delta_cd;
        verify!("", numerator_scale_cd > 0);
        let scaled_num_cd = mulPow10_128_128(x.ubdLo64, d128_hi49(x), numerator_scale_cd);
        let qr = divRem_q128r64_128x64(scaled_num_cd.dw0(), scaled_num_cd.dw1(), y_coeff.dw0());
        let residue_cd = residueFromRemainderDivisor_64(qr.remDw0, y_coeff.dw0());
        let mut q_z_cd = q_preferred - numerator_scale_cd;
        let mut coefficient_cd = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
        if residue_cd == RESIDUE_EXACT && q_z_cd < q_preferred {
            let ss = strip_s128sc_128(
                coefficient_cd.dw0(),
                coefficient_cd.dw1(),
                q_preferred - q_z_cd,
            );
            coefficient_cd = ss.stripped128();
            q_z_cd += ss.stripCount;
        }
        return finalize_128_ctxnull(
            resultSign,
            q_z_cd,
            coefficient_cd,
            residue_cd,
            rounding,
            ctxnull,
        );
    }

    let digit_len_delta = d128_digitLen(x) - (m + 1);
    let numerator_scale = 34 - digit_len_delta;
    verify!("", numerator_scale > 0);

    let scaled_numerator = mulPow10_256_128(x.ubdLo64, d128_hi49(x), numerator_scale);
    let qr = u256DivResidue_128(scaled_numerator, y_coeff);
    let quot = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
    let residue = qr.residue;

    let mut q_z = q_preferred - numerator_scale;
    let mut coefficient = quot;

    if residue == RESIDUE_EXACT && q_z < q_preferred {
        let ss = strip_s128sc_128(coefficient.dw0(), coefficient.dw1(), q_preferred - q_z);
        coefficient = ss.stripped128();
        q_z += ss.stripCount;
    }

    finalize_128_ctxnull(resultSign, q_z, coefficient, residue, rounding, ctxnull)
}

// PT fast path: divide by a power of ten (value 10^(m + qExp(y))).
// The result is exact and keeps the dividend's coefficient: `Cx * 10^(qPreferred - m)`,
// where `qPreferred = qExp(x) - qExp(y)`. As in the general exact case, the natural
// exponent sits `m` below the preferred exponent, so strip up to `m` trailing zeros
// from `Cx` back toward it (no-op when `Cx` has none), then let `finalize` apply the
// usual range/clamp/subnormal handling. Never rounds.
fn divPow10Divisor_rnd_ctx(
    x: D128,
    resultSign: bool,
    qPreferred: i64,
    m: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let mut q_z = qPreferred - m;
    let mut coefficient = d128_u128(x);
    if m > 0 {
        let ss = strip_s128sc_128(coefficient.dw0(), coefficient.dw1(), m);
        coefficient = ss.stripped128();
        q_z += ss.stripCount;
    }
    finalize_128_ctxnull(
        resultSign,
        q_z,
        coefficient,
        RESIDUE_EXACT,
        rounding,
        ctxnull,
    )
}

fn divIntFnzFnz_rnd_ctx(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    let q1 = d128_divide_rnd_ctxnull(x, y, Round::ROUND_TOWARD_ZERO, None); // quiet
    verify!("", d128_isFIN(q1)); // FNZ/FNZ towardZero is never non-finite

    // Round to integral toward zero: drop the fractional part, qExp >= 0.
    let q2 = d128_roundToIntegralTowardZeroSignalInexact_ctxnull(q1, None);
    verify!("", d128_isFIN(q2));
    let q2_q = d128_qExp(q2);
    verify!("", q2_q >= 0);

    // Normalize toward qExp = 0 using precision headroom.
    if q2_q == 0 {
        return q2;
    }
    if d128_isZER(q2) {
        return d128_zero(d128_signFlag(q2), 0);
    }
    let z_q = q2_q;
    let digit_len = d128_digitLen(q2);
    let headroom = 34 - digit_len;
    if headroom < z_q {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_INT_OVERFLOWS_COEFFICIENT,
            D128_QNAN0,
        );
    }
    decimalFNZ_128(
        d128_signFlag(q2),
        0,
        mulPow10_128_128(q2.ubdLo64, d128_hi49(q2), z_q),
    )
}

// RemainderExactWorkOrder.md §2. Both remainders are exact for every finite
// non-zero x and y, however large the quotient x/y (IEEE 754-2019 §5.3.1).
// Everything happens on coefficients at the common exponent
// e = min(qExp(x), qExp(y)):
//
//   X = |x|'s coefficient at e,  h = |y|'s coefficient at e,  r2 = X mod 2h
//
// r2 gives both the truncated remainder (r2 or r2 - h) and the parity of the
// truncated quotient (odd iff r2 >= h), which remainderNear needs for ties.
// When qExp(x) > qExp(y), X = x_coeff * 10^k is never formed: r2 = x_coeff * (10^k mod 2h)
// mod 2h. No quotient is ever formed, and the result's coefficient is below h
// (or below x_coeff when qExp(x) < qExp(y)), so it always fits 34 digits at e.
// Signs are applied last: the result takes the sign of x, or its negation
// when remainderNear rounds the quotient away from zero.

/// Whether qExp(x) < qExp(y) and the digit lengths alone show |y| > 2|x|:
/// both quotients are 0 and both remainders are x itself.
fn remQuotientIsZero(x: D128, y: D128) -> bool {
    let d = d128_qExp(y) - d128_qExp(x);
    (d > 0) && (d128_digitLen(y) + d > d128_digitLen(x) + 1)
}

/// h: |y|'s coefficient at e = min(qExp(x), qExp(y)). Below 10^35 once
/// `remQuotientIsZero` has been ruled out.
fn remDivisorAtMinExp(x: D128, y: D128) -> U128 {
    let d = d128_qExp(y) - d128_qExp(x);
    if d <= 0 {
        return d128_u128(y);
    }
    verify!("", d <= 34);
    mulPow10_128_128(y.ubdLo64, d128_hi49(y), d)
}

/// a mod m.
fn remMod(a: U128, m: U128) -> U128 {
    let qr = u256DivRem_128(U256::new(a.dw0(), a.dw1(), 0, 0), m);
    fromLoHi_128_64x64(qr.remDw0, qr.remDw1)
}

/// (a * b) mod m. The caller guarantees a * b / m < 2^128 (the
/// `u256DivRem_128` contract): here always a < 2^128 and b < m, or a, b < m.
fn remMulMod(a: U128, b: U128, m: U128) -> U128 {
    let p = mul_256_128x128(a.dw0(), a.dw1(), b.dw0(), b.dw1());
    let qr = u256DivRem_128(p, m);
    fromLoHi_128_64x64(qr.remDw0, qr.remDw1)
}

/// 10^k mod m, k in 1...12287, m >= 2. k <= 38 reads the table; larger k
/// runs left-to-right over 5-bit windows of k: acc <- acc^32 * 10^w mod m.
/// Each squaring has acc < m, and each window multiply has 10^w < 2^103, so
/// every quotient stays below 2^128.
fn remPow10Mod(k: i64, m: U128) -> U128 {
    if k <= 38 {
        return remMod(pow10U128(k), m);
    }
    let mut shift = 0;
    while (k >> shift) > 31 {
        shift += 5;
    }
    let mut acc = remMod(pow10U128(k >> shift), m);
    while shift > 0 {
        shift -= 5;
        let mut i = 0;
        while i < 5 {
            acc = remMulMod(acc, acc, m);
            i += 1;
        }
        let w = (k >> shift) & 31;
        if w != 0 {
            acc = remMulMod(pow10U128(w), acc, m);
        }
    }
    acc
}

/// r2 = X mod 2h, X = |x|'s coefficient at e = min(qExp(x), qExp(y)).
fn remCoeffMod2H(x: D128, y: D128, h: U128) -> U128 {
    let m = shl_128_128(h.dw0(), h.dw1(), 1);
    let k = d128_qExp(x) - d128_qExp(y);
    if k <= 0 {
        return remMod(d128_u128(x), m);
    }
    remMulMod(d128_u128(x), remPow10Mod(k, m), m)
}

/// The finite result sign * r * 10^e; a zero r gives a zero of that sign.
fn remResult(sign: bool, e: i64, r: U128) -> D128 {
    if isZero_bool_128(r.dw0(), r.dw1()) {
        return d128_zero(sign, e);
    }
    decimalFNZ_128(sign, e, r)
}

/// x - trunc(x/y) * y, exact.
fn remainderTruncFnzFnz(x: D128, y: D128) -> D128 {
    if remQuotientIsZero(x, y) {
        return x;
    }
    let h = remDivisorAtMinExp(x, y);
    let r2 = remCoeffMod2H(x, y, h);
    let e = d128_qExp(x).min(d128_qExp(y));
    if cmp_int_128x128(r2.dw0(), r2.dw1(), h.dw0(), h.dw1()) >= 0 {
        return remResult(
            d128_signFlag(x),
            e,
            sub_128_128x128(r2.dw0(), r2.dw1(), h.dw0(), h.dw1()),
        );
    }
    remResult(d128_signFlag(x), e, r2)
}

/// x - n * y, n = x/y rounded to the nearest integer, ties to even; exact.
fn remainderNearFnzFnz(x: D128, y: D128) -> D128 {
    if remQuotientIsZero(x, y) {
        return x;
    }
    let h = remDivisorAtMinExp(x, y);
    let r2 = remCoeffMod2H(x, y, h);
    let e = d128_qExp(x).min(d128_qExp(y));
    let trunc_is_odd = cmp_int_128x128(r2.dw0(), r2.dw1(), h.dw0(), h.dw1()) >= 0;
    let r = if trunc_is_odd {
        sub_128_128x128(r2.dw0(), r2.dw1(), h.dw0(), h.dw1())
    } else {
        r2
    };
    // Round the quotient away from zero when r > h/2, or r == h/2 and the
    // truncated quotient is odd: the remainder becomes -(h - r), 0 < h - r < h.
    let two_r = shl_128_128(r.dw0(), r.dw1(), 1);
    let cmp = cmp_int_128x128(two_r.dw0(), two_r.dw1(), h.dw0(), h.dw1());
    if (cmp > 0) || ((cmp == 0) && trunc_is_odd) {
        return decimalFNZ_128(
            !d128_signFlag(x),
            e,
            sub_128_128x128(h.dw0(), h.dw1(), r.dw0(), r.dw1()),
        );
    }
    remResult(d128_signFlag(x), e, r)
}
