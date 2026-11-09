// ln / log10 over the 48-digit D48 domain (D48RustWorkOrder.md Phase 3; Swift
// D128LogD48.swift, C D128LogD48.c). Line-for-line the former D38 kernel
// (removed at the switch): argument reduction x = k*10^e, square-root reduction until
// |c' - 1| < 0.02, then the [11/12] Padé kernel (d48_log_constants.rs). Phase 4
// wires the callers.

use super::d48::*;
use super::d48_addsub::{d48_add, d48_subtract};
use super::d48_compare::d48_cmpMag;
use super::d48_div::d48_divide;
use super::d48_fma::d48_fma;
use super::d48_log_constants::{
    D48_LN_TABLE, D48_LN10, D48_LOG10_TABLE, D48_ONE, D48_Z_THRESHOLD, padeLnPWeights,
    padeLog10PWeights, padeLogQWeights,
};
use super::d48_sqrt::d48_sqrt;
use super::d128::{D128, d128_hi49, d128_qExp};
use crate::primitive::{RESIDUE_GT_HALF, RESIDUE_HALF, divPow10_checked_q320res};

/// D128 -> D48, exact: a 34-digit coefficient fits the low two limbs.
#[inline(always)]
pub(crate) fn d48_fromD128(x: D128, sign: bool) -> D48 {
    D48::from_sign_qexp(sign, d128_qExp(x), x.ubdLo64, d128_hi49(x), 0)
}

/// P(z)/Q(z) by Horner's method with fused multiply-adds. Shared by the
/// ln/log10 and exp/exp10 kernels.
pub(crate) fn d48_padeEval(zArg: D48, p: &[D48], q: &[D48]) -> D48 {
    let mut p_acc = p[p.len() - 1];
    let mut i = p.len() as i64 - 2;
    while i >= 0 {
        p_acc = d48_fma(p_acc, zArg, p[i as usize]);
        i -= 1;
    }

    let mut q_acc = q[q.len() - 1];
    let mut i = q.len() as i64 - 2;
    while i >= 0 {
        q_acc = d48_fma(q_acc, zArg, q[i as usize]);
        i -= 1;
    }

    d48_divide(p_acc, q_acc)
}

/// The leading decimal digit of x rounded to nearest (ties away), in [1,10];
/// callers treat 10 as 1 with the exponent bumped.
fn extractKMostSigDigitRounded(x: D48) -> i64 {
    let digit_len = d48_digitLen(x);
    if digit_len == 1 {
        return x.coeffDw0;
    }
    let qr = divPow10_checked_q320res(d48_u320(x), digit_len - 1);
    let mut d = qr.quotDw0;
    if (qr.residue == RESIDUE_HALF) || (qr.residue == RESIDUE_GT_HALF) {
        d += 1; // ties away from zero
    }
    d
}

/// The 48-digit ln / log10 of a positive finite-nonzero value, before lowering
/// to D128; pow consumes it directly so y * log10(x) keeps full precision.
/// `xd` is the sign-stripped operand.
pub(crate) fn d48_logMagnitude(xd: D48, isLog10: bool) -> D48 {
    // Argument reduction: x = k*10^e with k the rounded leading digit, so
    // c' = x / (k*10^e) in [~0.75, 1.5).
    let mut e_exp = d48_sciExp(xd);
    let mut k = extractKMostSigDigitRounded(xd);
    if k == 10 {
        k = 1;
        e_exp += 1;
    }

    let divisor = D48::from_sign_qexp(false, e_exp, k, 0, 0);
    let mut c_prime = d48_divide(xd, divisor);

    // Square-root reduction until |c' - 1| < 0.02; ln(c') = 2^N * ln(c'^(1/2^N)).
    let mut z_arg = d48_subtract(c_prime, D48_ONE);
    let mut sqrt_count = 0;
    while d48_cmpMag(z_arg, D48_Z_THRESHOLD) >= 0 {
        c_prime = d48_sqrt(c_prime);
        z_arg = d48_subtract(c_prime, D48_ONE);
        sqrt_count += 1;
    }

    let p_weights: &[D48] = if isLog10 {
        &padeLog10PWeights
    } else {
        &padeLnPWeights
    };
    let mut r = d48_padeEval(z_arg, p_weights, &padeLogQWeights);
    r = d48_multiply(r, z_arg); // log(c'^(1/2^N)) ~ z*P(z)/Q(z)
    let two_pow_n = d48_fromInt32(1i64 << sqrt_count); // 2^N
    let e_val = d48_fromInt32(e_exp);

    let ku = k as usize;
    if isLog10 {
        // log10(x) = 2^N*r + log10(k) + e
        r = d48_fma(r, two_pow_n, D48_LOG10_TABLE[ku]);
        r = d48_add(r, e_val);
    } else {
        // ln(x) = 2^N*r + ln(k) + e*ln(10)
        r = d48_fma(r, two_pow_n, D48_LN_TABLE[ku]);
        r = d48_fma(e_val, D48_LN10, r);
    }
    r
}
