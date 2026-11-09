// D48 fused multiply-add (round-half-even): x*y + c in one rounding step (Swift
// D48Fma.swift, C D48Fma.c). The product is an exact U320 (<= 96 digits);
// d48_addWide aligns it against c and rounds once. Sizing
// (D48ZigPrototypeWorkOrder.md §2): the like-sign sum stays < 10^96, the
// unlike-sign shift fills U320 to 96 digits. No exact-alignment shortcut (R-6:
// Swift measured no gain).

use super::d48::*;
use super::d48_finalize::d48_finalize_320;
use super::residue::residueSubtractionInverse;
use crate::primitive::*;

fn d48_addWideLikeSign(sign: bool, m_q: i64, m_coeff: U320, n_q: i64, n_coeff: U320) -> D48 {
    let q_delta = m_q - n_q;
    verify!("", q_delta >= 0);
    let m_digit_len = digitLen_320(m_coeff);
    let headroom = (48 - m_digit_len).max(0);
    let shift_left = q_delta.min(headroom);

    let m_aligned = if shift_left == 0 {
        m_coeff
    } else {
        mulPow10_320(m_coeff, shift_left)
    };
    let q_align = m_q - shift_left;
    let gap = q_align - n_q;
    verify!("", gap >= 0);

    let qr = divPow10_checked_q320res(n_coeff, gap);
    let coeff_sum = add_320_320x320(m_aligned, qr.quot()); // < 10^96 (sizing §2)
    d48_finalize_320(sign, q_align, coeff_sum, qr.residue)
}

fn d48_addWideUnlikeSign(
    m_sign: bool,
    m_q: i64,
    m_coeff: U320,
    n_sign: bool,
    n_q: i64,
    n_coeff: U320,
) -> D48 {
    let q_delta = m_q - n_q;
    verify!("", q_delta >= 0);
    let m_digit_len = digitLen_320(m_coeff);
    // Shift m left as far as U320 capacity (96 digits) allows: exact when
    // cancellation can matter.
    let headroom = (96 - m_digit_len).max(0);
    let shift_left = q_delta.min(headroom);

    let m_aligned = if shift_left == 0 {
        m_coeff
    } else {
        mulPow10_320(m_coeff, shift_left)
    };
    let q_align = m_q - shift_left;
    let gap = q_align - n_q;
    verify!("", gap >= 0);

    let qr = divPow10_checked_q320res(n_coeff, gap);
    let n_aligned = qr.quot();
    let residue = qr.residue;

    let c = cmp_int_320x320(m_aligned, n_aligned);
    if (c == 0) && (residue == RESIDUE_EXACT) {
        return D48_ZERO;
    }
    if c < 0 {
        // |n| > |m|: the result takes n's sign; m was exact, no inversion.
        return d48_finalize_320(
            n_sign,
            q_align,
            sub_320_320x320(n_aligned, m_aligned),
            residue,
        );
    }
    let diff = sub_320_320x320(m_aligned, n_aligned);
    // |m| >= |n|: the result takes m's sign; a non-exact n-residue means diff is
    // one ULP too large by a sub-ULP amount -- decrement and invert the residue.
    if residue == RESIDUE_EXACT {
        return d48_finalize_320(m_sign, q_align, diff, RESIDUE_EXACT);
    }
    d48_finalize_320(
        m_sign,
        q_align,
        sub_320_320x320(diff, U320::from_dw0(1)),
        residueSubtractionInverse(residue),
    )
}

/// prod + c for an exact wide product (sign, qExp, U320 coefficient) and a
/// value c, rounded once. Also exp's range reduction x - n*ln10 (Phase 4).
pub(crate) fn d48_addWide(
    prod_sign: bool,
    prod_q: i64,
    prod_coeff: U320,
    c_sign: bool,
    c_q: i64,
    c_coeff: U320,
) -> D48 {
    // m = the side with the larger qExp; n = the other.
    if prod_q >= c_q {
        if prod_sign == c_sign {
            return d48_addWideLikeSign(prod_sign, prod_q, prod_coeff, c_q, c_coeff);
        }
        return d48_addWideUnlikeSign(prod_sign, prod_q, prod_coeff, c_sign, c_q, c_coeff);
    }
    if prod_sign == c_sign {
        return d48_addWideLikeSign(c_sign, c_q, c_coeff, prod_q, prod_coeff);
    }
    d48_addWideUnlikeSign(c_sign, c_q, c_coeff, prod_sign, prod_q, prod_coeff)
}

pub(crate) fn d48_fma(x: D48, y: D48, c: D48) -> D48 {
    let prod = mul_320_192x192(d48_u160(x), d48_u160(y));
    if prod.is_zero() {
        return c; // x*y == 0: the result is exactly c
    }
    let prod_sign = d48_signFlag(x) != d48_signFlag(y);
    let prod_q = d48_qExp(x).wrapping_add(d48_qExp(y));
    if d48_isZero(c) {
        return d48_finalize_320(prod_sign, prod_q, prod, RESIDUE_EXACT);
    }
    d48_addWide(
        prod_sign,
        prod_q,
        prod,
        d48_signFlag(c),
        d48_qExp(c),
        d48_u320(c),
    )
}
