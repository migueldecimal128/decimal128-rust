// IEEE 754 add. `d128_add_rnd_ctxnull` is the general body; the `_tte` (bare), `_rnd`,
// and `_ctx` forms are thin specializations of it (rounding/ctx folded in). Its fast
// entry returns directly, with no rounding and no flags, for the same sign, the same
// exponent and coefficients that each fit in 64 bits; every other case tail-calls
// the out-of-line `d128_add_slow_rnd_ctxnull`. Subtract reaches the shared
// `addFnzFnz_rnd_ctxnull` for its aligned magnitude-add subcase.

use super::*;
use crate::primitive::*;

#[inline(always)]
pub(crate) fn d128_add_tte(x: D128, y: D128) -> D128 {
    d128_add_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None)
}
#[inline(always)]
pub(crate) fn d128_add_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    d128_add_rnd_ctxnull(x, y, rnd, None)
}
#[inline(always)]
pub(crate) fn d128_add_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_add_rnd_ctxnull(x, y, ctx.round, Some(ctx))
}

// Fast entry: same sign and exponent, and both coefficients below 2^64,
// returns directly (no rounding, no flags). Every other case tail-calls the
// out-of-line d128_add_slow_rnd_ctxnull.
#[inline(always)]
pub(crate) fn d128_add_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // The slow entry is #[inline(never)]; this body stays tiny and inlines (via
    // _tte/_rnd/_ctx) into the operator.
    // One test: (xHi ^ yHi) | xHi << 15 == 0 holds exactly when the high words
    // are equal (same qExp and sign) and hold no coefficient bits, which also
    // excludes the non-finite values (their coefficient bits are set).
    if ((x.ubdHi64 ^ y.ubdHi64) | (x.ubdHi64 << 15)) == 0 {
        // The sum is below 2^65, so canonical; its carry goes into x's high
        // word, whose qExp and sign carry through unchanged.
        let sum = add_128_128x128(x.ubdLo64, x.ubdHi64, y.ubdLo64, 0);
        return D128::new(sum.dw0(), sum.dw1());
    }
    d128_add_slow_rnd_ctxnull(x, y, rounding, ctxnull)
}

/// Slow entry: the non-finite, zero, and general finite-nonzero cases. Kept out
/// of line so the fast entry stays small.
#[inline(never)]
pub(crate) fn d128_add_slow_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Aligned operands whose coefficients sum below 2^112, ahead of the cold
    // ladder. hi49_sum fitting in 48 bits proves BOTH operands finite (nonfinite
    // coefficients are >= 10^34, whose bit 48 is set). The same sign adds the
    // two-word coefficients; otherwise the signs differ and the magnitudes
    // subtract. Both coefficients are canonical and unscaled, so the
    // difference is < 10^34 and packs raw; swapped means |x| < |y|, and the
    // result takes the larger magnitude's sign. Mirror of the subtract slow
    // entry's first test.
    let x_hi49 = d128_hi49(x);
    let y_hi49 = d128_hi49(y);
    let hi49_sum = x_hi49.wrapping_add(y_hi49);
    if ushr_64_64(hi49_sum, 48) == 0 && d128_qExp(x) == d128_qExp(y) {
        if d128_qExpAndSignBit(x) == d128_qExpAndSignBit(y) {
            // Same sign, coefficients of up to 112 bits: the two-word sum.
            // hi49_sum < 2^48, so the sum never carries into the qExp field and
            // x's qExp and sign carry through in its high word.
            let sum = add_128_128x128(x.ubdLo64, x.ubdHi64, y.ubdLo64, y_hi49);
            return D128::new(sum.dw0(), sum.dw1());
        }
        verify!("", d128_signFlag(x) != d128_signFlag(y));
        let ds = subAbs_d128swap_128x128(x.ubdLo64, x_hi49, y.ubdLo64, y_hi49);
        if isZero_bool_128(ds.diff128().dw0(), ds.diff128().dw1()) {
            return d128_zero(rounding == Round::ROUND_TOWARD_NEGATIVE, d128_qExp(x));
        }
        let result_qexp_and_sign = d128_qExpAndSignBit(x) ^ (ds.swap as i64);
        return D128::from_qexpsign_coeff(result_qexp_and_sign, ds.diff128());
    }
    if d128_isNonFinite(x) || d128_isNonFinite(y) {
        return addNonFinite_rnd_ctxnull(x, y, ctxnull);
    }
    if d128_isZER(x) {
        if d128_isZER(y) {
            let result_sign = (d128_signFlag(x) && d128_signFlag(y))
                || (d128_signFlag(x) != d128_signFlag(y)
                    && rounding == Round::ROUND_TOWARD_NEGATIVE);
            return d128_zero(result_sign, d128_qExp(x).min(d128_qExp(y)));
        }
        return preferMinimumQExp_exact(y, d128_qExp(x));
    }
    if d128_isZER(y) {
        return preferMinimumQExp_exact(x, d128_qExp(y));
    }
    addFnzFnz_rnd_ctxnull(x, y, rounding, ctxnull)
}

// Finite-nonzero + finite-nonzero add core: nearly aligned operands are
// aligned exactly, the rest go to the unaligned kernels. Subtract delegates
// here through subtract(x, y) = add(x, negate(y)), so it is module-internal
// rather than file-private.
#[inline(never)]
pub(crate) fn addFnzFnz_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // pub(crate) (was file-private) so d128_arith_sub.rs's negate-and-add path can
    // reach it.
    let q_aligned = d128_qExp(x).min(d128_qExp(y));
    let abs_x_shift = d128_qExp(x) - q_aligned; // one is zero
    let abs_y_shift = d128_qExp(y) - q_aligned; // one is zero
    if abs_x_shift + abs_y_shift <= 4 {
        // nearly aligned — align without overflowing the 128-bit coefficient.
        let x_coeff_aligned = if abs_x_shift == 0 {
            d128_u128(x)
        } else {
            mulPow10_128_128(x.ubdLo64, d128_hi49(x), abs_x_shift)
        };
        let y_coeff_aligned = if abs_y_shift == 0 {
            d128_u128(y)
        } else {
            mulPow10_128_128(y.ubdLo64, d128_hi49(y), abs_y_shift)
        };

        let result_sign: bool;
        let result_coeff: U128;
        if d128_signFlag(x) == d128_signFlag(y) {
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
            if isZero_bool_128(ds.diff128().dw0(), ds.diff128().dw1()) {
                return d128_zero(rounding == Round::ROUND_TOWARD_NEGATIVE, q_aligned);
            }
            result_sign = d128_signFlag(x) != ds.swap;
            result_coeff = ds.diff128();
        }
        if isLt_pow10_34_bool_128(result_coeff.dw0(), result_coeff.dw1()) {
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
    if d128_signFlag(x) == d128_signFlag(y) {
        addFnzFnzUnalignedLikeSign_rnd_ctxnull(x, y, rounding, ctxnull)
    } else {
        addFnzFnzUnalignedUnlikeSign_rnd_ctxnull(x, y, rounding, ctxnull)
    }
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
    if x_q > y_q {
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
    let mut z_coeff = if shift_left == 0 {
        d128_u128(m)
    } else {
        mulPow10_128_128(m.ubdLo64, d128_hi49(m), shift_left)
    };
    let q_align = m_q - shift_left;
    let shift_right = q_align - n_q;
    // MQ FAST TAIL: gap fully absorbed into m's headroom (shift_right == 0), so n
    // already sits at the result scale and, being the same sign, its coefficient
    // simply adds. The sum is EXACT: skip the div-by-zero and residue finalize.
    if shift_right == 0 {
        let n_coeff = d128_u128(n);
        let sum = add_128_128x128(z_coeff.dw0(), z_coeff.dw1(), n_coeff.dw0(), n_coeff.dw1());
        if isLt_pow10_34_bool_128(sum.dw0(), sum.dw1()) {
            return D128::from_sign_qexp_coeff(d128_signFlag(m), q_align, sum);
        }
        return finalize_128_ctxnull(
            d128_signFlag(m),
            q_align,
            sum,
            RESIDUE_EXACT,
            rounding,
            ctxnull,
        );
    }
    // Fully Swamped fast path: n lies strictly below the result's least-
    // significant digit (shift_right > digitLen(n)), so its whole value is a
    // strictly-less-than-half sticky residue and adds nothing to the coefficient.
    // This is the dominant (~95%) far case; skip the wide divide and the add.
    // Output is identical to the divide path, which returns quot=0 / RESIDUE_LT_HALF.
    // (Borderline Swamped — shift_right == digitLen(n) — is NOT taken here: its
    // residue is leading-digit-derived, so it falls through to the divide path.)
    if shift_right >= 35 || shift_right > d128_digitLen(n) {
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
    finalizeAddSubFnz_128_ctxnull(
        d128_signFlag(m),
        q_align,
        z_coeff,
        residue,
        rounding,
        ctxnull,
    )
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
    if cmp > 0 {
        subMagUnalignedFnzFnz_rnd_ctxnull(d128_signFlag(x), x, y, rounding, ctxnull)
    } else if cmp < 0 {
        subMagUnalignedFnzFnz_rnd_ctxnull(d128_signFlag(y), y, x, rounding, ctxnull)
    } else {
        d128_zero(
            rounding == Round::ROUND_TOWARD_NEGATIVE,
            d128_qExp(x).min(d128_qExp(y)),
        )
    }
}

fn addNonFinite_rnd_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    // at least one is Infinite
    verify!("", d128_isINF(x) || d128_isINF(y));
    if d128_isFIN(x) {
        return y;
    }
    if d128_isFIN(y) {
        return x;
    }
    if d128_signFlag(x) == d128_signFlag(y) {
        return x;
    }
    ctxSignalInvalidOperation_ctxnull(
        ctxnull,
        InvalidCause::MAGNITUDE_SUBTRACTION_OF_INFINITIES,
        D128_QNAN0,
    )
}

// MARK: - Shared helpers

/// Lowers x's exponent toward otherExp by scaling its coefficient up into the
/// free digits, exactly (the value is unchanged). Returns x unchanged when
/// there is no headroom or otherExp >= qExp(x). Shared with fma.
pub(crate) fn preferMinimumQExp_exact(x: D128, otherExp: i64) -> D128 {
    let x_sign = d128_signFlag(x);
    let x_q = d128_qExp(x);
    let x_coeff = d128_u128(x);
    let delta = x_q - otherExp;
    if delta <= 0 {
        return x;
    }
    let headroom = (34 - d128_digitLen(x)).max(0);
    if headroom == 0 {
        return x;
    }
    let exp_room = x_q + 6176;
    let shift_left = headroom.min(delta).min(exp_room);
    let z_coeff = if shift_left == 0 {
        x_coeff
    } else {
        mulPow10_128_128(x_coeff.dw0(), x_coeff.dw1(), shift_left)
    };
    let z_q = x_q - shift_left;
    verify!("", isCanonical34_128(z_q, z_coeff));
    D128::from_sign_qexp_coeff(x_sign, z_q, z_coeff)
}
