// IEEE 754-2019 §9.2 pow(x, y): x raised to a decimal power. Integer exponents
// delegate to d128_pown; the finite-nonzero transcendental core computes
// x^y = exp10(y * log10(x)) entirely in the 48-digit D48 intermediate (a single
// final round), with an integer exactness test for results that are exact
// decimals, then applies the GDAS preferred exponent floor(y*Q(x)). Correctly
// rounded except in the documented 1-ulp gap for results very close to 1 in
// directed modes (CrossPlatformArchitecture.md §12).

use super::*;
use crate::primitive::*;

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

pub(crate) fn d128_pow_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Integer exponent → pown. Covers y = 0 (→ 1 for any x), every integer power,
    // and zero/inf/nan bases with integer y (pown owns those classes).
    if d128_isExactIntegral(y) {
        let n = d128_toInt64TowardZero_ctxnull(y, None);
        if n > i32::MIN as i64 && n <= i32::MAX as i64 {
            return d128_pown_rnd_ctxnull(x, n, rounding, ctxnull);
        }
        // |y| too large for pown: only a magnitude-1 base stays finite.
        if d128_isFNZ(x) && cmpMagFnzFnz(x, d128_fromInt64(1)) == 0 {
            let neg = d128_signFlag(x) && d128_isOddIntegral(y);
            return if neg {
                d128_fromInt64(-1)
            } else {
                d128_fromInt64(1)
            };
        }
        // else fall through: a huge integer y overflows/underflows in the matrix.
    }

    // NaN operands (y is not an exact integer here).
    if d128_isNAN(x) || d128_isNAN(y) {
        // pow(1, qNaN) = 1 with no exception (IEEE 754-2019 §9.2).
        if d128_isFNZ(x)
            && !d128_signFlag(x)
            && d128_isQNAN(y)
            && cmpMagFnzFnz(x, d128_fromInt64(1)) == 0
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

// MARK: - special classes (non-integer y)

// pow(±0, y), y finite non-integer. Sign is always positive (y can't be odd).
fn powZerFnz(y: D128, ctxnull: Option<&Context>) -> D128 {
    if d128_signFlag(y) {
        return ctxSignalDivByZero_ctxnull(ctxnull, false); // y < 0 → +∞, divideByZero
    }
    d128_zero(false, 0) // y > 0 → +0
}

// pow(±∞, y), y finite non-integer.
fn powInfFnz(y: D128) -> D128 {
    if d128_signFlag(y) {
        return d128_zero(false, 0); // y < 0 → +0
    }
    D128_POS_INFINITY // y > 0 → +∞
}

// pow(x, ±∞), x finite non-zero or ±∞.
fn powFnzInf(x: D128, y: D128) -> D128 {
    if d128_isFNZ(x) && cmpMagFnzFnz(x, d128_fromInt64(1)) == 0 {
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
        );
    }
    // GDAS preferred exponent floor(y*Q(x)) (applied to a finite-nonzero result).
    let preferred = powPreferredQExp(x, y);
    let result = powFromD48(x, y, preferred, rounding, ctxnull);
    if d128_isFNZ(result) {
        return applyPreferredScale(result, preferred);
    }
    result
}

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
/// with |u|: log10(x)'s relative error becomes an absolute error |u|*1e-44 in u,
/// a relative error ~2.3*|u|*1e-44 of 10^u: < 1000*|u| units. An ambiguous
/// result goes to the exact rules (powExact, then the tiny-argument rule); one
/// they don't decide is rounded as is (the documented 1-ulp gap).
fn powFromD48(
    x: D128,
    y: D128,
    preferred: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let log10_x48 = d48_logMagnitude(d48_fromD128(x, false), true);
    let u = d48_multiply(d48_fromD128(y, d128_signFlag(y)), log10_x48);
    if let Some(t) = exp10Trivial(false, u, rounding, ctxnull) {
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
    finalizeScaled(false, s.z, s.n, rounding, ctxnull)
}

const POW10_34: u128 = 10_000_000_000_000_000_000_000_000_000_000_000;

/// x^y when it is exactly a decimal128 value (D48ZigPrototypeWorkOrder.md §6.7),
/// for x > 0 and y not an integer; None otherwise. Write y = m/n in lowest terms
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
    for _ in 0..a5 {
        n *= 5;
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
        for _ in 0..a5 {
            r = iroot5(r)?;
        }
        for _ in 0..a2 {
            let sq = r.isqrt(); // exact, no floating point (R-8)
            if sq * sq != r {
                return None;
            }
            r = sq;
        }
        let mut j: u128 = 0;
        while j < m {
            match rm.checked_mul(r) {
                Some(t) if t < POW10_34 => rm = t,
                _ => return None,
            }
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
        for _ in 0..(-dd) {
            f *= 5;
        }
    }
    match rm.checked_mul(f) {
        Some(coeff) if coeff < POW10_34 => Some(d48_exactWithPreferred(
            false,
            U128(coeff),
            e as i64,
            preferred,
            rounding,
            ctxnull,
        )),
        _ => None,
    }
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

// Re-express a finite-nonzero result with quantum exponent `preferredQExp` when
// the cohort allows — pad trailing zeros (precision headroom) or strip them. A
// no-op on a full-precision inexact result. Value-preserving, raises no flags.
fn applyPreferredScale(x: D128, preferredQExp: i64) -> D128 {
    let x_q = d128_qExp(x);
    let q_delta = x_q - preferredQExp;
    if q_delta == 0 {
        return x;
    }
    if q_delta > 0 {
        let digit_len = d128_digitLen(x);
        let headroom = (34 - digit_len).min(x_q - Q_TINY);
        if q_delta <= headroom {
            let c = d128_u128(x);
            let scaled = mulPow10_128_128(c.dw0(), c.dw1(), q_delta);
            return decimalFNZ_64x64(d128_signFlag(x), x_q - q_delta, scaled.dw0(), scaled.dw1());
        }
        return x;
    }
    // q_delta < 0: raise the exponent toward preferred by stripping trailing zeros.
    d128_stripTrailingZeros(x, -q_delta)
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
