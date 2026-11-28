// IEEE 754-2019 Section 9.2 compound(x, n) = (1+x)^n for x >= -1 and integer n.
// Form t = 1+x, reject x < -1, then raise t to the n -- never from a t rounded to 34
// digits, whose error the power multiplies by |n| (CompoundD48OnePlusXWorkOrder.md).
// Three cases by the digit span of 1 + x:
//   - at most 34 digits: t is an exact D128, so the D128 add and pown are already
//     correctly rounded (the fast path, and the common case for rates);
//   - 35..48 digits: t is exact in D48;
//   - more than 48: t is 1 + x rounded to odd at 48 digits, which keeps the side
//     of the dropped part for the final rounding in the directed modes.
// Past the fast path, t^n runs on pown's D48 bodies (n = 2 and n = -1 included,
// CX-3) and is rounded once; n = 1 is the single D128 add. x = -1 (t = 0) and the
// special classes are handled directly; a zero result carries the preferred
// exponent |n| * min(0, Q(x)), clamped to the exponent range.
//
// In Rust: the zero result's exponent is formed in i128 (n may be i64::MIN).

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

const D48_COMPOUND_ONE: D48 = D48::from_raw(0, 1, 0, 0);

const D128_COMPOUND_ONE: D128 = d128_fromInt64(1);

pub(crate) fn d128_compound_tte(x: D128, n: i64) -> D128 {
    d128_compound_rnd_ctxnull(x, n, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_compound_rnd(x: D128, n: i64, rnd: Round) -> D128 {
    d128_compound_rnd_ctxnull(x, n, rnd, None)
}
pub(crate) fn d128_compound_ctx(x: D128, n: i64, ctx: &Context) -> D128 {
    d128_compound_rnd_ctxnull(x, n, ctx.round, Some(ctx))
}

/// IEEE 754-2019 Section 9.2 compound(x, n) = (1 + x)^n for x >= -1 and integer
/// n. Correctly rounded, except within the documented 1-ulp gap
/// (CrossPlatformArchitecture.md, "Transcendental accuracy").
pub(crate) fn d128_compound_rnd_ctxnull(
    x: D128,
    n: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_compound_rnd_ctxnull(x, n, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isFIN(x) {
        if d128_isZER(x) {
            return d128_fromInt64(1); // (1 ± 0)^n = 1
        }
        return compoundFNZ(x, n, rounding, ctxnull);
    }
    if d128_isNAN(x) {
        // compound(x, 0) is 1 for a quiet NaN.
        if n == 0 && d128_isQNAN(x) {
            return d128_fromInt64(1);
        }
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    verify!("", d128_isINF(x));
    if d128_signFlag(x) {
        // -∞ is below -1 → invalid (even for n == 0).
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::COMPOUND_X_LT_NEG_ONE,
            D128_QNAN0,
        );
    }
    if n > 0 {
        return D128_POS_INFINITY; // (1 + ∞)^(n>0) = +∞
    }
    if n == 0 {
        return d128_fromInt64(1); // compound(+∞, 0) = 1
    }
    d128_zero(false, 0) // n < 0 → +0
}

fn compoundFNZ(x: D128, n: i64, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    // |n| > 2^31: pown's log route on e = x itself, with the tiny rule; neither
    // t = 1 + x nor round-to-odd (PownLargeNWorkOrder.md LN-4).
    if n.unsigned_abs() > POWN_LARGE_N {
        if d128_signFlag(x) {
            let cmp = cmpMagFnzFnz(x, D128_COMPOUND_ONE);
            if cmp > 0 {
                return ctxSignalInvalidOperation_ctxnull(
                    ctxnull,
                    InvalidCause::COMPOUND_X_LT_NEG_ONE,
                    D128_QNAN0,
                ); // x < -1
            }
            if cmp == 0 {
                return compoundMinusOne(x, n, ctxnull);
            }
        }
        let eps = d48_fromD128(x, d128_signFlag(x));
        return compoundZeroResult(x, n, pown_largeN(eps, n, false, true, rounding, ctxnull));
    }
    let span = compoundOnePlusXSpan(x);
    if span <= 34 {
        // 1 + x is an exact D128: the add below never rounds.
        let t = d128_add_rnd_ctxnull(D128_COMPOUND_ONE, x, rounding, ctxnull);
        if d128_signFlag(t) && !d128_isZER(t) {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::COMPOUND_X_LT_NEG_ONE,
                D128_QNAN0,
            ); // x < -1
        }
        if n == 0 {
            return d128_fromInt64(1);
        }
        if d128_isZER(t) {
            return compoundMinusOne(x, n, ctxnull);
        }
        return compoundZeroResult(x, n, d128_pown_rnd_ctxnull(t, n, rounding, ctxnull));
    }
    // t = 1 + x in D48. Rounding to 48 digits never changes the sign or makes a
    // non-zero sum zero, so the sign and zero tests below are exact.
    let mut t = d48_add(D48_COMPOUND_ONE, d48_fromD128(x, d128_signFlag(x)));
    if d48_signFlag(t) && !d48_isZero(t) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::COMPOUND_X_LT_NEG_ONE,
            D128_QNAN0,
        ); // x < -1
    }
    if n == 0 {
        return d128_fromInt64(1);
    }
    if d48_isZero(t) {
        return compoundMinusOne(x, n, ctxnull);
    }
    if n == 1 {
        return d128_add_rnd_ctxnull(D128_COMPOUND_ONE, x, rounding, ctxnull); // one rounding already
    }
    if span > D48_DIGITS {
        t = compoundRoundToOdd(x, t);
    }
    compoundZeroResult(
        x,
        n,
        compoundPowerD48(t, span <= D48_DIGITS, n, rounding, ctxnull),
    )
}

/// x = -1 exactly (n != 0): +inf with divideByZero for n < 0, else +0 with the
/// preferred exponent floor(n*min(0, Q(x))).
fn compoundMinusOne(x: D128, n: i64, ctxnull: Option<&Context>) -> D128 {
    if n < 0 {
        return ctxSignalDivByZero_ctxnull(ctxnull, false); // +∞
    }
    let n_capped = n.min(10_000); // keep the product inside range
    d128_zero(false, n_capped * d128_qExp(x).min(0))
}

/// A zero power takes the preferred exponent floor(|n|*min(0, Q(x))).
fn compoundZeroResult(x: D128, n: i64, result: D128) -> D128 {
    if d128_isZER(result) {
        // |n| capped so the product stays in range; Q(x) <= -1 already gives <= -10^4.
        let abs_n = n.unsigned_abs().min(10_000) as i64;
        let q_preferred = (abs_n * d128_qExp(x).min(0)).clamp(-6176, 6111);
        return d128_zero(false, q_preferred);
    }
    result
}

/// t^n (n not in {0, 1}) for t = 1 + x > 0 held in D48, rounded once into decimal128.
/// `tExact`: t is 1 + x exactly (else it is rounded to odd and the result inexact).
fn compoundPowerD48(
    t: D48,
    tExact: bool,
    n: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // The exact rules need t exact and its stripped coefficient in a U128.
    let mut s = t;
    let mut rules_apply = false;
    if tExact {
        s = compoundStripToU128(t);
        rules_apply = s.coeffDw2 == 0;
    }
    if n > 0 {
        let exact = rules_apply
            && pown_positiveExactCoeff(fromLoHi_128_64x64(s.coeffDw0, s.coeffDw1).0, n as u64);
        return pown_d48Positive(t, n as u64, exact, rounding, ctxnull);
    }
    let abs_pow = (-n) as u64;
    if rules_apply {
        // The preferred exponent is -absPow·Q(t), from t before stripping.
        if let Some(exact) = pown_negativeExactCoeff(
            false,
            fromLoHi_128_64x64(s.coeffDw0, s.coeffDw1).0,
            d48_qExp(s),
            d48_qExp(t),
            abs_pow,
            rounding,
            ctxnull,
        ) {
            return exact;
        }
    }
    pown_d48Negative(t, abs_pow, rounding, ctxnull)
}

/// The digit span of 1 + x: from 10^max(sciExp(x), 0) down to 10^min(qExp(x), 0).
/// A span of at most k means 1 + x is exact in k digits. Over 48 it is not exact:
/// that needs |x| < 10^-14 or x >= 10^48, where nothing cancels. (Cancellation only
/// shortens span-35 sums, x in (-1, -0.1] with qExp -34; they take the D48 path.)
fn compoundOnePlusXSpan(x: D128) -> i64 {
    d128_sciExp(x).max(0) - d128_qExp(x).min(0) + 1
}

/// 1 + x rounded to odd at 48 digits, from t = 1 + x rounded ties-to-even (span >
/// 48). Round-to-odd truncates and, if anything was dropped, makes the last digit
/// odd: of the two 48-digit neighbours of 1 + x exactly one is odd, and t is one
/// of them. If t is even, step one unit toward 1 + x. The side comes from the
/// residual r = (1 + x) - t, whose inner difference is exact in D48: span > 48
/// means x >= 10^48 (t - x is a few units of t's last digit) or |x| < 10^-14
/// (t - 1 has at most 34 digits); the outer one only needs its sign, which
/// rounding keeps.
fn compoundRoundToOdd(x: D128, t48: D48) -> D48 {
    let one = D48_COMPOUND_ONE;
    let x48 = d48_fromD128(x, d128_signFlag(x));
    let r = if d128_sciExp(x) >= D48_DIGITS {
        d48_subtract(one, d48_subtract(t48, x48))
    } else {
        d48_subtract(x48, d48_subtract(t48, one))
    };
    if d48_isZero(r) {
        return t48; // 1 + x was exact after all
    }
    // Put t on the 48-digit grid so a unit is its last digit.
    let mut c = d48_u320(t48);
    let mut q = d48_qExp(t48);
    let len = digitLen_320(c);
    if len < D48_DIGITS {
        c = mulPow10_320(c, D48_DIGITS - len);
        q -= D48_DIGITS - len;
    }
    if (c.dw0 & 1) == 0 {
        // t is even: 999…9 is odd, so a step up never reaches 49 digits.
        c = if d48_signFlag(r) {
            sub_320_320x320(c, U320::from_dw0(1))
        } else {
            add_320_320x320(c, U320::from_dw0(1))
        };
    }
    d48_fromSignQExp_64x64x64(false, q, c.dw0, c.dw1, c.dw2)
}

/// t with trailing zeros stripped while its coefficient needs the third limb.
/// A stripped coefficient >= 2^128 satisfies neither exact rule for t = 1 + x
/// with a 34-digit x: c'^n < 10^34 fails outright, and c' = 5^b >= 2^128 (b = 56,
/// m = 2) would need x to span at least 39 digits.
fn compoundStripToU128(t: D48) -> D48 {
    let mut c = d48_u320(t);
    let mut q = d48_qExp(t);
    while c.dw2 != 0 {
        let qr = divPow10_q320res_320_recipmul_1(c);
        if qr.residue != RESIDUE_EXACT {
            break;
        }
        c = qr.quot();
        q += 1;
    }
    d48_fromSignQExp_64x64x64(false, q, c.dw0, c.dw1, c.dw2)
}
