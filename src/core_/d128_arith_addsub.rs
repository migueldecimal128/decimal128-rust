// D128 add / subtract. `_rnd_ctxnull` are the general bodies; `_tte`/`_rnd`/
// `_ctx` are thin specializations. Aligned fast paths avoid rounding entirely;
// the general paths align coefficients, accumulate residue, and finalize.

use super::*;
use crate::primitive::*;

#[inline(never)]
pub(crate) fn d128_add_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let x_hi49 = d128_hi49(x);
    let y_hi49 = d128_hi49(y);
    let hi49_sum = x_hi49.wrapping_add(y_hi49);
    if (ushr_64_64(hi49_sum, 48) == 0 && d128_qExpAndSignBit(x) == d128_qExpAndSignBit(y)) {
        // Same sign and exponent; sum fits in 112 bits (+ carry). No rounding.
        let coeff_sum = add_128_128x128(x.ubdLo64, x_hi49, y.ubdLo64, y_hi49);
        return D128::from_qexpsign_coeff(d128_qExpAndSignBit(x), coeff_sum);
    }
    if (d128_isNonFinite(x) || d128_isNonFinite(y)) {
        return addNonFinite_rnd_ctxnull(x, y, ctxnull);
    }
    if (d128_isZER(x)) {
        if (d128_isZER(y)) {
            let result_sign = (d128_signFlag(x) && d128_signFlag(y))
                || (d128_signFlag(x) != d128_signFlag(y) && rounding == Round::TOWARD_NEGATIVE);
            return d128_zero(result_sign, d128_qExp(x).min(d128_qExp(y)));
        }
        return preferMinimumQExp_exact(y, d128_qExp(x));
    }
    if (d128_isZER(y)) {
        return preferMinimumQExp_exact(x, d128_qExp(y));
    }
    return addFnzFnz_rnd_ctxnull(x, y, rounding, ctxnull);
}

pub(crate) fn d128_add_tte(x: D128, y: D128) -> D128 {
    return d128_add_rnd_ctxnull(x, y, Round::TIES_TO_EVEN, None);
}
pub(crate) fn d128_add_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    return d128_add_rnd_ctxnull(x, y, rnd, None);
}
pub(crate) fn d128_add_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    return d128_add_rnd_ctxnull(x, y, ctx.round, Some(ctx));
}

#[inline(never)]
fn addFnzFnz_rnd_ctxnull(x: D128, y: D128, rounding: Round, ctxnull: Option<&Context>) -> D128 {
    let q_aligned = d128_qExp(x).min(d128_qExp(y));
    let abs_x_shift = d128_qExp(x) - q_aligned; // one is zero
    let abs_y_shift = d128_qExp(y) - q_aligned; // one is zero
    if (abs_x_shift + abs_y_shift <= 4) {
        // nearly aligned — align without overflowing the 128-bit coefficient.
        let x_coeff_aligned = if (abs_x_shift == 0) {
            d128_u128(x)
        } else {
            mulPow10_128_128(x.ubdLo64, d128_hi49(x), abs_x_shift)
        };
        let y_coeff_aligned = if (abs_y_shift == 0) {
            d128_u128(y)
        } else {
            mulPow10_128_128(y.ubdLo64, d128_hi49(y), abs_y_shift)
        };

        let result_sign: bool;
        let result_coeff: U128;
        if (d128_signFlag(x) == d128_signFlag(y)) {
            result_sign = d128_signFlag(x);
            result_coeff = add_128_128x128(
                x_coeff_aligned.dw0(),
                x_coeff_aligned.dw1(),
                y_coeff_aligned.dw0(),
                y_coeff_aligned.dw1(),
            );
        } else {
            let ds = subAbs_d128swap_128x128(
                x_coeff_aligned.dw0(),
                x_coeff_aligned.dw1(),
                y_coeff_aligned.dw0(),
                y_coeff_aligned.dw1(),
            );
            if (isZero_bool_128(ds.diff128().dw0(), ds.diff128().dw1())) {
                return d128_zero(rounding == Round::TOWARD_NEGATIVE, q_aligned);
            }
            result_sign = d128_signFlag(x) != ds.swap;
            result_coeff = ds.diff128();
        }
        if (isLt_pow10_34_bool_128(result_coeff.dw0(), result_coeff.dw1())) {
            return D128::from_sign_qexp_coeff(result_sign, q_aligned, result_coeff);
        }
        return finalize_128_ctxnull(
            result_sign,
            q_aligned,
            result_coeff,
            RESIDUE_EXACT,
            rounding,
            ctxnull,
        );
    }
    // unaligned
    return if (d128_signFlag(x) == d128_signFlag(y)) {
        addFnzFnzUnalignedLikeSign_rnd_ctxnull(x, y, rounding, ctxnull)
    } else {
        addFnzFnzUnalignedUnlikeSign_rnd_ctxnull(x, y, rounding, ctxnull)
    };
}

// MARK: - Subtract

#[inline(never)]
pub(crate) fn d128_subtract_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let x_hi49 = d128_hi49(x);
    let y_hi49 = d128_hi49(y);
    let hi49_sum = x_hi49.wrapping_add(y_hi49);
    if (ushr_64_64(hi49_sum, 48) == 0 && d128_qExp(x) == d128_qExp(y)) {
        if (d128_qExpAndSignBit(x) != d128_qExpAndSignBit(y)) {
            let coeff_sum = add_128_128x128(x.ubdLo64, x_hi49, y.ubdLo64, y_hi49);
            return D128::from_qexpsign_coeff(d128_qExpAndSignBit(x), coeff_sum);
        }
        let ds = subAbs_d128swap_128x128(x.ubdLo64, x_hi49, y.ubdLo64, y_hi49);
        if (!isZero_bool_128(ds.diff128().dw0(), ds.diff128().dw1())) {
            let result_qexp_and_sign = d128_qExpAndSignBit(x) ^ (ds.swap as i64);
            return D128::from_qexpsign_coeff(result_qexp_and_sign, ds.diff128());
        }
    }
    if (d128_isNAN(x) || d128_isNAN(y)) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    let y_neg = d128_negate(y);
    if (d128_isNonFinite(x) || d128_isNonFinite(y_neg) || d128_isZER(x) || d128_isZER(y_neg)) {
        return d128_add_rnd_ctxnull(x, y_neg, rounding, ctxnull);
    }
    return addFnzFnz_rnd_ctxnull(x, y_neg, rounding, ctxnull);
}

pub(crate) fn d128_subtract_tte(x: D128, y: D128) -> D128 {
    return d128_subtract_rnd_ctxnull(x, y, Round::TIES_TO_EVEN, None);
}
pub(crate) fn d128_subtract_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    return d128_subtract_rnd_ctxnull(x, y, rnd, None);
}
pub(crate) fn d128_subtract_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    return d128_subtract_rnd_ctxnull(x, y, ctx.round, Some(ctx));
}

#[inline(never)]
fn addFnzFnzUnalignedLikeSign_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let x_q = d128_qExp(x);
    let y_q = d128_qExp(y);
    verify!("", x_q != y_q);
    verify!("", d128_signFlag(x) == d128_signFlag(y));

    let m: D128;
    let n: D128;
    let m_q: i64;
    let n_q: i64;
    if (x_q > y_q) {
        m = x;
        n = y;
        m_q = x_q;
        n_q = y_q;
    } else {
        m = y;
        n = x;
        m_q = y_q;
        n_q = x_q;
    }
    let m_digit_len = d128_digitLen(m);
    let q_delta = m_q - n_q;
    verify!("", q_delta > 0);
    let headroom = 34 - m_digit_len;
    let shift_left = headroom.max(0).min(q_delta);
    let mut z_coeff = if (shift_left == 0) {
        d128_u128(m)
    } else {
        mulPow10_128_128(m.ubdLo64, d128_hi49(m), shift_left)
    };
    let q_align = m_q - shift_left;
    let shift_right = q_align - n_q;
    // Fully Swamped fast path: n lies strictly below the result's least-
    // significant digit (shift_right > digitLen(n)), so its whole value is a
    // strictly-less-than-half sticky residue and adds nothing to the coefficient.
    // This is the dominant (~95%) far case; skip the wide divide and the add.
    // Output is identical to the divide path, which returns quot=0 / RESIDUE_LT_HALF.
    // (Borderline Swamped — shift_right == digitLen(n) — is NOT taken here: its
    // residue is leading-digit-derived, so it falls through to the divide path.)
    if (shift_right >= 35 || shift_right > d128_digitLen(n)) {
        // z_coeff is m filled to <= 34 digits (< 10^34, nonzero); take the
        // specialized no-trim Fully Swamped entry. The discarded n is strictly
        // less than half a ULP, so the residue is LT_HALF.
        return finalizeSwampedFnz_128_ctxnull(
            d128_signFlag(m),
            q_align,
            z_coeff,
            RESIDUE_LT_HALF,
            rounding,
            ctxnull,
        );
    }
    let qr = div_128_pow10_checked_q128res(d128_u128(n), shift_right);
    let q = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
    let residue = qr.residue;
    z_coeff = add_128_128x128(z_coeff.dw0(), z_coeff.dw1(), q.dw0(), q.dw1());
    return finalizeAddSubFnz_128_ctxnull(
        d128_signFlag(m),
        q_align,
        z_coeff,
        residue,
        rounding,
        ctxnull,
    );
}

fn addFnzFnzUnalignedUnlikeSign_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    verify!("", d128_qExp(x) != d128_qExp(y));
    verify!("", d128_signFlag(x) != d128_signFlag(y));
    let cmp = cmpMagFnzFnz(x, y);
    return if (cmp > 0) {
        subMagUnalignedFnzFnz_rnd_ctxnull(d128_signFlag(x), x, y, rounding, ctxnull)
    } else if (cmp < 0) {
        subMagUnalignedFnzFnz_rnd_ctxnull(d128_signFlag(y), y, x, rounding, ctxnull)
    } else {
        d128_zero(
            rounding == Round::TOWARD_NEGATIVE,
            d128_qExp(x).min(d128_qExp(y)),
        )
    };
}

fn addNonFinite_rnd_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if (d128_isNAN(x) || d128_isNAN(y)) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    // at least one is Infinite
    verify!("", d128_isINF(x) || d128_isINF(y));
    if (d128_isFIN(x)) {
        return y;
    }
    if (d128_isFIN(y)) {
        return x;
    }
    if (d128_signFlag(x) == d128_signFlag(y)) {
        return x;
    }
    return ctxSignalInvalidOperation_ctxnull(
        ctxnull,
        InvalidCause::MAGNITUDE_SUBTRACTION_OF_INFINITIES,
    );
}

// MARK: - Shared helpers

pub(crate) fn preferMinimumQExp_exact(x: D128, otherExp: i64) -> D128 {
    let x_sign = d128_signFlag(x);
    let x_q = d128_qExp(x);
    let x_coeff = d128_u128(x);
    let delta = x_q - otherExp;
    if (delta <= 0) {
        return x;
    }
    let headroom = (34 - d128_digitLen(x)).max(0);
    if (headroom == 0) {
        return x;
    }
    let exp_room = x_q + 6176;
    let shift_left = headroom.min(delta).min(exp_room);
    let z_coeff = if (shift_left == 0) {
        x_coeff
    } else {
        mulPow10_128_128(x_coeff.dw0(), x_coeff.dw1(), shift_left)
    };
    let z_q = x_q - shift_left;
    verify!("", isCanonical34_128(z_q, z_coeff));
    return D128::from_sign_qexp_coeff(x_sign, z_q, z_coeff);
}

pub(crate) fn subMagUnalignedFnzFnz_rnd_ctxnull(
    zSign: bool,
    m: D128,
    s: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    verify!("", d128_isFNZ(m) && d128_isFNZ(s));
    verify!("", d128_qExp(m) != d128_qExp(s));
    verify!("", cmpMagFnzFnz(m, s) > 0);
    let m_q = d128_qExp(m);
    let m_coeff = d128_u128(m);
    let m_digit_len = digitLen_int_128(m_coeff.dw0(), m_coeff.dw1());
    let s_q = d128_qExp(s);
    let s_coeff = d128_u128(s);
    let mut s_digit_len = -1;
    let gap = m_q - s_q;
    if (gap < 0) {
        // |m| > |s| but qExp(m) < qExp(s): scale s up and subtract.
        let prod = mulPow10_128_128(s_coeff.dw0(), s_coeff.dw1(), -gap);
        let diff = sub_128_128x128(m_coeff.dw0(), m_coeff.dw1(), prod.dw0(), prod.dw1());
        return finalize_128_ctxnull(zSign, m_q, diff, RESIDUE_EXACT, rounding, ctxnull);
    }
    verify!("", m_digit_len <= 34);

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
    let headroom = 34 - m_digit_len;
    let shift_m34 = gap.min(headroom);
    let q_align34 = m_q - shift_m34;
    let shift_s34 = q_align34 - s_q;
    let mut is_swamped = shift_s34 >= 35;
    if (!is_swamped) {
        s_digit_len = digitLen_int_128(s_coeff.dw0(), s_coeff.dw1());
        is_swamped = shift_s34 >= s_digit_len;
    }
    if (is_swamped) {
        let m_scaled = if (shift_m34 == 0) {
            m_coeff
        } else {
            mulPow10_128_128(m_coeff.dw0(), m_coeff.dw1(), shift_m34)
        };
        if (cmp_int_128x128_pow10(m_scaled.dw0(), m_scaled.dw1(), 33) != 0) {
            // not 10^33
            let raw = if (shift_s34 >= 35 || shift_s34 > s_digit_len) {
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
    if (s_digit_len == -1) {
        s_digit_len = digitLen_int_128(s_coeff.dw0(), s_coeff.dw1());
    }
    if (shift_s_right > s_digit_len) {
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
    if (raw_residue == RESIDUE_EXACT) {
        residue = RESIDUE_EXACT;
    } else {
        residue = residueSubtractionInverse(raw_residue);
        z_coeff = sub_128_128x128(z_coeff.dw0(), z_coeff.dw1(), 1, 0);
    }
    return finalizeAddSubFnz_128_ctxnull(zSign, q_align, z_coeff, residue, rounding, ctxnull);
}
