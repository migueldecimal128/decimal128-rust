// IEEE 754-2019 Section 9.2 rootn(x, n) = x^(1/n) for integer n != 0. When |n| is a
// power of two, take sqrt repeatedly (then the reciprocal for n < 0): in D48 with one
// final round when that is two or more steps, as single D128 operations for n = 2 and
// n = +-1. Otherwise 10^(log10|x| / n) in D48, rounded once with the result's sign
// (rootnGeneral_d48). Correctly rounded except in the documented 1-ulp gap near 1 in
// directed modes (CrossPlatformArchitecture.md Section 12, "Transcendental Accuracy").
//
// In Rust: n is i64 and every value of it is valid (D48RustWorkOrder.md R-9): |n| is
// u64, so n = i64::MIN gives shifts = 63, and rootnExact's exponent arithmetic
// (q * 2^shifts, a * 2^shifts) is i128, where Swift's << drops bits silently.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

const D128_ROOTN_ONE: D128 = d128_fromInt64(1);

pub(crate) fn d128_rootn_tte(x: D128, n: i64) -> D128 {
    d128_rootn_rnd_ctxnull(x, n, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_rootn_rnd(x: D128, n: i64, rnd: Round) -> D128 {
    d128_rootn_rnd_ctxnull(x, n, rnd, None)
}
pub(crate) fn d128_rootn_ctx(x: D128, n: i64, ctx: &Context) -> D128 {
    d128_rootn_rnd_ctxnull(x, n, ctx.round, Some(ctx))
}

/// IEEE 754-2019 Section 9.2 rootn(x, n) = x^(1/n) for integer n != 0.
/// Correctly rounded, except within the documented 1-ulp gap
/// (CrossPlatformArchitecture.md, "Transcendental accuracy").
pub(crate) fn d128_rootn_rnd_ctxnull(
    x: D128,
    n: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_rootn_rnd_ctxnull(x, n, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if n == 0 {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::ROOTN_BAD_ARGS,
            D128_QNAN0,
        );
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
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::ROOTN_BAD_ARGS,
                D128_QNAN0,
            ); // even root of a negative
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
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::ROOTN_BAD_ARGS,
            D128_QNAN0,
        ); // -∞, even n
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
            z = d128_divide_rnd_ctxnull(D128_ROOTN_ONE, z, rounding, ctxnull);
        }
        return z;
    }

    rootnGeneral_d48(x, n, rounding, ctxnull)
}

// MARK: - D48 route for general n (RootnGeneralNWorkOrder.md)

/// x^(1/n) for |n| >= 3 not a power of two (x < 0 only for odd n): 10^u with
/// u = log10|x| / n in D48 -- n is exact and 1/n is never formed, so no rounded
/// exponent gets magnified by |ln(result)| -- rounded once with the result's
/// sign. |u| <= 2,059, so 10^u never over- or underflows and keeps about 8 guard
/// digits (pow's bound). An integer u, or a result too close to a rounding
/// boundary, goes to the exact rule; then the tiny rule; anything left is rounded
/// as is: the documented 1-ulp gap near 1.
fn rootnGeneral_d48(x: D128, n: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let sign = d128_signFlag(x);
    let u = d48_divide(
        d48_logMagnitude(d48_fromD128(x, false), true),
        d48_fromInt32(n),
    );
    let l = d48_toLongOrMin(u);
    if l != i64::MIN {
        // 10^u is a power of ten (rootn(1000, 3) = 10): exact iff (10^u)^n == |x|.
        if let Some(r) = rootnExactGeneral(x, n, 1, l, rounding, ctxnull) {
            return r;
        }
        let r = finalize_128_ctxnull(sign, l, U128(1), RESIDUE_EXACT, rounding, ctxnull);
        return d48_forceInexact(r, ctxnull);
    }
    let s = exp10Scaled_d48(u);
    let u_mag = mulPow10_320(U320::from_dw0(1000), (d48_sciExp(u) + 1).max(0));
    if ambiguousScaled(s, add_320_320x320(E_EXP_D48, u_mag)) {
        // An exact root lands on a 34-digit point: test the ties-to-even candidate.
        let c = d48_u320(s.z);
        let candidate = finalize_256_ctxnull(
            false,
            d48_qExp(s.z) + s.n,
            U256::new(c.dw0, c.dw1, c.dw2, 0),
            RESIDUE_EXACT,
            Round::ROUND_TIES_TO_EVEN,
            None,
        );
        if d128_isFNZ(candidate) {
            if let Some(r) = rootnExactGeneral(
                x,
                n,
                d128_u128(candidate).0,
                d128_qExp(candidate),
                rounding,
                ctxnull,
            ) {
                return r;
            }
        }
        if d48_sciExp(u) < TINY_SCI_EXP - 1 {
            // 10^u = 1 +- tiny, decided by u's sign; the magnitude rounds in the
            // mode that gives the signed result the caller's rounding.
            let r = d48_onePlusTiny(!d48_signFlag(u), forMagnitude(rounding, sign), ctxnull);
            return d48_forceInexact(if sign { d128_negate(r) } else { r }, ctxnull);
        }
    }
    finalizeScaled(sign, s.z, s.n, rounding, ctxnull)
}

/// If y = cy*10^qy is exactly |x|^(1/n), return +/-y at the exponent nearest the
/// preferred floor(Q(x)/n) (RootnGeneralNWorkOrder.md RN-3); nil otherwise. Integers
/// only, with x and y stripped of trailing zeros: n > 0 needs qx = n*qy and
/// cy^n = cx (cx < 10^34, so the power is abandoned once it passes cx); n < 0
/// needs cx*cy^|n| = 10^k with k = n*qy - qx, so both coefficients are 2^a*5^b
/// and it reduces to exponent arithmetic.
fn rootnExactGeneral(
    x: D128,
    n: i64,
    cy: u128,
    qy: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let (ys_c, ys_q) = stripTens(cy, qy);
    let (xs_c, xs_q) = stripTens(d128_u128(x).0, d128_qExp(x));
    let nqy = n.checked_mul(ys_q)?;
    if n > 0 {
        if nqy != xs_q {
            return None;
        }
        let mut p: u128 = 1;
        if ys_c != 1 {
            let mut j: i64 = 0;
            while p < xs_c {
                // ys_c >= 2: at most 113 rounds
                p = p.checked_mul(ys_c)?;
                j += 1;
            }
            if j != n {
                return None;
            }
        }
        if p != xs_c {
            return None;
        }
    } else {
        let k = nqy.checked_sub(xs_q)?;
        let (Some((fy_a, fy_b)), Some((fx_a, fx_b))) = (twoFive(ys_c), twoFive(xs_c)) else {
            return None;
        };
        // cx*cy^m = 2^(fx_a + m*fy_a) * 5^(fx_b + m*fy_b); both exponents must be k.
        let m = n.unsigned_abs();
        let mut a = fx_a;
        let mut b = fx_b;
        if ys_c != 1 {
            if m > 400 {
                return None; // cy >= 2: cy^m would dwarf any 10^k in range
            }
            a += m as i64 * fy_a;
            b += m as i64 * fy_b;
        }
        if (a != k) || (b != k) {
            return None;
        }
    }
    let q = d128_qExp(x);
    let mut preferred = q / n;
    if ((q % n) != 0) && ((q < 0) != (n < 0)) {
        preferred -= 1; // floor(Q(x)/n)
    }
    Some(d48_exactWithPreferred(
        d128_signFlag(x),
        U128(ys_c),
        ys_q,
        preferred,
        rounding,
        ctxnull,
    ))
}

// MARK: - D48 chain for power-of-two n

/// x^(+/-1/2^shifts) for x > 0 over D48, rounded once. The boundary test gates the
/// exactness check (rootnExact); a result it doesn't decide is rounded as is, and
/// is inexact. Error bound: each sqrt halves the error so far and adds 1/2 ulp (< 1
/// ulp in total), 1/z adds 1/2: under 1.5 units; 40 leaves wide slack.
fn rootnChain_d48(
    x: D128,
    shifts: i64,
    invert: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let mut z = d48_fromD128(x, false);
    let mut j = 0;
    while j < shifts {
        z = d48_sqrt(z);
        j += 1;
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
fn stripTens(cIn: u128, qIn: i64) -> (u128, i64) {
    let mut c = cIn;
    let mut q = qIn;
    while (c != 0) && (c % 10 == 0) {
        c /= 10;
        q += 1;
    }
    (c, q)
}

/// c = 2^a * 5^b exactly, or None.
fn twoFive(cIn: u128) -> Option<(i64, i64)> {
    let a = cIn.trailing_zeros() as i64;
    let mut c = cIn >> a;
    let mut b = 0;
    while c % 5 == 0 {
        c /= 5;
        b += 1;
    }
    if c == 1 { Some((a, b)) } else { None }
}

/// If y = candidate is exactly x^(+/-1/2^shifts), return it at the exponent
/// closest to the preferred one the D128 chain would give (sqrt: floor(Q/2) per step;
/// 1/z: -Q(z)). Exact test in integers: y^(2^s) == x, or y^(2^s)*x == 1.
///
/// y^(2^s) == x needs the power to equal x's coefficient (< 2^113), so it is
/// computed in U128 and abandoned on overflow; y^(2^s)*x = 10^k needs both
/// stripped coefficients to be 2^a*5^b, which reduces it to exponent arithmetic.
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
    // ys.q * 2^shifts, shifts <= 63 (|n| <= 2^63). An exact root has |ys.q * 2^shifts|
    // within a few thousand, so a product that doesn't fit i64 is not exact: `<<` would
    // drop its high bits silently, hence the round-trip check.
    let q_pow = ys_q.wrapping_shl(shifts as u32);
    if q_pow.wrapping_shr(shifts as u32) != ys_q {
        return None;
    }
    if !invert {
        let mut p = ys_c;
        let mut j = 0;
        while j < shifts {
            let (t, o) = p.overflowing_mul(p);
            if o {
                return None;
            }
            p = t;
            j += 1;
        }
        if (p != xs_c) || (q_pow != xs_q) {
            return None;
        }
    } else {
        // y^(2^s) * x = P*c_x * 10^(qPow + q_x) must equal 1.
        let (q_sum, q_sum_overflow) = q_pow.overflowing_add(xs_q);
        if q_sum_overflow {
            return None;
        }
        let (k, k_overflow) = 0i64.overflowing_sub(q_sum);
        if k_overflow {
            return None;
        }
        if (k < 0) || (k > 231) {
            return None;
        }
        let (Some((fy_a, fy_b)), Some((fx_a, fx_b))) = (twoFive(ys_c), twoFive(xs_c)) else {
            return None;
        };
        // fy.a, fy.b <= 113 (cy < 2^113): past k <= 231 once shifted, unless they are 0.
        let ya = fy_a.wrapping_shl(shifts as u32);
        let yb = fy_b.wrapping_shl(shifts as u32);
        if (ya.wrapping_shr(shifts as u32) != fy_a) || (yb.wrapping_shr(shifts as u32) != fy_b) {
            return None;
        }
        let (a, a_overflow) = ya.overflowing_add(fx_a);
        let (b, b_overflow) = yb.overflowing_add(fx_b);
        if a_overflow || b_overflow || (a != k) || (b != k) {
            return None;
        }
    }
    let mut preferred = d128_qExp(x);
    let mut j = 0;
    while j < shifts {
        preferred >>= 1; // floor(Q/2) (arithmetic shift)
        j += 1;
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
