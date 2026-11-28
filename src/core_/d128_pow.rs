// IEEE 754-2019 Section 9.2 pow(x, y): x raised to a decimal power. Integer exponents
// in i32 delegate to d128_pown; a larger integer y keeps x's sign iff y is odd
// (powHugeIntegerY). The finite-nonzero transcendental core computes
// x^y = exp10(y * log10(x)) entirely in the 48-digit D48 intermediate (a single final
// round), with an integer exactness test for results that are exact decimals; an exact
// result takes the GDAS preferred exponent floor(y * Q(x)), an inexact one keeps all 34
// digits (IEEE 754-2019 Section 5.2). Correctly rounded except in the documented 1-ulp
// gap for results very close to 1 in directed modes (CrossPlatformArchitecture.md
// Section 12, "Transcendental Accuracy").

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

const D128_POW_ONE: D128 = d128_fromInt64(1);

const Q_MAX: i64 = 6111;
const Q_TINY: i64 = -6176;

// MARK: - ladder

pub(crate) fn d128_pow_tte(x: D128, y: D128) -> D128 {
    d128_pow_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_pow_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    d128_pow_rnd_ctxnull(x, y, rnd, None)
}
pub(crate) fn d128_pow_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_pow_rnd_ctxnull(x, y, ctx.round, Some(ctx))
}

/// IEEE 754-2019 Section 9.2 pow(x, y): x raised to a decimal power. An integer
/// y delegates to pown (or, beyond 32 bits, to powHugeIntegerY); the
/// finite-nonzero core computes x^y = 10^(y * log10(x)) in D48 with one final
/// rounding, then applies the GDAS preferred exponent floor(y * Q(x)).
/// Correctly rounded, except within the documented 1-ulp gap
/// (CrossPlatformArchitecture.md, "Transcendental accuracy").
pub(crate) fn d128_pow_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_pow_rnd_ctxnull(x, y, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    // Integer exponent → pown. Covers y = 0 (→ 1 for any x), every integer power,
    // and zero/inf/nan bases with integer y (pown owns those classes).
    if d128_isExactIntegral(y) {
        let n = d128_toInt64TowardZero_ctxnull(y, None);
        if n > i32::MIN as i64 && n <= i32::MAX as i64 {
            return d128_pown_rnd_ctxnull(x, n, rounding, ctxnull);
        }
        return powHugeIntegerY(x, y, rounding, ctxnull);
    }

    // NaN operands (y is not an exact integer here).
    if d128_isNAN(x) || d128_isNAN(y) {
        // pow(1, qNaN) = 1 with no exception (IEEE 754-2019 §9.2).
        if d128_isFNZ(x)
            && !d128_signFlag(x)
            && d128_isQNAN(y)
            && cmpMagFnzFnz(x, D128_POW_ONE) == 0
        {
            return d128_fromInt64(1);
        }
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }

    // x, y finite or infinite; y is non-integer (y may be ∞).
    if d128_isZER(x) {
        if d128_isINF(y) {
            // pow(±0, ±∞): y > 0 → +0, y < 0 → +∞ (no divideByZero, per §9.2).
            return if d128_signFlag(y) {
                D128_POS_INFINITY
            } else {
                d128_zero(false, 0)
            };
        }
        return powZerFnz(y, ctxnull);
    }
    if d128_isINF(x) {
        if d128_isINF(y) {
            return powFnzInf(x, y);
        }
        return powInfFnz(y);
    }
    // x finite non-zero.
    if d128_isINF(y) {
        return powFnzInf(x, y);
    }
    powFnzFnz(x, y, rounding, ctxnull)
}

/// pow(x, y) for an integer y outside pown's i32 window (|y| >= 2^31): x's sign
/// survives iff y is odd (IEEE 754-2019 Section 9.2.1); +/-0 and +/-1 take pown's cohorts.
/// A finite non-zero |x| != 1 goes through powFromD48 with the result's sign; the
/// result is never an exact decimal128 (PowHugeIntegerExponentWorkOrder.md HY-3).
fn powHugeIntegerY(x: D128, y: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if d128_isNAN(x) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    let neg = d128_signFlag(x) && d128_isOddIntegral(y);
    let y_neg = d128_signFlag(y);
    if d128_isZER(x) {
        if y_neg {
            return ctxSignalDivByZero_ctxnull(ctxnull, neg); // ±∞, divideByZero
        }
        return d128_zero(neg, d128_qExp(x) * 9999); // pownZER's cohort (clamped)
    }
    if d128_isINF(x) {
        return if y_neg {
            d128_zero(neg, 0)
        } else {
            d128_infinity(neg)
        };
    }
    // |x| == 1: pown's cohort, clamp(y*Q(x), -33, 0); |y| >= 2^31 and Q(x) <= 0.
    if cmpMagFnzFnz(x, D128_POW_ONE) == 0 {
        let q = if d128_qExp(x) < 0 && !y_neg { -33 } else { 0 };
        return d128_oneWithQExp(neg, q);
    }
    powFromD48(x, y, 0, rounding, ctxnull, neg, true)
}

// MARK: - special classes (non-integer y)

// pow(+/-0, y), y finite non-integer. Sign is always positive (y can't be odd).
fn powZerFnz(y: D128, ctxnull: Option<&Context>) -> D128 {
    if d128_signFlag(y) {
        return ctxSignalDivByZero_ctxnull(ctxnull, false); // y < 0 → +∞, divideByZero
    }
    d128_zero(false, 0) // y > 0 → +0
}

// pow(+/-inf, y), y finite non-integer.
fn powInfFnz(y: D128) -> D128 {
    if d128_signFlag(y) {
        return d128_zero(false, 0); // y < 0 → +0
    }
    D128_POS_INFINITY // y > 0 → +∞
}

// pow(x, +/-inf), x finite non-zero or +/-inf.
fn powFnzInf(x: D128, y: D128) -> D128 {
    if d128_isFNZ(x) && cmpMagFnzFnz(x, D128_POW_ONE) == 0 {
        return d128_fromInt64(1); // pow(±1, ±∞) = 1
    }
    let x_less_than_one = d128_isFNZ(x) && d128_sciExp(x) < 0;
    let y_neg = d128_signFlag(y);
    if x_less_than_one != y_neg {
        d128_zero(false, 0)
    } else {
        D128_POS_INFINITY
    }
}

// MARK: - finite non-zero core

fn powFnzFnz(x: D128, y: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    // Negative base with non-integer exponent -> invalid.
    if d128_signFlag(x) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::POWER_OF_NEG_BASE_NON_INTEGER_EXPONENT,
            D128_QNAN0,
        );
    }
    // GDAS preferred exponent floor(y*Q(x)), taken by exact results only.
    let preferred = powPreferredQExp(x, y);
    powFromD48(x, y, preferred, rounding, ctxnull, false, false)
}

// MARK: - huge integer y

fn powPreferredQExp(x: D128, y: D128) -> i64 {
    let q_x = d128_qExp(x);
    if q_x == 0 {
        return 0;
    }
    if d128_sciExp(y) >= 5 {
        return if d128_signFlag(y) { Q_TINY } else { Q_MAX };
    }
    // y*Q(x) is exact in D48 (34 + 5 digits).
    let prod = d48_multiply(d48_fromD128(y, d128_signFlag(y)), d48_fromInt32(q_x));
    let floored = d48_roundToIntegralTowardNegative(prod);
    let l = d48_toLongOrMin(floored);
    l.clamp(Q_TINY, Q_MAX)
}

/// pow(x, y) = 10^u, u = y*log10(x), over D48, rounded once. The D48 bound grows
/// with |u|: log10(x)'s relative error ~E_LOG_D48 units becomes an absolute error
/// |u|*1e-44 in u, a relative error ~= 2.3*|u|*1e-44 of 10^u: < 1000*|u| units.
/// An ambiguous result goes to the exact rules (powExact, then the tiny-argument
/// rule); one they don't decide is rounded as is (the documented 1-ulp gap).
/// `sign` is the result's sign (true only for a negative base to an odd huge
/// integer y). `integerY`: y is an integer with |y| >= 2^31, so x^y is never an
/// exact decimal128 -- no exact rules, and a D48 u that lands on an integer is
/// still Inexact (PowHugeIntegerExponentWorkOrder.md HY-3).
fn powFromD48(
    x: D128,
    y: D128,
    preferred: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
    sign: bool,
    integerY: bool,
) -> D128 {
    let log10_x48 = d48_logMagnitude(d48_fromD128(x, false), true);
    let u = d48_multiply(d48_fromD128(y, d128_signFlag(y)), log10_x48);
    if integerY {
        if let Some(t) = exp10Trivial(sign, u, rounding, ctxnull) {
            return d48_forceInexact(t, ctxnull);
        }
        let s = exp10Scaled_d48(u);
        return finalizeScaled(sign, s.z, s.n, rounding, ctxnull);
    }
    // An integer u in range: x^y = 10^u exactly, at the preferred exponent
    // (pow(100, 0.5) = 10, not 1E+1). Non-integers read as i64::MIN.
    let l = d48_toLongOrMin(u);
    if (-6176..=6144).contains(&l) {
        return d48_exactWithPreferred(sign, U128(1), l, preferred, rounding, ctxnull);
    }
    if let Some(t) = exp10Trivial(sign, u, rounding, ctxnull) {
        return t;
    }
    let s = exp10Scaled_d48(u);
    let u_mag = mulPow10_320(U320::from_dw0(1000), (d48_sciExp(u) + 1).max(0));
    if ambiguousScaled(s, add_320_320x320(E_EXP_D48, u_mag)) {
        if let Some(r) = powExact(x, y, preferred, rounding, ctxnull) {
            return r;
        }
        if !d48_isZero(u) && (d48_sciExp(u) < TINY_SCI_EXP - 1) {
            return d48_forceInexact(
                d48_onePlusTiny(!d48_signFlag(u), rounding, ctxnull),
                ctxnull,
            );
        }
    }
    finalizeScaled(sign, s.z, s.n, rounding, ctxnull)
}

const POW10_34: u128 = 10_000_000_000_000_000_000_000_000_000_000_000;

/// x^y when it is exactly a decimal128 value (D48ZigPrototypeWorkOrder.md Section 6.7),
/// for x > 0 and y not an integer; nil otherwise. Write y = m/n in lowest terms
/// (n = 2^a2*5^a5 >= 2) and x = 2^A*5^B*w with w coprime to 10. x^y is a finite
/// decimal iff n | A, n | B and w = r^n; then x^y = 2^(A*m/n)*5^(B*m/n)*r^m. For
/// w > 1, r >= 3 and r^m < 10^34 bound n and m by 71, and m must be positive (a
/// negative power of r doesn't terminate). Integer operations only; the result
/// takes the exponent closest to `preferred` (pow's preferred exponent).
fn powExact(
    x: D128,
    y: D128,
    preferred: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    // y = +-cy*10^-k with cy free of trailing zeros, then reduced to m/n.
    let mut cy = d128_u128(y).0;
    let mut qy = d128_qExp(y);
    while cy % 10 == 0 {
        cy /= 10;
        qy += 1;
    }
    if qy >= 0 {
        return None; // an integer y never reaches this path
    }
    let k = -qy;
    let mut t2 = 0;
    while (t2 < k) && ((cy & 1) == 0) {
        cy >>= 1;
        t2 += 1;
    }
    let mut t5 = 0;
    while (t5 < k) && (cy % 5 == 0) {
        cy /= 5;
        t5 += 1;
    }
    let m = cy;
    let a2 = k - t2;
    let a5 = k - t5;
    // |A|, |B| < 2^14: a larger n divides them only when x = 1 (decided elsewhere).
    if (a2 > 20) || (a5 > 10) {
        return None;
    }
    let mut n: i64 = 1 << a2;
    let mut i = 0;
    while i < a5 {
        n *= 5;
        i += 1;
    }

    // x = 2^A*5^B*w.
    let mut cx = d128_u128(x).0;
    let p2 = cx.trailing_zeros() as i64;
    cx >>= p2;
    let mut p5 = 0;
    while cx % 5 == 0 {
        cx /= 5;
        p5 += 1;
    }
    let big_a = p2 + d128_qExp(x);
    let big_b = p5 + d128_qExp(x);
    if ((big_a % n) != 0) || ((big_b % n) != 0) {
        return None;
    }

    // r^m, with w = r^n checked one root at a time (each step must be exact).
    let mut rm: u128 = 1;
    if cx != 1 {
        if (n > 71) || d128_signFlag(y) || (m > 71) {
            return None;
        }
        let mut r = cx;
        i = 0;
        while i < a5 {
            r = iroot5(r)?;
            i += 1;
        }
        i = 0;
        while i < a2 {
            let sq = r.isqrt(); // exact, no floating point (R-8)
            if sq * sq != r {
                return None;
            }
            r = sq;
            i += 1;
        }
        let mut j: u128 = 0;
        while j < m {
            let (t, o) = rm.overflowing_mul(r);
            if o || (t >= POW10_34) {
                return None;
            }
            rm = t;
            j += 1;
        }
    }

    // x^y = 2^ap*5^bp*r^m = coeff*10^min(ap, bp).
    let m_s: i128 = if d128_signFlag(y) {
        -(m as i128)
    } else {
        m as i128
    };
    let ap = (big_a / n) as i128 * m_s;
    let bp = (big_b / n) as i128 * m_s;
    let dd = ap - bp;
    if (dd > 112) || (dd < -48) {
        return None; // 2^dd or 5^-dd alone is over 34 digits
    }
    let e = ap.min(bp);
    if (e < -6176 - 40) || (e > 6144 + 40) {
        return None; // fully out of range: the D48 path decides
    }
    let mut f: u128 = 1;
    if dd >= 0 {
        f <<= dd as u32;
    } else {
        i = 0;
        while i < (-dd) as i64 {
            f *= 5;
            i += 1;
        }
    }
    let (coeff, o) = rm.overflowing_mul(f);
    if o || (coeff >= POW10_34) {
        return None;
    }
    Some(d48_exactWithPreferred(
        false,
        U128(coeff),
        e as i64,
        preferred,
        rounding,
        ctxnull,
    ))
}

/// The exact integer fifth root of v, or None: binary search over r < 7*10^6
/// (r^5 < 10^34), so no floating point and at most 23 steps.
fn iroot5(v: u128) -> Option<u128> {
    if v >= POW10_34 {
        return None;
    }
    let mut lo: u128 = 0;
    let mut hi: u128 = 7_000_000;
    while lo < hi {
        let mid = (lo + hi + 1) >> 1;
        if mid * mid * mid * mid * mid <= v {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo * lo * lo * lo * lo == v {
        Some(lo)
    } else {
        None
    }
}

// MARK: - integrality predicates

/// True iff x is an exact integer (a finite value with no fractional part).
pub(crate) fn d128_isExactIntegral(x: D128) -> bool {
    if !d128_isFIN(x) {
        return false;
    }
    if d128_isZER(x) {
        return true;
    }
    let q = d128_qExp(x);
    if q >= 0 {
        return true;
    }
    let drop = -q;
    let digit_len = d128_digitLen(x);
    if drop >= digit_len {
        return false; // |x| < 1, nonzero
    }
    let qr = div_128_pow10_q128res(d128_u128(x), drop);
    qr.residue == RESIDUE_EXACT
}

/// True iff x is an odd integer. The caller guarantees x is an exact integer.
pub(crate) fn d128_isOddIntegral(x: D128) -> bool {
    let q = d128_qExp(x);
    if q > 0 {
        return false; // a multiple of 10
    }
    let c = d128_u128(x);
    if q == 0 {
        return (c.dw0() & 1) != 0;
    }
    let qr = div_128_pow10_q128res(c, -q);
    (qr.quotDw0 & 1) != 0
}
