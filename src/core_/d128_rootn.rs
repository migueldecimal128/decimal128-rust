// IEEE 754-2019 §9.2 rootn(x, n) = x^(1/n) for integer n != 0. When |n| is a
// power of two, take sqrt repeatedly (then the reciprocal for n < 0): in D48
// with one final round when that is two or more steps, as single D128
// operations for n = 2 and n = +-1. Otherwise |x|^(1/n) via pow, restoring the
// sign for odd n. Correctly rounded except in the documented 1-ulp gap near 1 in
// directed modes (CrossPlatformArchitecture.md §12).
//
// n is i64 and every value of it is valid (D48RustWorkOrder.md R-9): |n| is u64,
// so n = i64::MIN gives shifts = 63, and rootnExact's exponent arithmetic
// (q*2^shifts, a*2^shifts) is i128. Swift's `<<` there drops bits silently.

use super::*;
use crate::primitive::{U128, U320};

pub(crate) fn d128_rootn_tte(x: D128, n: i64) -> D128 {
    d128_rootn_rnd_ctxnull(x, n, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_rootn_rnd(x: D128, n: i64, rnd: Round) -> D128 {
    d128_rootn_rnd_ctxnull(x, n, rnd, None)
}
pub(crate) fn d128_rootn_ctx(x: D128, n: i64, ctx: &Context) -> D128 {
    d128_rootn_rnd_ctxnull(x, n, ctx.round, Some(ctx))
}

pub(crate) fn d128_rootn_rnd_ctxnull(
    x: D128,
    n: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if n == 0 {
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::ROOTN_BAD_ARGS);
    }
    let x_sign = d128_signFlag(x);
    let n_is_odd = (n & 1) != 0;

    if d128_isFIN(x) {
        if d128_isZER(x) {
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
            return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::ROOTN_BAD_ARGS); // even root of a negative
        }
        return rootnFNZ(x, n, rounding, ctxnull);
    }
    if d128_isNAN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isINF(x));
    // x = ±∞.
    if x_sign && n_is_odd {
        return if n < 0 {
            d128_zero(true, 0)
        } else {
            D128_NEG_INFINITY
        }; // -∞, odd n
    }
    if x_sign {
        return ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::ROOTN_BAD_ARGS); // -∞, even n
    }
    if n < 0 {
        d128_zero(false, 0)
    } else {
        D128_POS_INFINITY
    } // +∞
}

fn rootnFNZ(x: D128, n: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    // |n| as an unsigned magnitude (handles n == i64::MIN without overflow).
    let n_abs = n.unsigned_abs();

    if n_abs.count_ones() == 1 {
        // |n| is a power of two: x^(1/n) = √ applied `shifts` times. Intermediate
        // roots are quiet/ties-to-even; the last honors the caller's rounding/flags.
        let shifts = n_abs.trailing_zeros() as i64;
        let steps = shifts + if n < 0 { 1 } else { 0 };
        if steps >= 2 {
            // Two or more rounding steps (sqrt sqrt..., or sqrt then 1/z): run the
            // whole chain in D48 and round once. n = 2 and n = +-1 stay single
            // D128 operations (below).
            return rootnChain_d48(x, shifts, n < 0, rounding, ctxnull);
        }
        let mut z = x;
        let mut i = 0;
        while i < shifts {
            z = if i == shifts - 1 {
                d128_sqrt_rnd_ctxnull(z, rounding, ctxnull)
            } else {
                d128_sqrt_tte(z)
            };
            i += 1;
        }
        if n < 0 {
            z = d128_divide_rnd_ctxnull(d128_fromInt64(1), z, rounding, ctxnull);
        }
        return z;
    }

    // General case: |x|^(1/n), with the sign restored for odd n.
    let abs_x = d128_abs(x);
    let n_reciprocal = d128_divide_tte(d128_fromInt64(1), d128_fromInt64(n));
    let z = d128_pow_rnd_ctxnull(
        abs_x,
        n_reciprocal,
        forMagnitude(rounding, d128_signFlag(x)),
        ctxnull,
    );
    if d128_signFlag(x) { d128_negate(z) } else { z }
}

// MARK: - D48 chain for power-of-two n

/// x^(+-1/2^shifts) for x > 0 over D48, rounded once. The boundary test gates
/// the exactness check (rootnExact); a result it doesn't decide is rounded as
/// is, and is inexact. Error bound: each sqrt halves the error so far and adds
/// 1/2 ulp (< 1 ulp in total), 1/z adds 1/2: under 1.5 units; 40 leaves wide
/// slack.
fn rootnChain_d48(
    x: D128,
    shifts: i64,
    invert: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let mut z = d48_fromD128(x, false);
    for _ in 0..shifts {
        z = d48_sqrt(z);
    }
    if invert {
        z = d48_divide(d48_fromInt32(1), z);
    }
    if d48_ambiguous(d48_u320(z), d48_qExp(z), U320::from_dw0(40)) {
        // Near a boundary. An exact root lands on a 34-digit point: check it exactly.
        let candidate = finalizeD48_ctxnull(z, Round::ROUND_TIES_TO_EVEN, None);
        if let Some(exact) = rootnExact(x, shifts, invert, candidate, rounding, ctxnull) {
            return exact;
        }
    }
    d48_forceInexact(finalizeD48_ctxnull(z, rounding, ctxnull), ctxnull)
}

/// (c, q) with c free of trailing zeros: the same value c*10^q.
fn stripTens(c_in: u128, q_in: i64) -> (u128, i64) {
    let mut c = c_in;
    let mut q = q_in;
    while (c != 0) && (c % 10 == 0) {
        c /= 10;
        q += 1;
    }
    (c, q)
}

/// c = 2^a * 5^b exactly, or None.
fn twoFive(c_in: u128) -> Option<(i64, i64)> {
    let a = c_in.trailing_zeros() as i64;
    let mut c = c_in >> a;
    let mut b = 0;
    while c % 5 == 0 {
        c /= 5;
        b += 1;
    }
    if c == 1 { Some((a, b)) } else { None }
}

/// If y = candidate is exactly x^(+-1/2^shifts), return it at the exponent
/// closest to the preferred one the D128 chain would give (sqrt: floor(Q/2) per
/// step; 1/z: -Q(z)). Exact test in integers: y^(2^s) == x, or y^(2^s)*x == 1.
///
/// y^(2^s) == x needs the power to equal x's coefficient (< 2^113), so it is
/// computed in u128 and abandoned on overflow; y^(2^s)*x = 10^k needs both
/// stripped coefficients to be 2^a*5^b, which reduces it to exponent
/// arithmetic (i128: shifts reaches 63 at n = i64::MIN).
fn rootnExact(
    x: D128,
    shifts: i64,
    invert: bool,
    candidate: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    if !d128_isFNZ(candidate) {
        return None;
    }
    let (ys_c, ys_q) = stripTens(d128_u128(candidate).0, d128_qExp(candidate));
    let (xs_c, xs_q) = stripTens(d128_u128(x).0, d128_qExp(x));
    let pow2: i128 = 1i128 << shifts;
    let q_pow = ys_q as i128 * pow2;
    if !invert {
        let mut p = ys_c;
        for _ in 0..shifts {
            p = p.checked_mul(p)?;
        }
        if (p != xs_c) || (q_pow != xs_q as i128) {
            return None;
        }
    } else {
        // y^(2^s) * x = P*c_x * 10^(qPow + q_x) must equal 1.
        let k = -(q_pow + xs_q as i128);
        if (k < 0) || (k > 231) {
            return None;
        }
        let (fy_a, fy_b) = twoFive(ys_c)?;
        let (fx_a, fx_b) = twoFive(xs_c)?;
        if ((fy_a as i128 * pow2 + fx_a as i128) != k)
            || ((fy_b as i128 * pow2 + fx_b as i128) != k)
        {
            return None;
        }
    }
    let mut preferred = d128_qExp(x);
    for _ in 0..shifts {
        preferred >>= 1; // floor(Q/2) (arithmetic shift)
    }
    if invert {
        preferred = -preferred;
    }
    Some(d48_exactWithPreferred(
        false,
        U128(ys_c),
        ys_q,
        preferred,
        rounding,
        ctxnull,
    ))
}
