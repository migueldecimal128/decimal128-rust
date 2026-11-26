// D48 decision helpers: the rounding-boundary test that gates the exact rules, the
// exact-result emitter, the tiny-argument rule, the Inexact signal, and the one
// rounding of a D48 result into decimal128 (finalizeD48_ctxnull). There is no slow
// path: an ambiguous D48 result that no exact rule decides is rounded as is -- the
// documented 1-ulp gap (CrossPlatformArchitecture.md Section 12, "Transcendental
// Accuracy").

use super::context::{Context, ctxSignalInexact_ctxnull};
use super::d48::{D48, D48_DIGITS, d48_isZero, d48_qExp, d48_signFlag, d48_u320};
use super::d128::D128;
use super::finalize::{finalize_128_ctxnull, finalize_256_ctxnull};
use super::round::Round;
use crate::primitive::{
    RESIDUE_EXACT, RESIDUE_GT_HALF, RESIDUE_LT_HALF, U128, U256, U320, add_320_320x320,
    cmp_int_320_pow10, cmp_int_320x320, digitLen_320, digitLen_int_128,
    divPow10_q320res_320_recipmul, fromLoHi_128_64x64, mulPow10_128_128, mulPow10_320,
    pow10_128_dw0, pow10_128_dw1, sub_320_320x320,
};

/// True if a value R = coeff*10^qExp, known only to within +/-e units of its last
/// digit, could round differently into decimal128 than R itself: the digits that
/// rounding drops (to 34 digits, or further in the subnormal range) lie within e
/// of 0, of half a unit, or of a whole unit. e == 0 means R is exact.
///
/// The unit 10^drop is never built as a value (D-4): each comparison against it
/// is cmp_int_320_pow10. tail >= unit - e <=> tail + e >= 10^drop, and (the unit is
/// even) |tail - unit/2| <= e <=> 2*tail - 2e <= 10^drop <= 2*tail + 2e.
pub(crate) fn d48_ambiguous(coeff: U320, qExp: i64, e: U320) -> bool {
    if coeff.is_zero() || e.is_zero() {
        return false;
    }
    let len = digitLen_320(coeff);
    let mut drop = len - 34;
    if qExp + drop < -6176 {
        drop = -6176 - qExp;
    }
    if drop <= 0 {
        return true; // R is representable, the true value is not
    }
    if drop > 96 {
        return cmp_int_320x320(coeff, e) <= 0; // far below half a unit unless ~0
    }
    let q = divPow10_q320res_320_recipmul(coeff, drop).quot();
    let tail = sub_320_320x320(coeff, mulPow10_320(q, drop));
    if cmp_int_320x320(tail, e) <= 0 {
        return true;
    }
    if cmp_int_320_pow10(add_320_320x320(tail, e), drop) >= 0 {
        return true;
    }
    let two_tail = add_320_320x320(tail, tail);
    let two_e = add_320_320x320(e, e);
    if cmp_int_320_pow10(add_320_320x320(two_tail, two_e), drop) < 0 {
        return false;
    }
    if cmp_int_320x320(two_tail, two_e) <= 0 {
        return true;
    }
    cmp_int_320_pow10(sub_320_320x320(two_tail, two_e), drop) <= 0
}

/// Emit an exact result c*10^q (c with trailing zeros stripped) at the exponent
/// closest to `preferred`: pad zeros toward it, at most to 34 digits and not
/// below Etiny (IEEE 754-2019 Section 5.2 / the D128 ops' preferred-exponent rule).
pub(crate) fn d48_exactWithPreferred(
    sign: bool,
    cIn: U128,
    qIn: i64,
    preferred: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let mut c = cIn;
    let mut q = qIn;
    if preferred < q {
        let len = digitLen_int_128(c.dw0(), c.dw1());
        let mut pad = (q - preferred).min(34 - len);
        if q > -6176 {
            pad = pad.min(q + 6176);
        } else {
            pad = 0;
        }
        if pad > 0 {
            c = mulPow10_128_128(c.dw0(), c.dw1(), pad);
            q -= pad;
        }
    }
    finalize_128_ctxnull(sign, q, c, RESIDUE_EXACT, rounding, ctxnull)
}

/// Signal Inexact on a result whose D48 value happened to land on a decimal128
/// point although the true value is not exact (its tail fell below 48 digits).
#[inline(always)]
pub(crate) fn d48_forceInexact(d: D128, ctxnull: Option<&Context>) -> D128 {
    if let Some(ctx) = ctxnull {
        return ctxSignalInexact_ctxnull(ctx, d);
    }
    d
}

/// The tiny-argument rule: e^u for sciExp(u) < TINY_SCI_EXP is decided by u's
/// sign (d48_onePlusTiny). exp10 and pow test their base-10 argument against
/// TINY_SCI_EXP - 1 (u*ln10, ln10 < 10).
///
/// onePlusTiny is the correct rounding of e^u = 1 + u + u^2/2 + ... exactly when
/// -5*10^-35 < u < 5*10^-34 (below one the grid step is 10^-34, above it
/// 10^-33), so |u| < 10^-35 is the widest decade that holds for both signs
/// (measured in D48SwiftWorkOrder.md Phase 0).
pub(crate) const TINY_SCI_EXP: i64 = -35;

/// e^u for a tiny u (see TINY_SCI_EXP): 1 + u, decided by u's sign alone.
/// Rounds 1+ (just above one) or 1- (just below) into decimal128.
pub(crate) fn d48_onePlusTiny(positive: bool, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    d48_nudge_320(false, 0, U320::from_dw0(1), positive, rounding, ctxnull)
}

/// round(v +/- tiny) for an exact value v = +/-coeff*10^qExp (coeff != 0, below
/// 10^77): v moved toward +inf (`up`) or -inf by less than any ulp, rounded once into
/// decimal128, Inexact (LogP1ExpM1WorkOrder.md Section 3, the nudge helper;
/// d48_onePlusTiny is v = 1). v may be a decimal128 point, a midpoint, or any
/// other value. coeff is first scaled to at least 35 digits, so the final round
/// always drops a digit; the tiny is then a residue below coeff's last digit:
/// magnitude up is coeff + (0, 1/2), magnitude down (coeff - 1) + (1/2, 1).
pub(crate) fn d48_nudge_320(
    sign: bool,
    qExp: i64,
    coeffIn: U320,
    up: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let mut c = coeffIn;
    let mut q = qExp;
    let len = digitLen_320(c);
    if len < 35 {
        c = mulPow10_320(c, 35 - len);
        q -= 35 - len;
    }
    let magnitude_up = up != sign;
    if !magnitude_up {
        c = sub_320_320x320(c, U320::from_dw0(1));
    }
    verify!("", c.dw4 == 0);
    let residue = if magnitude_up {
        RESIDUE_LT_HALF
    } else {
        RESIDUE_GT_HALF
    };
    finalize_256_ctxnull(
        sign,
        q,
        U256::new(c.dw0, c.dw1, c.dw2, c.dw3),
        residue,
        rounding,
        ctxnull,
    )
}

/// d48_ambiguous on a D48 result with e in units of its 48th significant digit:
/// the coefficient is padded to 48 digits first, so the test does not depend on
/// how many trailing zeros the D48 operation left.
pub(crate) fn d48_ambiguous48(r: D48, e: U320) -> bool {
    if d48_isZero(r) {
        return false;
    }
    let mut c = d48_u320(r);
    let mut q = d48_qExp(r);
    let len = digitLen_320(c);
    if len < D48_DIGITS {
        c = mulPow10_320(c, D48_DIGITS - len);
        q -= D48_DIGITS - len;
    }
    d48_ambiguous(c, q, e)
}

/// Round a D48 result once into decimal128.
pub(crate) fn finalizeD48_ctxnull(r: D48, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let c = d48_u320(r);
    finalize_256_ctxnull(
        d48_signFlag(r),
        d48_qExp(r),
        U256::new(c.dw0, c.dw1, c.dw2, 0),
        RESIDUE_EXACT,
        rounding,
        ctxnull,
    )
}
