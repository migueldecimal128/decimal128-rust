// IEEE 754-2019 Section 9.2 lnp1, log2p1, log10p1, expm1, exp10m1
// (LogP1ExpM1WorkOrder.md), each in D48 with one final rounding. Correctly rounded
// except in the documented 1-ulp gap (CrossPlatformArchitecture.md Section 12,
// "Transcendental Accuracy").
//
// Log family, L = ln(1 + x): |x| < 10^-5 runs the log1p series on x (exact in D48,
// accurate relative to x however small); otherwise t = 1 + x is formed in D48 -- exact
// for 10^-5 <= |x| < 10^48 -- and d48_logMagnitude(t) sees t - 1 = x exactly. log10p1
// / log2p1 divide L by ln 10 / ln 2.
//
// Exp family: |x| < 10^-5 runs the expm1 series (on x * ln10 for exp10m1); otherwise
// the exp / exp10 kernel gives S = e^x / 10^x and r = S - 1 in D48, with the ambiguity
// bound scaled by the digits the subtraction cancels.
//
// A result near a rounding boundary goes, in order, to the exact rules, the tiny
// rules, then R2 / RN / RP (LogP1ExpM1WorkOrder.md Section 3); one none of them
// decides is rounded as is.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

const D48_EXP10M1_MINUS_ONE: D48 = D48::from_raw(0, 50, 0, 0);

const D48_EXP10M1_OVERFLOW: D48 = D48::from_raw(0, 6200, 0, 0);

const D128_LOGP1_ONE: D128 = d128_fromInt64(1);

// Ambiguity bounds, in units of the D48 result's 48th digit (§2; Phase 0 maxima:
// series 6, log kernel 570, exp kernel 45 units of S). The +1 is the divide by
// ln 10 / ln 2 (log family).
const E_SERIES_D48: U320 = U320::from_dw0(100);
const E_LOG_D48: U320 = U320::from_dw0(10_000);

/// The series / kernel switch: |x| < 10^-5, i.e. sciExp(x) < -5.
const SERIES_SCI_EXP: i64 = -5;

/// R2 holds for sciExp(x) < R2_SCI_EXP (Phase 0: valid through -18, fails at -17).
const R2_SCI_EXP: i64 = -17;

/// RN holds for sciExp(delta) + k < RN_SCI_EXP (valid through -36, fails at -35).
const RN_SCI_EXP: i64 = -35;

const LOGP1_BASE_E: i64 = 0;
const LOGP1_BASE_2: i64 = 2;
const LOGP1_BASE_10: i64 = 10;

// MARK: - lnp1 / log2p1 / log10p1 ladders

pub(crate) fn d128_lnp1_tte(x: D128) -> D128 {
    d128_lnp1_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_lnp1_rnd(x: D128, rnd: Round) -> D128 {
    d128_lnp1_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_lnp1_ctx(x: D128, ctx: &Context) -> D128 {
    d128_lnp1_rnd_ctxnull(x, ctx.round, Some(ctx))
}
/// IEEE 754-2019 Section 9.2 lnp1(x) = ln(1 + x), computed in D48 with one
/// final rounding: accurate for x near 0, where ln(1 + x) composed in
/// decimal128 loses digits. Correctly rounded, except within the documented
/// 1-ulp gap (CrossPlatformArchitecture.md, "Transcendental accuracy").
pub(crate) fn d128_lnp1_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_lnp1_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    logP1Dispatch(x, LOGP1_BASE_E, rounding, ctxnull)
}

pub(crate) fn d128_log2p1_tte(x: D128) -> D128 {
    d128_log2p1_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_log2p1_rnd(x: D128, rnd: Round) -> D128 {
    d128_log2p1_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_log2p1_ctx(x: D128, ctx: &Context) -> D128 {
    d128_log2p1_rnd_ctxnull(x, ctx.round, Some(ctx))
}
pub(crate) fn d128_log2p1_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_log2p1_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    logP1Dispatch(x, LOGP1_BASE_2, rounding, ctxnull)
}

pub(crate) fn d128_log10p1_tte(x: D128) -> D128 {
    d128_log10p1_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_log10p1_rnd(x: D128, rnd: Round) -> D128 {
    d128_log10p1_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_log10p1_ctx(x: D128, ctx: &Context) -> D128 {
    d128_log10p1_rnd_ctxnull(x, ctx.round, Some(ctx))
}
pub(crate) fn d128_log10p1_rnd_ctxnull(
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_log10p1_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    logP1Dispatch(x, LOGP1_BASE_10, rounding, ctxnull)
}

// MARK: - expm1 / exp10m1 ladders

pub(crate) fn d128_expm1_tte(x: D128) -> D128 {
    d128_expm1_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_expm1_rnd(x: D128, rnd: Round) -> D128 {
    d128_expm1_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_expm1_ctx(x: D128, ctx: &Context) -> D128 {
    d128_expm1_rnd_ctxnull(x, ctx.round, Some(ctx))
}
pub(crate) fn d128_expm1_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_expm1_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isFIN(x) {
        if d128_isZER(x) {
            return x; // expm1(+-0) = +-0
        }
        return expM1FNZ(x, rounding, ctxnull);
    }
    expM1NonFinite(x, ctxnull)
}

pub(crate) fn d128_exp10m1_tte(x: D128) -> D128 {
    d128_exp10m1_rnd_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_exp10m1_rnd(x: D128, rnd: Round) -> D128 {
    d128_exp10m1_rnd_ctxnull(x, rnd, None)
}
pub(crate) fn d128_exp10m1_ctx(x: D128, ctx: &Context) -> D128 {
    d128_exp10m1_rnd_ctxnull(x, ctx.round, Some(ctx))
}
pub(crate) fn d128_exp10m1_rnd_ctxnull(
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_exp10m1_rnd_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isFIN(x) {
        if d128_isZER(x) {
            return x; // exp10m1(+-0) = +-0
        }
        return exp10M1FNZ(x, rounding, ctxnull);
    }
    expM1NonFinite(x, ctxnull)
}

// MARK: - Special values (IEEE 754-2019 §9.2, LP-6)

/// Log family: -1 -> -inf with divideByZero; below -1 (and -inf) -> invalid; +inf -> +inf.
fn logP1Dispatch(x: D128, base: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if d128_isFIN(x) {
        if d128_isZER(x) {
            return x; // +-0, sign and exponent kept
        }
        if d128_signFlag(x) {
            let cmp = cmpMagFnzFnz(x, D128_LOGP1_ONE);
            if cmp == 0 {
                return ctxSignalDivByZero_ctxnull(ctxnull, true);
            }
            if cmp > 0 {
                return ctxSignalInvalidOperation_ctxnull(
                    ctxnull,
                    InvalidCause::LOG_OF_NEG_NUMBER,
                    D128_QNAN0,
                );
            }
        }
        return logP1FNZ(x, base, rounding, ctxnull);
    }
    if d128_isNAN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isINF(x));
    if d128_signFlag(x) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::LOG_OF_NEG_NUMBER,
            D128_QNAN0,
        );
    }
    D128_POS_INFINITY
}

/// Exp family: +inf -> +inf, -inf -> -1 exactly, NaN propagates.
fn expM1NonFinite(x: D128, ctxnull: Option<&Context>) -> D128 {
    if d128_isNAN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isINF(x));
    if d128_signFlag(x) {
        d128_fromInt64(-1)
    } else {
        D128_POS_INFINITY
    }
}

// MARK: - Log family

/// ln(1 + x) / ln(base) for a finite non-zero x > -1.
fn logP1FNZ(x: D128, base: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let xd = d48_fromD128(x, d128_signFlag(x));
    let series = d128_sciExp(x) < SERIES_SCI_EXP;
    let t = if series {
        D48_ZERO
    } else {
        d48_add(D48_ONE, xd)
    }; // 1 + x, kernel path only
    let l = if series {
        d48_log1pSeries(xd)
    } else {
        d48_logMagnitude(t, false)
    };
    if base == LOGP1_BASE_E {
        // The kernel path has no rule after it, so (as ln) it skips the test.
        if series && d48_ambiguous48(l, E_SERIES_D48) {
            if d128_sciExp(x) < TINY_SCI_EXP {
                return nudgeD128(x, false, rounding, ctxnull); // x - x^2/2: x nudged down
            }
            if let Some(r) = secondOrder(x, false, rounding, ctxnull) {
                return r;
            }
        }
        return d48_forceInexact(finalizeD48_ctxnull(l, rounding, ctxnull), ctxnull);
    }
    let r = d48_divide(
        l,
        if base == LOGP1_BASE_10 {
            D48_LN10
        } else {
            D48_LN_TABLE[2]
        },
    );
    // The series path has no rule (x/ln2, x/ln10 are irrational): only the kernel
    // path runs the test.
    if !series && d48_ambiguous48(r, add_320_320x320(E_LOG_D48, U320::from_dw0(1))) {
        if d128_sciExp(x) < 34 {
            // 1 + x is exact (t); every exact case is below 10^34.
            if let Some(k) = logP1ExactPower(t, base) {
                return d128_fromInt64(k);
            }
        } else if base == LOGP1_BASE_10 && isExactPowerOf10(x) {
            // RP: log10(10^k + 1) = k + 1/(10^k*ln10) - ...: k nudged up.
            return d48_nudge_320(
                false,
                0,
                U320::from_dw0(d128_sciExp(x)),
                true,
                rounding,
                ctxnull,
            );
        }
    }
    d48_forceInexact(finalizeD48_ctxnull(r, rounding, ctxnull), ctxnull)
}

/// k if the exact t = 1 + x is base^k (base 2 or 10, k != 0), else None.
fn logP1ExactPower(t: D48, base: i64) -> Option<i64> {
    let mut c = d48_u320(t);
    let mut q = d48_qExp(t);
    loop {
        let qr = divPow10_q320res_320_recipmul_1(c);
        if qr.residue != RESIDUE_EXACT {
            break;
        }
        c = qr.quot();
        q += 1;
    }
    if (c.dw2 | c.dw3 | c.dw4) != 0 {
        return None; // c' >= 2^128: neither 1, 2^k (k <= 112) nor 5^k (k <= 34)
    }
    let u = fromLoHi_128_64x64(c.dw0, c.dw1).0;
    if base == LOGP1_BASE_10 {
        return if u == 1 && q != 0 { Some(q) } else { None };
    }
    if q == 0 {
        // t = c': a power of two other than 1
        return if u != 1 && (u & (u - 1)) == 0 {
            Some(u.trailing_zeros() as i64)
        } else {
            None
        };
    }
    if q > 0 || q < -34 {
        return None; // c'*10^q has a factor 5; 2^k needs k >= -34
    }
    let mut p: u128 = 1; // t = 2^q = 5^-q * 10^q
    let mut i = 0;
    while i < -q {
        p *= 5; // 5^34 < 2^80
        i += 1;
    }
    if u == p { Some(q) } else { None }
}

// MARK: - Exp family

/// expm1(x) = x * sum x^(k-1)/k!, Horner in D48 (D48_EXPM1_WEIGHTS, 9 terms): 48
/// digits relative to x for |x| < 10^-5.
pub(crate) fn d48_expm1Series(x: D48) -> D48 {
    let w = &D48_EXPM1_WEIGHTS;
    let mut acc = w[w.len() - 1];
    let mut k = w.len() - 1;
    while k > 0 {
        k -= 1;
        acc = d48_fma(acc, x, w[k]);
    }
    d48_multiply(acc, x)
}

/// e^x - 1 for a finite non-zero x.
fn expM1FNZ(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let neg = d128_signFlag(x);
    let sci = d128_sciExp(x);
    if !neg && sci >= 6 {
        return finalizeOverflow_ctxnull(false, rounding, ctxnull);
    }
    if neg && sci >= 2 {
        return minusOnePlusTiny(rounding, ctxnull); // x <= -100: e^x < 10^-43
    }
    if sci < SERIES_SCI_EXP {
        let r = d48_expm1Series(d48_fromD128(x, neg));
        if d48_ambiguous48(r, E_SERIES_D48) {
            if sci < TINY_SCI_EXP {
                return nudgeD128(x, true, rounding, ctxnull); // x + x^2/2: x nudged up
            }
            if let Some(v) = secondOrder(x, true, rounding, ctxnull) {
                return v;
            }
        }
        return d48_forceInexact(finalizeD48_ctxnull(r, rounding, ctxnull), ctxnull);
    }
    expM1Kernel(expScaled_d48(x), None, rounding, ctxnull)
}

/// 10^x - 1 for a finite non-zero x.
fn exp10M1FNZ(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if d128_isExactIntegral(x) {
        return exp10M1Integer(x, rounding, ctxnull);
    }
    let neg = d128_signFlag(x);
    let xd = d48_fromD128(x, neg);
    if !neg && d48_cmpMag(xd, D48_EXP10M1_OVERFLOW) > 0 {
        return finalizeOverflow_ctxnull(false, rounding, ctxnull); // x > 6200
    }
    if neg && d48_cmpMag(xd, D48_EXP10M1_MINUS_ONE) > 0 {
        return minusOnePlusTiny(rounding, ctxnull); // x < -50
    }
    if d128_sciExp(x) < SERIES_SCI_EXP {
        // u = x*ln10 is irrational: no rule applies, so no ambiguity test.
        let r = d48_expm1Series(d48_multiply(xd, D48_LN10));
        return d48_forceInexact(finalizeD48_ctxnull(r, rounding, ctxnull), ctxnull);
    }
    expM1Kernel(exp10Scaled_d48(xd), Some(xd), rounding, ctxnull)
}

/// r = S - 1 for the kernel's S = z*10^n, rounded once. The bound scales with the
/// digits the subtraction cancels: E_EXP_D48*10^max(0, sciExp(S) - sciExp(r)) + 1
/// units of r's 48th digit. `xd` is exp10m1's argument (for RN), None for expm1.
fn expM1Kernel(s: Scaled, xd: Option<D48>, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let big_s = d48_fromSignQExp_64x64x64(
        false,
        d48_qExp(s.z) + s.n,
        s.z.coeffDw0,
        s.z.coeffDw1,
        s.z.coeffDw2,
    );
    let r = d48_subtract(big_s, D48_ONE);
    let shift = (d48_sciExp(big_s) - d48_sciExp(r)).max(0);
    let e = add_320_320x320(mulPow10_320(E_EXP_D48, shift), U320::from_dw0(1));
    if d48_ambiguous48(r, e) {
        if d48_sciExp(big_s) < TINY_SCI_EXP {
            return minusOnePlusTiny(rounding, ctxnull);
        }
        if let Some(xd) = xd {
            if let Some(v) = nearNegativeInteger(xd, rounding, ctxnull) {
                return v;
            }
        }
    }
    d48_forceInexact(finalizeD48_ctxnull(r, rounding, ctxnull), ctxnull)
}

/// exp10m1's integer exit (LP-4): 10^k - 1 exact for |k| <= 34 (99...9 at exponent
/// 0, -0.99...9 at exponent k); 10^k nudged down for k >= 35; -1 nudged up for
/// k <= -35. Never through D48: for |k| >= 48 the D48 10^k - 1 is rounded.
fn exp10M1Integer(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let neg = d128_signFlag(x);
    let k = if d128_sciExp(x) >= 10 {
        if neg { -1_000_000_000 } else { 1_000_000_000 }
    } else {
        d48_toLongOrMin(d48_fromD128(x, neg))
    };
    if k > 6145 {
        return finalizeOverflow_ctxnull(false, rounding, ctxnull);
    }
    if k > 34 {
        return d48_nudge_320(false, k, U320::from_dw0(1), false, rounding, ctxnull);
    }
    if k < -34 {
        return minusOnePlusTiny(rounding, ctxnull);
    }
    let nines = U128(fromLoHi_128_64x64(pow10_128_dw0(k.abs()), pow10_128_dw1(k.abs())).0 - 1);
    if k > 0 {
        D128::from_sign_qexp_coeff(false, 0, nines)
    } else {
        D128::from_sign_qexp_coeff(true, k, nines)
    }
}

/// RN (Section 3): exp10m1 at x = k + delta, k = round(x) in [-34, -1], sciExp(delta) + k <
/// RN_SCI_EXP: 10^x - 1 = (10^k - 1) + 10^k*(10^delta - 1), whose second term is below
/// D48's resolution; the result is 10^k - 1 nudged by delta's sign. nil otherwise.
fn nearNegativeInteger(xd: D48, rounding: Round, ctxnull: Option<&Context>) -> Option<D128> {
    if !d48_signFlag(xd) {
        return None;
    }
    let kd = d48_roundToIntegralTiesToAway(xd);
    let k = d48_toLongOrMin(kd);
    if !(-34..=-1).contains(&k) {
        return None;
    }
    let delta = d48_subtract(xd, kd); // exact: x has at most 34 digits
    if d48_isZero(delta) || d48_sciExp(delta) + k >= RN_SCI_EXP {
        return None;
    }
    let nines = sub_320_320x320(mulPow10_320(U320::from_dw0(1), -k), U320::from_dw0(1));
    Some(d48_nudge_320(
        true,
        k,
        nines,
        !d48_signFlag(delta),
        rounding,
        ctxnull,
    ))
}

// MARK: - Shared rules

/// -1 + tiny (Inexact): e^x or 10^x below every rounding step of -1.
fn minusOnePlusTiny(rounding: Round, ctxnull: Option<&Context>) -> D128 {
    d48_nudge_320(true, 0, U320::from_dw0(1), true, rounding, ctxnull)
}

/// The decimal128 x nudged toward +inf (`up`) or -inf: the tiny rules.
fn nudgeD128(x: D128, up: bool, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let c = d128_u128(x);
    let c320 = U320::new(c.dw0(), c.dw1(), 0, 0, 0);
    d48_nudge_320(d128_signFlag(x), d128_qExp(x), c320, up, rounding, ctxnull)
}

/// R2 (Section 3), lnp1 / expm1 series path, TINY_SCI_EXP <= sciExp(x) < R2_SCI_EXP, x of
/// at most 8 significant digits: v2 = x -/+ x^2/2 (lnp1 -, expm1 +), exact, nudged
/// toward x's sign (the x^3 term has x's sign in both). Only such x can put v2 on
/// a decimal128 point or midpoint. nil when the gate fails.
fn secondOrder(x: D128, isExpm1: bool, rounding: Round, ctxnull: Option<&Context>) -> Option<D128> {
    if d128_sciExp(x) >= R2_SCI_EXP {
        return None;
    }
    let mut c = d128_u128(x).0;
    let mut q = d128_qExp(x);
    while c % 10 == 0 {
        c /= 10;
        q += 1;
    }
    if c >= 100_000_000 {
        return None;
    }
    // x = c*10^q, x^2/2 = 5c^2*10^(2q-1): v2 = +-(c*10^(1-q) +- 5c^2)*10^(2q-1), with
    // 1 - q = digitLen(c) - sciExp(x) <= 8 + 35, so the lead stays below 10^51.
    let lead = mulPow10_320(U320::from_dw0(c as i64), 1 - q);
    let half = U320::from_dw0((5 * c * c) as i64); // 5c^2 < 5*10^16
    let neg = d128_signFlag(x);
    let mag = if isExpm1 != neg {
        add_320_320x320(lead, half)
    } else {
        sub_320_320x320(lead, half)
    };
    Some(d48_nudge_320(neg, 2 * q - 1, mag, !neg, rounding, ctxnull))
}
