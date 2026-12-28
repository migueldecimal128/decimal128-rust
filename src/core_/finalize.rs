// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The rounding/packing heart: take a sign, exponent, coefficient and a residue
// describing already-discarded digits, then round (per the rounding direction), handle
// the overflow / underflow / subnormal regions, signal the IEEE 754 flags on a
// (possibly None) context, and pack a canonical D128. finalize_128_ctxnull and
// finalize_256_ctxnull are the general entries; finalizeAddSubFnz_128_ctxnull and
// finalizeSwampedFnz_128_ctxnull are the FE fast-path entries with narrowed, provable
// contracts.

use super::*;
use crate::primitive::*;

pub(crate) fn finalize_128_ctxnull(
    sign: bool,
    qExpIn: i64,
    coeffIn: U128,
    residueIn: Residue,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Step 1: fast path — EXACT and already in valid decimal128 range.
    if residueIn == RESIDUE_EXACT {
        if isCanonical34_128(qExpIn, coeffIn) {
            return D128::from_sign_qexp_coeff(sign, qExpIn, coeffIn);
        }
        if isZero_bool_128(coeffIn.dw0(), coeffIn.dw1()) {
            return d128_zero(sign, qExpIn);
        }
    }

    // Step 2: zero coefficient not caught by the fast path.
    if isZero_bool_128(coeffIn.dw0(), coeffIn.dw1()) {
        return finalizeZero_ctxnull(sign, qExpIn, residueIn, rounding, ctxnull);
    }

    finalize_128_nonTrivial_ctxnull(sign, qExpIn, coeffIn, residueIn, rounding, ctxnull)
}

/// Specialized finalize entry point for the unaligned add/subtract paths.
///
/// Contract (provable at the call sites, never fires the verifies):
///   qExp >= -6176  AND  coeff < 10^35.  coeff may be zero (subtract cancellation).
/// In the unaligned helpers qAlign = mQ - shift with shift <= qDelta, so
/// qAlign >= the smaller operand's exponent >= -6176; and the coefficient is a
/// sum/difference of <=34-digit values plus at most one guard digit, so < 10^35
/// (=> at most one divide-by-10 of precision trimming).
///
/// Because the contract is narrowed and provable, this skips the general
/// finalizer's underflow/subnormal diversion and full digit-length scan.
pub(crate) fn finalizeAddSubFnz_128_ctxnull(
    sign: bool,
    qExpIn: i64,
    coeffIn: U128,
    residueIn: Residue,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Contract: qExp >= -6176 and coeff < 10^35. The coefficient may be zero
    // (cancellation in the subtract path). Unaligned add/sub call here with a
    // narrowed, provable contract, so a single 10^34 compare replaces the
    // general digit-length scan and the trim is exactly divide-by-10.
    verify!("", qExpIn >= -6176);
    verify!(
        "",
        cmp_int_128x128_pow10(coeffIn.dw0(), coeffIn.dw1(), 35) < 0
    );
    if isZero_bool_128(coeffIn.dw0(), coeffIn.dw1()) {
        return finalizeZero_ctxnull(sign, qExpIn, residueIn, rounding, ctxnull);
    }
    let mut coeff0 = coeffIn.dw0();
    let mut coeff1 = coeffIn.dw1();
    let mut residue = residueIn;
    let mut q_exp = qExpIn;
    // At most one decade over precision.
    if cmp_int_128x128_pow10(coeff0, coeff1, 34) >= 0 {
        let qr = div_128_pow10_q128res(fromLoHi_128_64x64(coeff0, coeff1), 1);
        coeff0 = qr.quotDw0;
        coeff1 = qr.quotDw1;
        residue = residueMerge(qr.residue, residue);
        q_exp += 1;
    }
    roundAndPack_128_ctxnull(sign, q_exp, coeff0, coeff1, residue, rounding, ctxnull)
}

/// Further-specialized entry for the Fully/Borderline Swamped add and subtract
/// cases, where the smaller operand lies at or below the result's least-
/// significant digit and so contributes only a sub-ULP residue. The caller
/// guarantees a narrower contract still:
///
/// - coeff != 0 and coeff < 10^34 (the larger operand filled to <= 34 digits;
///   no precision trim is ever needed)
/// - qExp in [-6176, 6111]
/// - residue != RESIDUE_EXACT (a swamped operand is always inexact)
///
/// This collapses finalize to: round, pack, and signal inexact -- skipping the
/// 10^34 trim compare and the general round/pack machinery. The lone non-trivial
/// case is a round-up that rolls 10^34-1 over the decade at the max exponent.
/// (Add passes LT_HALF; subtract passes the borrow-inverted residue. The subtract
/// caller pre-screens out coeff == 10^33, whose borrow would need the guard digit.)
pub(crate) fn finalizeSwampedFnz_128_ctxnull(
    sign: bool,
    qExpIn: i64,
    coeffIn: U128,
    residueIn: Residue,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Contract: coeff != 0, coeff < 10^34, qExp in [-6176, 6111], residue !=
    // RESIDUE_EXACT (a swamped operand is always inexact, so there is never a
    // precision trim and the result always signals inexact). Further-specialized
    // entry for the Fully/Borderline Swamped add and subtract cases: collapses
    // finalize to round, pack, and signal inexact — skipping the 10^34 trim
    // compare and the general round/pack machinery. The lone non-trivial case is
    // a round-up that rolls 10^34-1 over the decade at the max exponent.
    verify!("", qExpIn >= -6176 && qExpIn <= 6111);
    verify!("", !isZero_bool_128(coeffIn.dw0(), coeffIn.dw1()));
    verify!(
        "",
        cmp_int_128x128_pow10(coeffIn.dw0(), coeffIn.dw1(), 34) < 0
    );
    verify!("", residueIn != RESIDUE_EXACT);
    let mut coeff0 = coeffIn.dw0();
    let mut coeff1 = coeffIn.dw1();
    let mut q_exp = qExpIn;
    let is_odd = (coeff0 & 1) != 0;
    if needsRoundUp(rounding, sign, is_odd, residueIn) {
        let incremented = add_128_128x128(coeff0, coeff1, 1, 0);
        coeff0 = incremented.dw0();
        coeff1 = incremented.dw1();
        if cmp_int_128x128_pow10(coeff0, coeff1, 34) == 0 {
            // rolled over the decade
            coeff0 = pow10_128_dw0(33);
            coeff1 = pow10_128_dw1(33);
            q_exp += 1;
            if q_exp > 6111 {
                // 10^33 cannot absorb the excess exponent within 34 digits, so a
                // rollover at the max exponent always overflows (never clamps).
                return finalizeOverflow_ctxnull(sign, rounding, ctxnull);
            }
        }
    }
    let z = decimalFNZ_64x64(sign, q_exp, coeff0, coeff1);
    // The residue is never exact, so the result is always inexact.
    if let Some(c) = ctxnull {
        return ctxSignalInexact_ctxnull(c, z);
    }
    z
}

pub(crate) fn finalize_128_quiet(
    sign: bool,
    qExpIn: i64,
    coeffIn: U128,
    residueIn: Residue,
) -> D128 {
    if residueIn == RESIDUE_EXACT {
        if isCanonical34_128(qExpIn, coeffIn) {
            return D128::from_sign_qexp_coeff(sign, qExpIn, coeffIn);
        }
        if isZero_bool_128(coeffIn.dw0(), coeffIn.dw1()) {
            return d128_zero(sign, qExpIn);
        }
    }

    if isZero_bool_128(coeffIn.dw0(), coeffIn.dw1()) {
        return finalizeZero_quiet(sign, qExpIn, residueIn);
    }

    finalize_128_nonTrivial_ctxnull(
        sign,
        qExpIn,
        coeffIn,
        residueIn,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}

fn finalize_128_nonTrivial_ctxnull(
    sign: bool,
    qExpIn: i64,
    coeffIn: U128,
    residueIn: Residue,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Step 4: underflow — divert iff range truncation exceeds precision truncation.
    let range_truncation_needed = -6176 - qExpIn;
    let precision_truncation_needed = (digitLen_int_128(coeffIn.dw0(), coeffIn.dw1()) - 34).max(0);
    if range_truncation_needed > precision_truncation_needed {
        return finalizeUnderflowRegion_128_ctxnull(
            sign, qExpIn, coeffIn, residueIn, rounding, ctxnull,
        );
    }

    // Step 5: normalize to <= precision, accumulating residue.
    let mut total_residue = residueIn;
    let mut coeff0 = coeffIn.dw0();
    let mut coeff1 = coeffIn.dw1();
    let mut q_exp = qExpIn;
    if precision_truncation_needed > 0 {
        let qr = div_128_pow10_q128res(coeffIn, precision_truncation_needed);
        coeff0 = qr.quotDw0;
        coeff1 = qr.quotDw1;
        total_residue = residueMerge(qr.residue, total_residue);
        q_exp += precision_truncation_needed;
        verify!("", digitLen_int_128(coeff0, coeff1) == 34);
    }
    verify!("", digitLen_int_128(coeff0, coeff1) <= 34);

    roundAndPack_128_ctxnull(
        sign,
        q_exp,
        coeff0,
        coeff1,
        total_residue,
        rounding,
        ctxnull,
    )
}

fn finalizeZero_ctxnull(
    sign: bool,
    qExp: i64,
    residue: Residue,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    verify!("", qExp <= 6111);
    let z: D128;
    let is_odd = false;
    if residue != RESIDUE_EXACT && needsRoundUp(rounding, sign, is_odd, residue) {
        if qExp < -6176 {
            return finalizeUnderflowRegion_128_ctxnull(
                sign,
                qExp,
                U128(1),
                residue,
                rounding,
                ctxnull,
            );
        } else {
            z = decimalFNZ_64x64(sign, qExp, 1, 0);
        }
    } else {
        z = d128_zero(sign, qExp);
    }
    if residue != RESIDUE_EXACT {
        if let Some(c) = ctxnull {
            return ctxSignalInexact_ctxnull(c, z);
        }
    }
    z
}

/// Overflow saturation, shared with the arithmetic cores: the infinity of the
/// given sign, or the largest finite magnitude when the rounding direction does
/// not overflow to infinity. Signals overflow and inexact when ctxnull is
/// non-nil.
pub(crate) fn finalizeOverflow_ctxnull(
    sign: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let z = if roundingOverflowsToInfinity(rounding, sign) {
        d128_infinity(sign)
    } else {
        maxFiniteMagnitude(sign)
    };
    if let Some(c) = ctxnull {
        return ctxSignalInexactOverflow_ctxnull(c, z);
    }
    z
}

fn finalizeUnderflowRegion_128_ctxnull(
    sign: bool,
    qExp: i64,
    coeff: U128,
    residue: Residue,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // IEEE 754 §7.5 underflow — subnormal region.
    verify!("", qExp < -6176);
    let truncation_needed = -6176 - qExp;
    let digit_len = digitLen_int_128(coeff.dw0(), coeff.dw1());
    if truncation_needed > digit_len {
        return finalizeUnderflowFullySwamped(sign, rounding, ctxnull);
    }
    if truncation_needed == digit_len {
        let scale_residue = residueFromDecadeWithDigitLen_128(coeff.dw0(), coeff.dw1(), digit_len);
        let total_residue = residueMerge(scale_residue, residue);
        return finalizeUnderflowExactBoundary_ctxnull(sign, total_residue, rounding, ctxnull);
    }
    verify!("", truncation_needed > 0 && truncation_needed < digit_len);
    let qr = div_128_pow10_q128res(coeff, truncation_needed);
    let scale_residue = qr.residue;
    let total_residue = residueMerge(scale_residue, residue);
    finalizeSubnormal_ctxnull(
        sign,
        qr.quotDw0,
        qr.quotDw1,
        total_residue,
        rounding,
        ctxnull,
    )
}

fn finalizeUnderflowRegion_256_ctxnull(
    sign: bool,
    qExp: i64,
    u256: U256,
    residue: Residue,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    verify!("", qExp < -6176);
    let truncation_needed = -6176 - qExp;
    let digit_len = digitLen_int_256(u256.dw0, u256.dw1, u256.dw2, u256.dw3);
    if truncation_needed > digit_len {
        return finalizeUnderflowFullySwamped(sign, rounding, ctxnull);
    }
    if truncation_needed == digit_len {
        let scale_residue = residueFromDecadeWithDigitLen_256(u256, digit_len);
        let total_residue = residueMerge(scale_residue, residue);
        return finalizeUnderflowExactBoundary_ctxnull(sign, total_residue, rounding, ctxnull);
    }
    verify!("", truncation_needed > 0 && truncation_needed < digit_len);
    let qr = div_256_pow10_q128res(u256, truncation_needed);
    let scale_residue = qr.residue;
    let total_residue = residueMerge(scale_residue, residue);
    finalizeSubnormal_ctxnull(
        sign,
        qr.quotDw0,
        qr.quotDw1,
        total_residue,
        rounding,
        ctxnull,
    )
}

pub(crate) fn finalizeUnderflowFullySwamped(
    sign: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Fully swamped — zero or min finite, by rounding direction. Always inexact.
    let z = if roundingUnderflowsToZero(rounding, sign) {
        d128_zero(sign, -6176)
    } else {
        minFiniteMagnitude(sign)
    };
    if let Some(c) = ctxnull {
        return ctxSignalInexactUnderflow_ctxnull(c, z);
    }
    z
}

fn finalizeUnderflowExactBoundary_ctxnull(
    sign: bool,
    residue: Residue,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let is_odd = false;
    let z = if needsRoundUp(rounding, sign, is_odd, residue) {
        minFiniteMagnitude(sign)
    } else {
        d128_zero(sign, -6176)
    };
    if let Some(c) = ctxnull {
        return ctxSignalInexactUnderflow_ctxnull(c, z);
    }
    z
}

fn finalizeSubnormal_ctxnull(
    sign: bool,
    coeffDw0: i64,
    coeffDw1: i64,
    residue: Residue,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    verify!("", digitLen_int_128(coeffDw0, coeffDw1) <= 34);
    let mut coeff_t0 = coeffDw0;
    let mut coeff_t1 = coeffDw1;
    let mut q_exp_t = -6176;

    let is_odd = (coeff_t0 & 1) != 0;
    if residue != RESIDUE_EXACT && needsRoundUp(rounding, sign, is_odd, residue) {
        let rounded = add_128_128x128(coeff_t0, coeff_t1, 1, 0);
        coeff_t0 = rounded.dw0();
        coeff_t1 = rounded.dw1();
        // even after scaling down, the round-up might reach 10^34.
        verify!("", cmp_int_128x128_pow10(coeff_t0, coeff_t1, 34) <= 0);
        if cmp_int_128x128_pow10(coeff_t0, coeff_t1, 34) == 0 {
            coeff_t0 = pow10_128_dw0(33);
            coeff_t1 = pow10_128_dw1(33);
            q_exp_t += 1;
        }
    }
    let z = decimalFNZ_64x64(sign, q_exp_t, coeff_t0, coeff_t1);
    // IEEE 754 §7.5: an exact rounded result raises no underflow flag.
    if residue != RESIDUE_EXACT {
        if let Some(c) = ctxnull {
            return ctxSignalInexactUnderflow_ctxnull(c, z);
        }
    }
    z
}

fn roundAndPack_128_ctxnull(
    sign: bool,
    qExpIn: i64,
    coeffDw0: i64,
    coeffDw1: i64,
    totalResidue: Residue,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let mut q_exp = qExpIn;
    let mut coeff0 = coeffDw0;
    let mut coeff1 = coeffDw1;
    verify!("", digitLen_int_128(coeff0, coeff1) <= 34);

    // Step 6: rounding.
    let apply_rounding = totalResidue != RESIDUE_EXACT;
    let is_odd = (coeff0 & 1) != 0;
    if apply_rounding && needsRoundUp(rounding, sign, is_odd, totalResidue) {
        let incremented = add_128_128x128(coeff0, coeff1, 1, 0);
        coeff0 = incremented.dw0();
        coeff1 = incremented.dw1();
        // step 6.2: rollover
        if cmp_int_128x128_pow10(coeff0, coeff1, 34) == 0 {
            coeff0 = pow10_128_dw0(33);
            coeff1 = pow10_128_dw1(33);
            q_exp += 1;
        }
    }

    // Step 7: final bounds.
    verify!("", q_exp >= -6176);
    verify!("", digitLen_int_128(coeff0, coeff1) <= 34);
    if q_exp > 6111 {
        let q_excess = q_exp - 6111;
        if digitLen_int_128(coeff0, coeff1) + q_excess <= 34 {
            return finalizeClamping_128(sign, coeff0, coeff1, q_exp);
        } else {
            return finalizeOverflow_ctxnull(sign, rounding, ctxnull);
        }
    }
    let z = decimalFNZ_64x64(sign, q_exp, coeff0, coeff1);
    if apply_rounding {
        if let Some(c) = ctxnull {
            return ctxSignalInexact_ctxnull(c, z);
        }
    }
    z
}

/// Whether (qExp, coeff) is already a canonical decimal128: coeff < 10^34 and
/// qExp in range.
#[inline(always)]
pub(crate) fn isCanonical34_128(qExp: i64, coeff: U128) -> bool {
    isLt_pow10_34_bool_128(coeff.dw0(), coeff.dw1()) && qExp >= -6176 && qExp <= 6111
}

fn finalizeClamping_128(sign: bool, coeffDw0: i64, coeffDw1: i64, qExp: i64) -> D128 {
    let q_excess = qExp - 6111;
    verify!(
        "",
        q_excess > 0 && q_excess <= 34 - digitLen_int_128(coeffDw0, coeffDw1)
    );

    let coeff_scaled = mulPow10_128_128(coeffDw0, coeffDw1, q_excess);
    verify!(
        "",
        digitLen_int_128(coeff_scaled.dw0(), coeff_scaled.dw1()) <= 34
    );

    // Clamping does not signal: the value is numerically equal.
    decimalFNZ_64x64(sign, 6111, coeff_scaled.dw0(), coeff_scaled.dw1())
}

/// Finalizes a 256-bit wide product (multiply, fma): the 128-bit finalizer when
/// the high half is zero, else the full-width path.
#[inline(always)]
pub(crate) fn finalize_256_ctxnull(
    sign: bool,
    qExpIn: i64,
    u256In: U256,
    residueIn: Residue,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if isZero_bool_128(u256In.dw2, u256In.dw3) {
        finalize_128_ctxnull(
            sign,
            qExpIn,
            fromLoHi_128_64x64(u256In.dw0, u256In.dw1),
            residueIn,
            rounding,
            ctxnull,
        )
    } else {
        finalizeFullWidth_256_ctxnull(sign, qExpIn, u256In, residueIn, rounding, ctxnull)
    }
}

#[inline(never)]
fn finalizeFullWidth_256_ctxnull(
    sign: bool,
    qExpIn: i64,
    u256In: U256,
    residueIn: Residue,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    verify!("", !isZero_bool_128(u256In.dw2, u256In.dw3));

    let range_truncation_needed = -6176 - qExpIn;
    let precision_truncation_needed =
        (digitLen_int_256(u256In.dw0, u256In.dw1, u256In.dw2, u256In.dw3) - 34).max(0);
    if range_truncation_needed > precision_truncation_needed {
        return finalizeUnderflowRegion_256_ctxnull(
            sign, qExpIn, u256In, residueIn, rounding, ctxnull,
        );
    }

    // all 129-bit values have 39 digits, so >= 5 digits of truncation here.
    verify!("", precision_truncation_needed >= 5);
    let qr = div_256_pow10_q128res(u256In, precision_truncation_needed);
    let total_residue = residueMerge(qr.residue, residueIn);
    let q_exp = qExpIn + precision_truncation_needed;
    verify!("", digitLen_int_128(qr.quotDw0, qr.quotDw1) == 34);

    roundAndPack_128_ctxnull(
        sign,
        q_exp,
        qr.quotDw0,
        qr.quotDw1,
        total_residue,
        rounding,
        ctxnull,
    )
}

fn finalizeZero_quiet(sign: bool, qExp: i64, residue: Residue) -> D128 {
    verify!("", qExp <= 6111);
    if residue != RESIDUE_GT_HALF {
        return d128_zero(sign, qExp);
    }
    if qExp >= -6176 {
        return D128::from_sign_qexp_coeff(sign, qExp, U128(1));
    }
    finalizeUnderflowRegion_128_ctxnull(
        sign,
        qExp,
        U128(1),
        residue,
        Round::ROUND_TIES_TO_EVEN,
        None,
    )
}
