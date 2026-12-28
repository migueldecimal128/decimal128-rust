// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754 subtract. Subtraction is add-with-negated-y after its own aligned fast
// path: `d128_subtract_rnd_ctxnull` is the general body under the `_tte`, `_rnd` and
// `_ctx` forms. The aligned magnitude-add subcase delegates to add's
// `addFnzFnz_rnd_ctxnull`; the unaligned magnitude-subtract kernel
// `subMagUnalignedFnzFnz_rnd_ctxnull` lives here, and add's unlike-sign path reaches it
// too.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

/// The ties-to-even subtract without a context: d128_add_tte with y's sign flipped
/// (x - y = x + (-y)). One exponent, opposite signs, coefficients of one word: the sum
/// of the magnitudes and its carry into x's high word, inline in the caller.
/// Everything else goes to d128_subtract_slow_tte (GoUbdKernelGapWorkOrder.md L4, L5).
#[inline(always)]
pub(crate) fn d128_subtract_tte(x: D128, y: D128) -> D128 {
    if ((x.ubdHi64 ^ y.ubdHi64 ^ (1i64 << 49)) | (x.ubdHi64 << 15)) == 0 {
        let (lo, c) = add64(x.ubdLo64 as u64, y.ubdLo64 as u64, 0);
        return D128::new(lo as i64, x.ubdHi64 + c as i64);
    }
    d128_subtract_slow_tte(x, y)
}

/// The ties-to-even subtract past its first path: the word paths of add's shared body
/// addSub_slow_tte with y's sign flipped, in a frameless leaf. Everything else goes on
/// to d128_subtract_rest_tte.
#[inline(never)]
pub(crate) fn d128_subtract_slow_tte(x: D128, y: D128) -> D128 {
    addSub_slow_tte(x, y, true)
}

/// The ties-to-even subtract past its word paths, in one frame: add's shared body
/// addSub_rest_tte with y's sign flipped.
#[inline(never)]
pub(crate) fn d128_subtract_rest_tte(x: D128, y: D128) -> D128 {
    addSub_rest_tte(x, y, true)
}
#[inline(always)]
pub(crate) fn d128_subtract_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    d128_subtract_rnd_ctxnull(x, y, rnd, None)
}
#[inline(always)]
pub(crate) fn d128_subtract_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_subtract_rnd_ctxnull(x, y, ctx.round, Some(ctx))
}

// Fast entry: same sign and exponent, and both coefficients below 2^64 (an
// effective subtraction), returns directly unless the difference is zero. A
// zero difference, and every other case, tail-calls the out-of-line
// d128_subtract_slow_rnd_ctxnull.
#[inline(always)]
pub(crate) fn d128_subtract_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // The slow entry is #[inline(never)]; this body stays tiny and inlines (via
    // _tte/_rnd/_ctx) into the operator. Add's one-test guard: same qExp, same
    // sign, no coefficient bits in either high word.
    if ((x.ubdHi64 ^ y.ubdHi64) | (x.ubdHi64 << 15)) == 0 {
        // The two-word difference's high dword is all ones exactly when the
        // low words borrow (|y| > |x|): it is the mask that negates the
        // difference and flips the sign. A zero difference goes to the slow
        // entry, since its sign depends on the rounding direction.
        let diff = sub_128_128x128(x.ubdLo64, 0, y.ubdLo64, 0);
        if diff.dw0() != 0 {
            let borrow_mask = diff.dw1();
            return D128::new(
                (diff.dw0() ^ borrow_mask).wrapping_sub(borrow_mask),
                x.ubdHi64 ^ (borrow_mask & (1i64 << 49)),
            );
        }
    }
    if rounding == Round::ROUND_TIES_TO_EVEN && ctxnull.is_none() {
        // A caller whose rounding direction is a variable: ties to even without a
        // context takes d128_subtract_tte. Its inline test (one exponent, opposite
        // signs) is not the one above, and its word paths assume that test missed.
        return d128_subtract_tte(x, y);
    }
    if rounding == Round::ROUND_05_UP {
        // Checked here, not in the slow entry, so that entry stays as it was.
        return d128_subtract05Up_ctxnull(x, y, ctxnull);
    }
    d128_subtract_slow_rnd_ctxnull(x, y, rounding, ctxnull)
}

/// Slow entry: NaN operands, then everything else the fast entry did not
/// resolve, through add's non-finite, zero and finite-nonzero paths with y
/// negated (subtract(x, y) = add(x, negate(y))).
#[inline(never)]
pub(crate) fn d128_subtract_slow_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Aligned operands whose coefficients sum below 2^112, ahead of the cold
    // ladder. hi49_sum < 2^48 proves both operands finite (non-finite
    // coefficients are >= 10^34, whose bit 48 is set). Opposite signs add the
    // magnitudes; same signs subtract them unless the difference is zero.
    let x_hi49 = d128_hi49(x);
    let y_hi49 = d128_hi49(y);
    let hi49_sum = x_hi49.wrapping_add(y_hi49);
    if ushr_64_64(hi49_sum, 48) == 0 && d128_qExp(x) == d128_qExp(y) {
        if d128_qExpAndSignBit(x) != d128_qExpAndSignBit(y) {
            // Opposite signs: magnitude addition; x's qExp and sign carry through.
            let sum = add_128_128x128(x.ubdLo64, x.ubdHi64, y.ubdLo64, y_hi49);
            return D128::new(sum.dw0(), sum.dw1());
        }
        let ds = subAbs_d128swap_128x128(x.ubdLo64, x_hi49, y.ubdLo64, y_hi49);
        if !isZero_bool_128(ds.diff128().dw0(), ds.diff128().dw1()) {
            let result_qexp_and_sign = d128_qExpAndSignBit(x) ^ (ds.swap as i64);
            return D128::from_qexpsign_coeff(result_qexp_and_sign, ds.diff128());
        }
    }
    // The NaN, non-finite, zero and general cases.
    if d128_isNaN(x) || d128_isNaN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    let y_neg = d128_negate(y);
    if d128_isNotFinite(x) || d128_isNotFinite(y_neg) || d128_isZero(x) || d128_isZero(y_neg) {
        return d128_add_rnd_ctxnull(x, y_neg, rounding, ctxnull);
    }
    addFnzFnz_rnd_ctxnull(x, y_neg, rounding, ctxnull)
}

pub(crate) fn subMagUnalignedFnzFnz_rnd_ctxnull(
    zSign: bool,
    m: D128,
    s: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    verify!("", d128_isFiniteNonzero(m) && d128_isFiniteNonzero(s));
    verify!("", d128_qExp(m) != d128_qExp(s));
    verify!("", cmpMagFnzFnz(m, s) > 0);
    let m_q = d128_qExp(m);
    let m_coeff = d128_u128(m);
    let m_digit_len = digitLen_int_128(m_coeff.dw0(), m_coeff.dw1());
    let s_q = d128_qExp(s);
    let s_coeff = d128_u128(s);
    let mut s_digit_len = -1;
    let gap = m_q - s_q;
    if gap < 0 {
        // |m| > |s| but qExp(m) < qExp(s): scale s up and subtract.
        let prod = mulPow10_128_128(s_coeff.dw0(), s_coeff.dw1(), -gap);
        let diff = sub_128_128x128(m_coeff.dw0(), m_coeff.dw1(), prod.dw0(), prod.dw1());
        return finalize_128_ctxnull(zSign, m_q, diff, RESIDUE_EXACT, rounding, ctxnull);
    }
    verify!("", m_digit_len <= 34);

    let headroom = 34 - m_digit_len;
    // MQ FAST TAIL (magnitude subtraction): gap fully absorbed into m's headroom
    // (gap <= headroom), so s already sits at the result scale and m*10^gap - s is
    // EXACT — no guard digit, no divide, no residue. diff < 10^34 because |m| > |s|
    // and m*10^gap has <= 34 digits; result exponent s_q is the preferred (minimum)
    // exponent for an exact subtraction.
    if gap <= headroom {
        let m_scaled = mulPow10_128_128(m_coeff.dw0(), m_coeff.dw1(), gap);
        let diff = sub_128_128x128(m_scaled.dw0(), m_scaled.dw1(), s_coeff.dw0(), s_coeff.dw1());
        if isLt_pow10_34_bool_128(diff.dw0(), diff.dw1()) {
            return D128::from_sign_qexp_coeff(zSign, s_q, diff);
        }
        return finalize_128_ctxnull(zSign, s_q, diff, RESIDUE_EXACT, rounding, ctxnull);
    }

    // Fully + Borderline Swamped fast path, at 34-digit (headroom) scale. s lies at
    // or below the result's least-significant digit, contributing only a sub-ULP
    // residue (quot = 0): the result is m filled to 34 digits, minus a borrow for
    // the subtracted residue. No guard, no divide, no trim.
    //   - Fully Swamped (shift_s34 > s_digit_len): residue strictly LT_HALF.
    //   - Borderline    (shift_s34 == s_digit_len): residue is leading-digit-derived.
    // EXCEPTION: when m filled to 34 digits is exactly 10^33, the borrow drops a
    // digit and the exact result needs a finer exponent the 34-digit alignment
    // cannot represent (e.g. 1 - 77e-36 -> 34 nines one decade finer). That case
    // alone routes to the guard path below.
    let shift_m34 = gap.min(headroom);
    let q_align34 = m_q - shift_m34;
    let shift_s34 = q_align34 - s_q;
    let mut is_swamped = shift_s34 >= 35;
    if !is_swamped {
        s_digit_len = digitLen_int_128(s_coeff.dw0(), s_coeff.dw1());
        is_swamped = shift_s34 >= s_digit_len;
    }
    if is_swamped {
        let m_scaled = if shift_m34 == 0 {
            m_coeff
        } else {
            mulPow10_128_128(m_coeff.dw0(), m_coeff.dw1(), shift_m34)
        };
        if cmp_int_128x128_pow10(m_scaled.dw0(), m_scaled.dw1(), 33) != 0 {
            // not 10^33
            let raw = if shift_s34 >= 35 || shift_s34 > s_digit_len {
                RESIDUE_LT_HALF
            } else {
                residueFromDecadeWithDigitLen_128(s_coeff.dw0(), s_coeff.dw1(), s_digit_len)
            };
            let z = sub_128_128x128(m_scaled.dw0(), m_scaled.dw1(), 1, 0);
            return finalizeSwampedFnz_128_ctxnull(
                zSign,
                q_align34,
                z,
                residueSubtractionInverse(raw),
                rounding,
                ctxnull,
            );
        }
        // m_scaled == 10^33: fall through to the guard path.
    }

    // Power-of-ten swamped (the 10^33 exception) and partial overlap: keep the
    // guard digit. Partial can cancel leading digits; the 10^33 case needs the
    // finer exponent the guard provides.
    let headroom_with_guard = 1 + headroom;
    let shift_m_left = gap.min(headroom_with_guard);

    let q_align = m_q - shift_m_left;
    let shift_s_right = q_align - s_q;
    verify!("", shift_s_right >= 0);

    let mut z_coeff = mulPow10_128_128(m_coeff.dw0(), m_coeff.dw1(), shift_m_left);
    // Swamped fast path: s lies strictly below the result's least-significant
    // digit, so its whole value is a strictly-less-than-half sticky residue.
    // The subtraction borrow inverts that to strictly-greater-than-half with a
    // -1 on the coefficient. Identical to the divide path's quot=0 outcome.
    if s_digit_len == -1 {
        s_digit_len = digitLen_int_128(s_coeff.dw0(), s_coeff.dw1());
    }
    if shift_s_right > s_digit_len {
        let z = sub_128_128x128(z_coeff.dw0(), z_coeff.dw1(), 1, 0);
        return finalizeAddSubFnz_128_ctxnull(
            zSign,
            q_align,
            z,
            residueSubtractionInverse(RESIDUE_LT_HALF),
            rounding,
            ctxnull,
        );
    }
    let qr = div_128_pow10_checked_q128res(s_coeff, shift_s_right);
    let t = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
    let raw_residue = qr.residue;
    z_coeff = sub_128_128x128(z_coeff.dw0(), z_coeff.dw1(), t.dw0(), t.dw1());
    let residue: Residue;
    if raw_residue == RESIDUE_EXACT {
        residue = RESIDUE_EXACT;
    } else {
        residue = residueSubtractionInverse(raw_residue);
        z_coeff = sub_128_128x128(z_coeff.dw0(), z_coeff.dw1(), 1, 0);
    }
    finalizeAddSubFnz_128_ctxnull(zSign, q_align, z_coeff, residue, rounding, ctxnull)
}

/// The round-05up route for subtract (round05_up.rs): toward zero, then fix the last
/// digit.
#[inline(never)]
pub(crate) fn d128_subtract05Up_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
    let t = d128_subtract_slow_rnd_ctxnull(x, y, Round::ROUND_TOWARD_ZERO, Some(&tz));
    round05Up_finish_ctxnull(t, &tz, ctxnull)
}
