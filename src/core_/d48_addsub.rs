// D48 add/subtract (round-half-even, no flags; Swift D48AddSub.swift, C
// D48AddSub.c). Mirrors d38_addsub: aligns operands by exponent, folding the
// smaller operand's shifted-out digits into a residue, then routes through
// d48_finalize_320. Intermediates are U320.

use super::d48::*;
use super::d48_compare::d48_cmpMag;
use super::d48_finalize::d48_finalize_320;
use super::residue::residueSubtractionInverse;
use crate::primitive::*;

/// D48 add/subtract (ties-to-even, no flags). Mirrors D38AddSub: aligns
/// operands by exponent, folding the smaller operand's shifted-out digits into a
/// residue, then routes through d48_finalize_320. Intermediates are U320.
pub(crate) fn d48_add(x: D48, y: D48) -> D48 {
    // A zero operand must short-circuit: the alignment paths would shift the
    // non-zero operand down and shred its precision.
    if d48_isZero(y) {
        return x;
    }
    if d48_isZero(x) {
        return y;
    }
    if x.qExpAndSignBit == y.qExpAndSignBit {
        return d48_addAlignedLikeSign(x, y);
    }
    if d48_qExp(x) == d48_qExp(y) {
        return d48_addAlignedUnlikeSign(x, y);
    }
    if d48_signFlag(x) == d48_signFlag(y) {
        return d48_addUnalignedLikeSign(x, y);
    }
    d48_addUnalignedUnlikeSign(x, y)
}

pub(crate) fn d48_subtract(x: D48, y: D48) -> D48 {
    d48_add(x, d48_negated(y))
}

fn d48_addAlignedLikeSign(x: D48, y: D48) -> D48 {
    let sum = add_320_320x320(d48_u320(x), d48_u320(y));
    if cmp_int_320_pow10(sum, 48) < 0 {
        return d48_fromQExpAndSignBit_160(x.qExpAndSignBit, sum.to_u192());
    }
    d48_finalize_320(d48_signFlag(x), d48_qExp(x), sum, RESIDUE_EXACT)
}

fn d48_addAlignedUnlikeSign(x: D48, y: D48) -> D48 {
    verify!("", d48_qExp(x) == d48_qExp(y));
    verify!("", d48_signFlag(x) != d48_signFlag(y));
    let xc = d48_u320(x);
    let yc = d48_u320(y);
    let c = cmp_int_320x320(xc, yc);
    if c == 0 {
        return D48_ZERO;
    }
    let swap = c < 0; // |x| < |y|: flip the sign
    let diff = if swap {
        sub_320_320x320(yc, xc)
    } else {
        sub_320_320x320(xc, yc)
    };
    d48_fromQExpAndSignBit_160(x.qExpAndSignBit ^ (swap as i32), diff.to_u192())
}

#[inline(never)]
fn d48_addUnalignedLikeSign(x: D48, y: D48) -> D48 {
    verify!("", d48_digitLen(x) <= 48 && d48_digitLen(y) <= 48);
    verify!("", d48_qExp(x) != d48_qExp(y));
    verify!("", d48_signFlag(x) == d48_signFlag(y));

    let (m, n) = if d48_qExp(x) > d48_qExp(y) {
        (x, y)
    } else {
        (y, x)
    };
    let m_q = d48_qExp(m);
    let n_q = d48_qExp(n);
    let m_digit_len = d48_digitLen(m);
    let n_digit_len = d48_digitLen(n);
    let q_delta = m_q - n_q;
    verify!("", q_delta > 0);
    let headroom = 48 - m_digit_len;
    let shift_left = headroom.min(q_delta);
    let mut z = mulPow10_320(d48_u320(m), shift_left);
    let q_align = m_q - shift_left;
    let shift_right = q_align - n_q;
    let residue: Residue;
    if shift_right == 0 {
        verify!("", shift_left > 0);
        z = add_320_320x320(z, d48_u320(n));
        residue = RESIDUE_EXACT;
    } else if shift_right > n_digit_len {
        residue = if d48_isZero(n) {
            RESIDUE_EXACT
        } else {
            RESIDUE_LT_HALF
        };
    } else if shift_right == n_digit_len {
        // n drops entirely: its residue against 10^nDigitLen (<= 10^48).
        residue = residueFromRemainderPow10_320(d48_u320(n), n_digit_len);
    } else {
        let qr = divPow10_q320res(d48_u320(n), shift_right);
        residue = qr.residue;
        z = add_320_320x320(z, qr.quot());
    }
    d48_finalize_320(d48_signFlag(m), q_align, z, residue)
}

fn d48_addUnalignedUnlikeSign(x: D48, y: D48) -> D48 {
    verify!("", d48_qExp(x) != d48_qExp(y));
    verify!("", d48_signFlag(x) != d48_signFlag(y));
    let cmp = d48_cmpMag(x, y);
    if cmp > 0 {
        return d48_subMagUnalignedFnzFnz(d48_signFlag(x), x, y);
    } else if cmp < 0 {
        return d48_subMagUnalignedFnzFnz(d48_signFlag(y), y, x);
    }
    D48_ZERO
}

/// |m| - |s| with sign zSign, for qExp(m) != qExp(s) and |m| > |s|.
pub(crate) fn d48_subMagUnalignedFnzFnz(zSign: bool, m: D48, s: D48) -> D48 {
    verify!("", d48_qExp(m) != d48_qExp(s));
    verify!("", d48_cmpMag(m, s) > 0);
    let m_q = d48_qExp(m);
    let mc = d48_u320(m);
    let m_digit_len = digitLen_320(mc);
    let s_q = d48_qExp(s);
    let sc = d48_u320(s);
    let s_digit_len = digitLen_320(sc);
    let gap = m_q - s_q;

    if gap < 0 {
        // |m| > |s| but qExp(m) < qExp(s): scale s up to m's qExp (exact, fits).
        let diff = sub_320_320x320(mc, mulPow10_320(sc, -gap));
        verify!("", cmp_int_320_pow10(diff, 48) < 0);
        return d48_fromSignQExp_160(zSign, m_q, diff.to_u192());
    }

    verify!("", m_digit_len <= 48);
    verify!("", s_digit_len <= 48);
    let headroom_with_guard = 1 + 48 - m_digit_len;
    let shift_m_left = gap.min(headroom_with_guard);
    let mut z = mulPow10_320(mc, shift_m_left);

    let q_align = m_q - shift_m_left;
    let shift_s_right = q_align - s_q;
    verify!("", shift_s_right >= 0);

    let residue: Residue;
    if shift_s_right == 0 {
        z = sub_320_320x320(z, sc);
        residue = RESIDUE_EXACT;
    } else if shift_s_right >= s_digit_len {
        if shift_s_right > s_digit_len {
            residue = RESIDUE_GT_HALF;
        } else {
            // s drops entirely: its residue against 10^sDigitLen (<= 10^48).
            residue = residueSubtractionInverse(residueFromRemainderPow10_320(sc, s_digit_len));
        }
        verify!("", residue != RESIDUE_EXACT);
        z = sub_320_320x320(z, U320::from_dw0(1));
    } else {
        let qr = divPow10_q320res(sc, shift_s_right);
        z = sub_320_320x320(z, qr.quot());
        residue = residueSubtractionInverse(qr.residue);
        if qr.residue != RESIDUE_EXACT {
            z = sub_320_320x320(z, U320::from_dw0(1));
        }
    }
    d48_finalize_320(zSign, q_align, z, residue)
}
