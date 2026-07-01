// D38 add/subtract: aligned/unaligned, like/unlike sign paths, with residue
// accounting for the truncated tail and finalize38 rounding.

use super::*;
use crate::primitive::*;

pub(crate) fn d38_add(x: D38, y: D38) -> D38 {
    // A zero operand short-circuits: the alignment paths treat it as a value at
    // its qExp, so a far-exponent zero would shred the other operand.
    if (d38_isZero(y)) {
        return x;
    }
    if (d38_isZero(x)) {
        return y;
    }
    if (x.qExpAndSignBit == y.qExpAndSignBit) {
        return addAlignedLikeSign(x, y);
    }
    if (d38_qExp(x) == d38_qExp(y)) {
        return addAlignedUnlikeSign(x, y);
    }
    if (d38_signFlag(x) == d38_signFlag(y)) {
        return addUnalignedLikeSign(x, y);
    }
    return addUnalignedUnlikeSign(x, y);
}

pub(crate) fn d38_subtract(x: D38, y: D38) -> D38 {
    return d38_add(x, d38_negated(y));
}

fn addAlignedLikeSign(x: D38, y: D38) -> D38 {
    let sum = add_128_128x128(x.coeffLo64, x.coeffHi64, y.coeffLo64, y.coeffHi64);
    if (cmp_int_128x128_pow10(sum.dw0(), sum.dw1(), 38) < 0) {
        return D38::from_raw(x.qExpAndSignBit, sum.dw0(), sum.dw1());
    }
    return finalize38_128(d38_signFlag(x), d38_qExp(x), sum, RESIDUE_EXACT);
}

fn addAlignedUnlikeSign(x: D38, y: D38) -> D38 {
    verify!("", d38_qExp(x) == d38_qExp(y));
    verify!("", d38_signFlag(x) != d38_signFlag(y));
    let ds = subAbs_d128swap_128x128(x.coeffLo64, x.coeffHi64, y.coeffLo64, y.coeffHi64);
    if (isZero_bool_128(ds.diff128().dw0(), ds.diff128().dw1())) {
        return D38_ZERO;
    }
    // swapped means |x| < |y|: flip the sign.
    return D38::from_raw(x.qExpAndSignBit ^ (ds.swap as i32), ds.diffDw0, ds.diffDw1);
}

#[inline(never)]
fn addUnalignedLikeSign(x: D38, y: D38) -> D38 {
    verify!("", d38_digitLen(x) <= 38 && d38_digitLen(y) <= 38);
    verify!("", d38_qExp(x) != d38_qExp(y));
    verify!("", d38_signFlag(x) == d38_signFlag(y));

    let m: D38;
    let n: D38;
    if (d38_qExp(x) > d38_qExp(y)) {
        m = x;
        n = y;
    } else {
        m = y;
        n = x;
    }
    let m_q = d38_qExp(m);
    let n_q = d38_qExp(n);
    let m_digit_len = d38_digitLen(m);
    let n_digit_len = d38_digitLen(n);
    let q_delta = m_q - n_q;
    verify!("", q_delta > 0);
    let headroom = 38 - m_digit_len;
    let shift_left = headroom.min(q_delta);
    let mut z_u128 = mulPow10_128_128(m.coeffLo64, m.coeffHi64, shift_left);
    let q_align = m_q - shift_left;
    let shift_right = q_align - n_q;
    let residue: Residue;
    if (shift_right == 0) {
        verify!("", shift_left > 0);
        z_u128 = add_128_128x128(z_u128.dw0(), z_u128.dw1(), n.coeffLo64, n.coeffHi64);
        residue = RESIDUE_EXACT;
    } else if (shift_right > n_digit_len) {
        if (d38_isZero(n)) {
            residue = RESIDUE_EXACT;
        } else {
            residue = RESIDUE_LT_HALF;
        }
    } else if (shift_right == n_digit_len) {
        let n_u128 = d38_u128(n);
        residue = residueFromDecadeWithDigitLen_128(n_u128.dw0(), n_u128.dw1(), n_digit_len);
    } else {
        let qr = div_128_pow10_q128res(d38_u128(n), shift_right);
        let q = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
        residue = qr.residue;
        z_u128 = add_128_128x128(z_u128.dw0(), z_u128.dw1(), q.dw0(), q.dw1());
    }
    return finalize38_128(d38_signFlag(m), q_align, z_u128, residue);
}

fn addUnalignedUnlikeSign(x: D38, y: D38) -> D38 {
    verify!("", d38_qExp(x) != d38_qExp(y));
    verify!("", d38_signFlag(x) != d38_signFlag(y));
    let cmp = cmpMagD38(x, y);
    return if (cmp > 0) {
        subMagUnalignedFnzFnz(d38_signFlag(x), x, y)
    } else if (cmp < 0) {
        subMagUnalignedFnzFnz(d38_signFlag(y), y, x)
    } else {
        D38_ZERO
    };
}

pub(crate) fn subMagUnalignedFnzFnz(zSign: bool, m: D38, s: D38) -> D38 {
    verify!("", d38_qExp(m) != d38_qExp(s));
    verify!("", cmpMagD38(m, s) > 0);
    let m_q = d38_qExp(m);
    let m_u128 = d38_u128(m);
    let m_digit_len = digitLen_int_128(m_u128.dw0(), m_u128.dw1());
    let s_q = d38_qExp(s);
    let s_u128 = d38_u128(s);
    let s_digit_len = digitLen_int_128(s_u128.dw0(), s_u128.dw1());
    let gap = m_q - s_q;

    if (gap < 0) {
        // |m| > |s| but qExp(m) < qExp(s): scale s up to m's qExp using U256.
        let s_scaled = mulPow10_256_128(s_u128.dw0(), s_u128.dw1(), -gap);
        let diff = sub_256_256x256(
            m_u128.dw0(),
            m_u128.dw1(),
            0,
            0,
            s_scaled.dw0,
            s_scaled.dw1,
            s_scaled.dw2,
            s_scaled.dw3,
        );
        verify!("", isZero_bool_128(diff.dw2, diff.dw3));
        verify!("", diff.lo() < POW10_38().0);
        return D38::from_sign_qexp(zSign, m_q, diff.dw0, diff.dw1);
    }

    verify!("", m_digit_len <= 38);
    verify!("", s_digit_len <= 38);
    let headroom_with_guard = 1 + 38 - m_digit_len;
    let shift_m_left = gap.min(headroom_with_guard);
    let mut z_coeff = mulPow10_256_128(m_u128.dw0(), m_u128.dw1(), shift_m_left);

    let q_align = m_q - shift_m_left;
    let shift_s_right = q_align - s_q;
    verify!("", shift_s_right >= 0);

    let residue: Residue;
    if (shift_s_right == 0) {
        z_coeff = sub_256_256x256(
            z_coeff.dw0,
            z_coeff.dw1,
            z_coeff.dw2,
            z_coeff.dw3,
            s_u128.dw0(),
            s_u128.dw1(),
            0,
            0,
        );
        residue = RESIDUE_EXACT;
    } else if (shift_s_right >= s_digit_len) {
        if (shift_s_right > s_digit_len) {
            residue = RESIDUE_GT_HALF;
        } else {
            residue = residueSubtractionInverse(residueFromDecadeWithDigitLen_128(
                s_u128.dw0(),
                s_u128.dw1(),
                s_digit_len,
            ));
        }
        verify!("", residue != RESIDUE_EXACT);
        z_coeff = sub_256_256x256(
            z_coeff.dw0,
            z_coeff.dw1,
            z_coeff.dw2,
            z_coeff.dw3,
            1,
            0,
            0,
            0,
        );
    } else {
        let qr = div_128_pow10_q128res(s_u128, shift_s_right);
        let t = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
        let residue_t = qr.residue;
        z_coeff = sub_256_256x256(
            z_coeff.dw0,
            z_coeff.dw1,
            z_coeff.dw2,
            z_coeff.dw3,
            t.dw0(),
            t.dw1(),
            0,
            0,
        );
        residue = residueSubtractionInverse(residue_t);
        if (residue_t != RESIDUE_EXACT) {
            z_coeff = sub_256_256x256(
                z_coeff.dw0,
                z_coeff.dw1,
                z_coeff.dw2,
                z_coeff.dw3,
                1,
                0,
                0,
                0,
            );
        }
    }
    return finalize38_256(zSign, q_align, z_coeff, residue);
}
