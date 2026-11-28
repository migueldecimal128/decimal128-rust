// IEEE 754-2019 Section 9.2 pown(x, n): x raised to a signed integer power.
// Left-to-right binary exponentiation in the 48-digit D48 domain with a single final
// round (n >= 3 and n <= -2; n <= -2 first tries the exact 2^a / 5^b rule), exact fast
// paths for n in {0, +-1, 2} and |x| in {1, 10}, plus the special classes (zero /
// infinity / NaN). For |n| > 2^31 the result comes from pown_largeN's log route, whose
// error does not grow with n (PownLargeNWorkOrder.md). Correctly rounded except in the
// documented 1-ulp gap for bases very close to 1 in directed modes
// (CrossPlatformArchitecture.md Section 12, "Transcendental Accuracy").
//
// In Rust: n is i64 and every value of it is valid (D48RustWorkOrder.md R-9): |n| is
// taken as u64 (unsigned_abs) and every product with n is formed in i128, so
// n = i64::MIN follows the rules (overflow / full underflow / +-1) instead of
// overflowing.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

const D128_TEN: D128 = d128_fromInt64(10);

const D128_ONE: D128 = d128_fromInt64(1);

// MARK: - ladder

pub(crate) fn d128_pown_tte(x: D128, n: i64) -> D128 {
    d128_pown_rnd_ctxnull(x, n, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_pown_rnd(x: D128, n: i64, rnd: Round) -> D128 {
    d128_pown_rnd_ctxnull(x, n, rnd, None)
}
pub(crate) fn d128_pown_ctx(x: D128, n: i64, ctx: &Context) -> D128 {
    d128_pown_rnd_ctxnull(x, n, ctx.round, Some(ctx))
}

/// IEEE 754-2019 Section 9.2 pown(x, n): x raised to a signed integer power.
/// Correctly rounded, except within the documented 1-ulp gap
/// (CrossPlatformArchitecture.md, "Transcendental accuracy").
pub(crate) fn d128_pown_rnd_ctxnull(
    x: D128,
    n: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_pown_rnd_ctxnull(x, n, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isFIN(x) {
        if d128_isZER(x) {
            return pownZER(x, n, ctxnull);
        }
        return pownFNZ(x, n, rounding, ctxnull);
    }
    if d128_isNAN(x) {
        // pown(x, 0) is 1 unless x is a signaling NaN.
        if n == 0 && d128_isQNAN(x) {
            return d128_fromInt64(1);
        }
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isINF(x));
    pownINF(x, n)
}

// MARK: - special classes

fn pownINF(x: D128, n: i64) -> D128 {
    let result_sign = d128_signFlag(x) && (n & 1) != 0;
    if n > 0 {
        return d128_infinity(result_sign);
    }
    if n < 0 {
        return d128_zero(result_sign, 0);
    }
    d128_fromInt64(1)
}

fn pownZER(x: D128, n: i64, ctxnull: Option<&Context>) -> D128 {
    let result_sign = d128_signFlag(x) && (n & 1) != 0;
    if n > 0 {
        // ±0, exponent scaled by n; clamp the multiplier so the product stays
        // well inside range (d128_zero clamps the exponent).
        let p_clamp = n.min(9999);
        return d128_zero(result_sign, d128_qExp(x) * p_clamp);
    }
    if n < 0 {
        return ctxSignalDivByZero_ctxnull(ctxnull, result_sign);
    }
    d128_fromInt64(1)
}

// MARK: - finite non-zero magnitude

fn pownFNZ(x: D128, n: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if n == 0 {
        return d128_fromInt64(1);
    }
    if n == 1 {
        return x;
    }
    if n == 2 {
        return d128_square_rnd_ctxnull(x, rounding, ctxnull);
    }

    let negative = d128_signFlag(x) && (n & 1) != 0;

    // |x| == 1: result is +-1 carrying the preferred exponent n*Q(x), clamped to [-33, 0].
    // n*Q(x) can overflow for |n| near 2^63; the clamp then needs only its sign.
    if cmpMagFnzFnz(x, D128_ONE) == 0 {
        let q = d128_qExp(x);
        let (p, overflow) = n.overflowing_mul(q);
        let nq = if overflow {
            if (n < 0) == (q < 0) {
                i64::MAX
            } else {
                i64::MIN
            }
        } else {
            p
        };
        let result_q_exp = nq.clamp(-33, 0);
        return d128_oneWithQExp(negative, result_q_exp);
    }

    // |x| == 10: an exact power of ten, carrying the preferred cohort exponent.
    if cmpMagFnzFnz(x, D128_TEN) == 0 {
        if n > 6144 {
            return finalizeOverflow_ctxnull(negative, rounding, ctxnull);
        }
        if n < -6176 {
            return finalizeUnderflowFullySwamped(negative, rounding, ctxnull);
        }
        let preferred_q_exp_long = n * d128_qExp(x); // |n| <= 6176 here
        let min_preferred_q_exp = (n - 33).clamp(-32, 0);
        let preferred_q_exp = preferred_q_exp_long.max(min_preferred_q_exp);
        return tenPowN(negative, n, preferred_q_exp, rounding, ctxnull);
    }

    // |n| > 2^31: 10^(n*log1p(e)/ln10) with e = |x| - 1, whose error does not grow
    // with n (pown_largeN).
    if n.unsigned_abs() > POWN_LARGE_N {
        let eps = d48_subtract(d48_fromD128(x, false), D48_ONE);
        return pown_largeN(eps, n, negative, false, rounding, ctxnull);
    }

    // n <= -2: |x|^|n| and the reciprocal in D48, rounded once
    // (pownFNZ_negative_d48). n = -1 is a single correctly rounded divide, so it
    // keeps the D128 path below.
    if n < -1 {
        return pownFNZ_negative_d48(x, n, rounding, ctxnull);
    }
    // n = -1: raise to |n| then reciprocate. Choosing raise-first vs
    // reciprocate-first by the estimated result exponent avoids a spurious
    // subnormal underflow on the intermediate.
    if n < 0 {
        let abs_pow = -n;
        let estimated_result_exp = d128_sciExp(x) * abs_pow;
        if estimated_result_exp < 6100 {
            let raised = pownFNZ(x, abs_pow, rounding, ctxnull);
            return d128_divide_rnd_ctxnull(D128_ONE, raised, rounding, ctxnull);
        }
        let reciprocal = d128_divide_rnd_ctxnull(D128_ONE, x, rounding, ctxnull);
        return pownFNZ(reciprocal, abs_pow, rounding, ctxnull);
    }

    pownFNZ_powGE3(x, n as u64, rounding, ctxnull)
}

// Quantum-exponent guard band on the running D48 ladder value. D48 is a bare
// finite carrier -- it has no infinity -- so the ladder guards qExp instead of
// relying on saturation. A D48 coefficient is at most 48 digits, so a value with
// qExp > OVER has magnitude >= 10^6200 and one with qExp < UNDER has magnitude
// < 10^-6203 -- both unrepresentable in every decimal128 cohort -- hence clamping
// here never drops a representable result. The ladder magnitude is monotonic,
// so the first band crossing is terminal -> the correctly-signed overflow /
// underflow.
const POWN_QEXP_OVER: i64 = 6200;
const POWN_QEXP_UNDER: i64 = -6250;

fn pownFNZ_powGE3(x: D128, n: u64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    verify!("", n >= 3);
    pown_d48Positive(
        d48_fromD128(x, d128_signFlag(x)),
        n,
        pownPositiveExact(x, n),
        rounding,
        ctxnull,
    )
}

// MARK: - large n (PownLargeNWorkOrder.md)

/// |n| above which pown and compound take the log route (LN-1). Up to it the D48
/// ladder's error, about |n|*5*10^-48, stays below 10^-38; past about 10^12 it
/// exceeds an ulp.
pub(crate) const POWN_LARGE_N: u64 = 1 << 31;

// MARK: - D48-base bodies (shared with compound, CompoundD48OnePlusXWorkOrder.md CX-2)

/// Left-to-right binary exponentiation m^n (n >= 1) in the 48-digit D48 domain.
/// Stops at the first guard-band crossing and returns that value: the caller
/// tests d48_qExp against POWN_QEXP_OVER / POWN_QEXP_UNDER.
pub(crate) fn pown_d48Ladder(m: D48, n: u64) -> D48 {
    if n == 1 {
        return m; // the top-bit shift needs n >= 2
    }
    let mut z = m;
    let mut bit = 1u64 << (62 - n.leading_zeros());
    while bit != 0 {
        z = d48_square(z);
        if (n & bit) != 0 {
            z = d48_multiply(z, m);
        }
        if (d48_qExp(z) > POWN_QEXP_OVER) || (d48_qExp(z) < POWN_QEXP_UNDER) {
            return z;
        }
        bit >>= 1;
    }
    z
}

/// m^n for n >= 2 over D48, rounded once into decimal128. `exact` says the true
/// power is exact in decimal128 (pownPositiveExact): no exact rule gates the
/// ladder (an exact power never leaves 48 digits, so the ladder never rounded
/// it), so z is rounded as is -- the documented 1-ulp gap near 1. Its tail can
/// still fall below 48 digits and land z on a decimal128 point: Inexact comes
/// from the operands, not z.
pub(crate) fn pown_d48Positive(
    m: D48,
    n: u64,
    exact: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    verify!("", n >= 2);
    let result_sign = d48_signFlag(m) && (n & 1) != 0;
    let z = pown_d48Ladder(m, n);
    if d48_qExp(z) > POWN_QEXP_OVER {
        return finalizeOverflow_ctxnull(result_sign, rounding, ctxnull);
    }
    if d48_qExp(z) < POWN_QEXP_UNDER {
        return finalizeUnderflowFullySwamped(result_sign, rounding, ctxnull);
    }
    let r = finalizeD48_ctxnull(z, rounding, ctxnull);
    if exact {
        r
    } else {
        d48_forceInexact(r, ctxnull)
    }
}

/// 1/m^absPow (absPow >= 1) over D48: ladder on absPow, one D48 divide 1/z, one
/// final rounding. The caller has already run the exact rule, so the result is
/// inexact. The guard bands are inverted: a huge z means 1/z fully underflows,
/// a tiny z means 1/z overflows.
pub(crate) fn pown_d48Negative(
    m: D48,
    absPow: u64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    verify!("", absPow >= 1);
    let result_sign = d48_signFlag(m) && (absPow & 1) != 0;
    let z = pown_d48Ladder(m, absPow);
    if d48_qExp(z) > POWN_QEXP_OVER {
        return finalizeUnderflowFullySwamped(result_sign, rounding, ctxnull);
    }
    if d48_qExp(z) < POWN_QEXP_UNDER {
        return finalizeOverflow_ctxnull(result_sign, rounding, ctxnull);
    }
    let r = finalizeD48_ctxnull(d48_divide(d48_fromInt32(1), z), rounding, ctxnull);
    d48_forceInexact(r, ctxnull)
}

/// log1p(eps) for |eps| < 10^-5: eps*sum (-1)^(k+1)*eps^(k-1)/k, Horner in D48. Ten terms
/// reach 48 digits relative to eps however small eps is; the general
/// d48_logMagnitude is only absolutely accurate near 1.
pub(crate) fn d48_log1pSeries(eps: D48) -> D48 {
    let w = &D48_LOG1P_WEIGHTS;
    let mut acc = w[w.len() - 1];
    let mut k = w.len() - 1;
    while k > 0 {
        k -= 1;
        acc = d48_fma(acc, eps, w[k]);
    }
    d48_multiply(acc, eps)
}

/// +/-(1 + eps)^n for |n| > 2^31, rounded once: eps = |x| - 1 (pown) or x (compound),
/// exact in D48. |eps| >= 10^-5 certainly overflows or fully underflows; below it
/// z = n*log1p(eps)/ln10 has absolute error about 10^-43 for any finite result, so
/// 10^z keeps about 8 guard digits whatever n is. No exact rule applies (x^n is
/// exact here only for |x| in {1, 10}, handled before), so a result too close to
/// a rounding boundary is rounded as is: the documented 1-ulp gap, which here
/// includes bases a few ulps from 1 in every mode (PownLargeNWorkOrder.md LN-6).
/// `tinyRule` (compound only, whose eps can be far below 10^-34): |z| < 10^-35
/// makes 10^z 1 +/- tiny, decided by z's sign.
pub(crate) fn pown_largeN(
    eps: D48,
    n: i64,
    resultSign: bool,
    tinyRule: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    verify!("", n.unsigned_abs() > POWN_LARGE_N && !d48_isZero(eps));
    // |n*ln(1 + e)| > 2*10^4: the magnitude exceeds 1 iff e and n share a sign (LN-3).
    if d48_sciExp(eps) >= -5 {
        return if d48_signFlag(eps) == (n < 0) {
            finalizeOverflow_ctxnull(resultSign, rounding, ctxnull)
        } else {
            finalizeUnderflowFullySwamped(resultSign, rounding, ctxnull)
        };
    }
    let z = d48_divide(
        d48_multiply(d48_log1pSeries(eps), d48_fromInt32(n)),
        D48_LN10,
    );
    if tinyRule && (d48_sciExp(z) < TINY_SCI_EXP) {
        return d48_forceInexact(
            d48_onePlusTiny(!d48_signFlag(z), rounding, ctxnull),
            ctxnull,
        );
    }
    // z on an integer is a D48 accident (the true z is irrational): still Inexact.
    if let Some(t) = exp10Trivial(resultSign, z, rounding, ctxnull) {
        return d48_forceInexact(t, ctxnull);
    }
    let s = exp10Scaled_d48(z);
    finalizeScaled(resultSign, s.z, s.n, rounding, ctxnull)
}

const POW10_34: u128 = 10_000_000_000_000_000_000_000_000_000_000_000;

/// True if x^n (n >= 2) has at most 34 significant digits, i.e. is exact in
/// decimal128 before range limits: c'^n < 10^34 with c' the coefficient of x
/// stripped of trailing zeros (c' not a multiple of 10, so neither is c'^n).
fn pownPositiveExact(x: D128, n: u64) -> bool {
    pown_positiveExactCoeff(d128_u128(x).0, n)
}

/// pownPositiveExact on a coefficient: c^n has at most 34 significant digits.
pub(crate) fn pown_positiveExactCoeff(cIn: u128, n: u64) -> bool {
    let mut c = cIn;
    while c % 10 == 0 {
        c /= 10;
    }
    if c == 1 {
        return true;
    }
    let mut p: u128 = 1;
    let mut i: u64 = 0;
    while i < n {
        // c >= 2: at most 113 rounds before p >= 10^34
        let (t, o) = p.overflowing_mul(c);
        if o || (t >= POW10_34) {
            return false;
        }
        p = t;
        i += 1;
    }
    true
}

/// Clamps an exponent to +/-10^9; finalize turns it into the overflow or
/// underflow it stands for.
fn saturate(v: i128) -> i64 {
    v.clamp(-1_000_000_000, 1_000_000_000) as i64
}

/// Exact 1/x^m (m >= 1) when it exists in decimal128, else nil. Strip x's
/// trailing zeros: x = c'*10^e. 1/x^m is a terminating decimal iff c' = 2^a or
/// 5^b (or 1), and fits 34 digits iff a*m <= 48 (5^48 < 10^34) or b*m <= 112
/// (2^112 < 10^34). The result takes the exponent closest to the preferred n*Q(x).
fn pownNegativeExact(x: D128, m: u64, rounding: Round, ctxnull: Option<&Context>) -> Option<D128> {
    pown_negativeExactCoeff(
        d128_signFlag(x),
        d128_u128(x).0,
        d128_qExp(x),
        d128_qExp(x),
        m,
        rounding,
        ctxnull,
    )
}

/// pownNegativeExact on a value c*10^qExp with sign `xSign` (m >= 1); an exact
/// result takes the exponent nearest -m*`preferredBaseQExp` (the base's quantum
/// exponent before any trailing zeros were stripped).
pub(crate) fn pown_negativeExactCoeff(
    xSign: bool,
    c: u128,
    qExp: i64,
    preferredBaseQExp: i64,
    m: u64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let p2 = c.trailing_zeros() as i64;
    let mut odd = c >> p2;
    let mut q5: i64 = 0;
    while odd % 5 == 0 {
        odd /= 5;
        q5 += 1;
    }
    if odd != 1 {
        return None; // c' has a prime factor other than 2 and 5
    }
    let t = p2.min(q5);
    let a = p2 - t; // power of two left after stripping tens
    let b = q5 - t; // power of five left (a and b are not both > 0)
    let e = qExp + t;
    let mi = m as i128;
    let mut coeff: u128 = 1;
    let mut k: i128 = 0; // 1/x^m = coeff * 10^(-k - e*m)
    if a > 0 {
        if a as i128 * mi > 48 {
            return None;
        }
        let mut i = 0;
        while i < (a as u64 * m) {
            coeff *= 5;
            i += 1;
        }
        k = a as i128 * mi;
    } else if b > 0 {
        if b as i128 * mi > 112 {
            return None;
        }
        coeff <<= b as u64 * m;
        k = b as i128 * mi;
    }
    let sign = xSign && ((m & 1) != 0);
    Some(d48_exactWithPreferred(
        sign,
        U128(coeff),
        saturate(-k - e as i128 * mi),
        saturate(-mi * preferredBaseQExp as i128),
        rounding,
        ctxnull,
    ))
}

/// pown for n <= -2: the exact rule, else pown_d48Negative.
fn pownFNZ_negative_d48(x: D128, n: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    verify!("", n <= -2);
    let abs_pow = (-n) as u64;
    if let Some(exact) = pownNegativeExact(x, abs_pow, rounding, ctxnull) {
        return exact;
    }
    pown_d48Negative(
        d48_fromD128(x, d128_signFlag(x)),
        abs_pow,
        rounding,
        ctxnull,
    )
}

// MARK: - exact builders

/// +/-1 carrying quantum exponent `qExp` (in [-33, 0]); coefficient is 10^(-qExp).
pub(crate) fn d128_oneWithQExp(sign: bool, qExp: i64) -> D128 {
    let p = -qExp;
    let coeff = fromLoHi_128_64x64(pow10_128_dw0(p), pow10_128_dw1(p));
    D128::from_sign_qexp_coeff(sign, qExp, coeff)
}

/// +/-10^n with the preferred cohort exponent `preferredQExp`; `finalize` clamps
/// the exponent into range / overflows in the large-n branch.
fn tenPowN(
    sign: bool,
    n: i64,
    preferredQExp: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let coeff_exp = n - preferredQExp;
    if coeff_exp <= 0 || coeff_exp > 33 {
        // coefficient 1, qExp = n
        return finalize_128_ctxnull(sign, n, U128(1), RESIDUE_EXACT, rounding, ctxnull);
    }
    let coeff = fromLoHi_128_64x64(pow10_128_dw0(coeff_exp), pow10_128_dw1(coeff_exp));
    finalize_128_ctxnull(sign, preferredQExp, coeff, RESIDUE_EXACT, rounding, ctxnull)
}
