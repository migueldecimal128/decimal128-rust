// exp / exp10 over the 48-digit D48 domain (D48RustWorkOrder.md Phase 3; Swift
// D128ExpD48.swift, C D128ExpD48.c). Line-for-line the former D38 kernels
// (removed at the switch): range reduction, then exp(r) = exp(r/8)^8 via the [12/12] Padé
// kernel (d48_exp_constants.rs) and three squarings. exp's reduction uses ln10
// at 90 digits in U320. Then the final rounding into D128, with the
// tiny-argument rule behind the boundary test (D48RustWorkOrder.md Phase 4).

use super::context::Context;
use super::d48::*;
use super::d48_addsub::d48_subtract;
use super::d48_decide::{TINY_SCI_EXP, d48_ambiguous, d48_forceInexact, d48_onePlusTiny};
use super::d48_div::d48_divide;
use super::d48_exp_constants::{
    D48_EIGHT, LN10_WIDE_QEXP, U320_LN10_WIDE_COEFF, padeExp10PWeights, padeExp10QWeights,
    padeExpPWeights, padeExpQWeights,
};
use super::d48_fma::d48_addWide;
use super::d48_log_constants::D48_LN10;
use super::d48_round_to_integral::{d48_roundToIntegralTiesToAway, d48_toLongOrMin};
use super::d128::{D128, d128_sciExp, d128_signFlag};
use super::d128_log_d48::{d48_fromD128, d48_padeEval};
use super::finalize::{
    finalize_128_ctxnull, finalize_256_ctxnull, finalizeOverflow_ctxnull,
    finalizeUnderflowFullySwamped,
};
use super::round::Round;
use crate::primitive::{RESIDUE_EXACT, U128, U256, U320, mul_320_320x64};

/// A D48 value z scaled by 10^n: the exp / exp10 result before the final round.
#[derive(Clone, Copy)]
pub(crate) struct Scaled {
    pub(crate) z: D48,
    pub(crate) n: i64,
}

/// exp(x) = z*10^n via range reduction + [12/12] Padé of r/8 + three squarings.
/// The caller has checked sciExp(x) < 6, so n = round(x/ln10) is small.
pub(crate) fn expScaled_d48(x: D128) -> Scaled {
    let xd = d48_fromD128(x, d128_signFlag(x));

    // Range reduction: n = round(x/ln10), r = x - n*ln10 (ln10 at 90 digits).
    let n_dec = d48_roundToIntegralTiesToAway(d48_divide(xd, D48_LN10));
    let n = d48_toLongOrMin(n_dec);
    let mut r = xd;
    if n != 0 {
        // n*ln10 < 10^96 for |n| <= 4.4e5; r = x - n*ln10 via the wide signed add.
        let n_ln10 = mul_320_320x64(U320_LN10_WIDE_COEFF, n.unsigned_abs() as i64);
        r = d48_addWide(
            d48_signFlag(xd),
            d48_qExp(xd),
            d48_u320(xd),
            n > 0,
            LN10_WIDE_QEXP,
            n_ln10,
        );
    }

    // exp(r) = exp(r/8)^8 -- three squarings.
    let r_prime = d48_divide(r, D48_EIGHT);
    let mut e = d48_padeEval(r_prime, &padeExpPWeights, &padeExpQWeights);
    e = d48_square(e);
    e = d48_square(e);
    e = d48_square(e);
    Scaled { z: e, n }
}

/// 10^xd = z*10^n for a non-integer xd with |round(xd)| <= 6200.
pub(crate) fn exp10Scaled_d48(xd: D48) -> Scaled {
    let n_dec = d48_roundToIntegralTiesToAway(xd);
    let n_long = d48_toLongOrMin(n_dec);
    let r = d48_subtract(xd, n_dec);
    let r_prime = d48_divide(r, D48_EIGHT);
    let mut z = d48_padeEval(r_prime, &padeExp10PWeights, &padeExp10QWeights);
    z = d48_square(z);
    z = d48_square(z);
    z = d48_square(z);
    Scaled { z, n: n_long }
}

// MARK: - Rounding into D128

/// Error bound of the D48 exp / exp10 kernels in units of the last digit: the
/// measured maximum on transc_truth.txt is 42 (d48_bounds); x250 slack.
pub(crate) const E_EXP_D48: U320 = U320::from_dw0(10_000);

/// +-exp(z)^8 scaled by 10^n, rounded once into decimal128; a non-special exp /
/// exp10 / pow / large-n pown result is irrational, hence Inexact. `sign` is the
/// result's sign: false except for pown of a negative base to an odd large n
/// (PownLargeNWorkOrder.md LN-5).
pub(crate) fn finalizeScaled(
    sign: bool,
    e: D48,
    n: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let c = d48_u320(e);
    let result = finalize_256_ctxnull(
        sign,
        d48_qExp(e) + n,
        U256::new(c.dw0, c.dw1, c.dw2, 0),
        RESIDUE_EXACT,
        rounding,
        ctxnull,
    );
    d48_forceInexact(result, ctxnull)
}

pub(crate) fn ambiguousScaled(s: Scaled, e: U320) -> bool {
    d48_ambiguous(d48_u320(s.z), d48_qExp(s.z) + s.n, e)
}

/// +-10^xd when it needs no kernel: an exact integer power, or certain overflow /
/// underflow. None otherwise. `sign` as for finalizeScaled.
pub(crate) fn exp10Trivial(
    sign: bool,
    xd: D48,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let l = d48_toLongOrMin(xd);
    if l != i64::MIN {
        if l > 6144 {
            return Some(finalizeOverflow_ctxnull(sign, rounding, ctxnull));
        }
        if l < -6176 {
            return Some(finalizeUnderflowFullySwamped(sign, rounding, ctxnull));
        }
        return Some(finalize_128_ctxnull(
            sign,
            l,
            U128(1),
            RESIDUE_EXACT,
            rounding,
            ctxnull,
        ));
    }
    let n_long = d48_toLongOrMin(d48_roundToIntegralTiesToAway(xd));
    if n_long == i64::MIN {
        return Some(if d48_signFlag(xd) {
            finalizeUnderflowFullySwamped(sign, rounding, ctxnull)
        } else {
            finalizeOverflow_ctxnull(sign, rounding, ctxnull)
        });
    }
    if n_long > 6200 {
        return Some(finalizeOverflow_ctxnull(sign, rounding, ctxnull));
    }
    if n_long < -6200 {
        return Some(finalizeUnderflowFullySwamped(sign, rounding, ctxnull));
    }
    None
}

/// exp(x) for a finite non-zero x. Results within 10^4 units of a rounding
/// boundary go to the tiny-argument rule; one it doesn't decide is rounded as
/// is (the documented 1-ulp gap, CrossPlatformArchitecture.md §12).
pub(crate) fn expImplFNZ_d48(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    // |x| >= 10^6: exp certainly overflows (x > 0) or underflows to 0 (x < 0).
    if d128_sciExp(x) >= 6 {
        return if d128_signFlag(x) {
            finalizeUnderflowFullySwamped(false, rounding, ctxnull)
        } else {
            finalizeOverflow_ctxnull(false, rounding, ctxnull)
        };
    }
    let s = expScaled_d48(x);
    if ambiguousScaled(s, E_EXP_D48) && (d128_sciExp(x) < TINY_SCI_EXP) {
        return d48_forceInexact(
            d48_onePlusTiny(!d128_signFlag(x), rounding, ctxnull),
            ctxnull,
        );
    }
    finalizeScaled(false, s.z, s.n, rounding, ctxnull)
}

/// 10^xd for a D48 argument, rounded once (the exp10 entry; also tests).
pub(crate) fn d128_exp10_from_d48(xd: D48, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    if let Some(t) = exp10Trivial(false, xd, rounding, ctxnull) {
        return t;
    }
    let s = exp10Scaled_d48(xd);
    finalizeScaled(false, s.z, s.n, rounding, ctxnull)
}

/// exp10(x) for a finite non-zero x; the tiny rule as for exp, on u = x*ln10.
pub(crate) fn exp10ImplFNZ_d48(x: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let xd = d48_fromD128(x, d128_signFlag(x));
    if let Some(t) = exp10Trivial(false, xd, rounding, ctxnull) {
        return t;
    }
    let s = exp10Scaled_d48(xd);
    if ambiguousScaled(s, E_EXP_D48) && (d128_sciExp(x) < TINY_SCI_EXP - 1) {
        return d48_forceInexact(
            d48_onePlusTiny(!d128_signFlag(x), rounding, ctxnull),
            ctxnull,
        );
    }
    finalizeScaled(false, s.z, s.n, rounding, ctxnull)
}
