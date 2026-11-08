// Fused multiply-add in the D38 domain: round38(x*y + c) with a SINGLE
// round-half-even (no flags, no rounding mode) — the Horner step of the Pade
// transcendental kernels. The wide-add core targets 38 digits and finalizes via
// d38_finalize_256; intermediates never exceed 77 digits (< U256 max).

use super::*;
use crate::primitive::*;

pub(crate) fn d38_fma(x: D38, y: D38, c: D38) -> D38 {
    let prod = mul_256_128x128(x.coeffLo64, x.coeffHi64, y.coeffLo64, y.coeffHi64);
    if isZero_bool_128(prod.dw0 | prod.dw1, prod.dw2 | prod.dw3) {
        return c; // x*y == 0  ->  result is exactly c
    }
    let prod_sign = d38_signFlag(x) != d38_signFlag(y);
    let prod_q = d38_qExp(x).wrapping_add(d38_qExp(y));
    if d38_isZero(c) {
        return d38_finalize_256(prod_sign, prod_q, prod, RESIDUE_EXACT);
    }
    d38_addWide(
        prod_sign,
        prod_q,
        prod,
        d38_signFlag(c),
        d38_qExp(c),
        U256::from_lo(d38_u128(c).0),
    )
}

/// Adds two wide signed values (sign, qExp, <=76-digit U256) and rounds the sum
/// to a 38-digit D38 (round-half-even). Shared with the exp range reduction.
pub(crate) fn d38_addWide(
    prodSign: bool,
    prodQ: i64,
    prodCoeff: U256,
    cSign: bool,
    cQ: i64,
    cCoeff: U256,
) -> D38 {
    // m = side with the larger qExp; n = the other.
    let m_sign: bool;
    let m_q: i64;
    let m_coeff: U256;
    let n_sign: bool;
    let n_q: i64;
    let n_coeff: U256;
    if prodQ >= cQ {
        m_sign = prodSign;
        m_q = prodQ;
        m_coeff = prodCoeff;
        n_sign = cSign;
        n_q = cQ;
        n_coeff = cCoeff;
    } else {
        m_sign = cSign;
        m_q = cQ;
        m_coeff = cCoeff;
        n_sign = prodSign;
        n_q = prodQ;
        n_coeff = prodCoeff;
    }
    if m_sign == n_sign {
        return d38_addWideLikeSign(m_sign, m_q, m_coeff, n_q, n_coeff);
    }
    d38_addWideUnlikeSign(m_sign, m_q, m_coeff, n_sign, n_q, n_coeff)
}

// D38_EXACT_ALIGN_DIGITS bounds how far m may be scaled up so that alignment is exact.
// Both operands are then below 10^76 (callers pass at most 76-digit coefficients),
// so their sum is below 2*10^76 < 2^256.
const D38_EXACT_ALIGN_DIGITS: i64 = 76;

// |m| + |n| >= |m|; no cancellation. If scaling m by the whole exponent gap keeps it
// within D38_EXACT_ALIGN_DIGITS, the alignment is exact and d38_finalize_256 does the
// only divide. Otherwise m is scaled toward 38 digits and n is aligned down (its
// truncated tail captured as residue).
fn d38_addWideLikeSign(sign: bool, mQ: i64, mCoeff: U256, nQ: i64, nCoeff: U256) -> D38 {
    let q_delta = mQ - nQ;
    verify!("", q_delta >= 0);
    let m_digit_len = digitLen_int_256(mCoeff.dw0, mCoeff.dw1, mCoeff.dw2, mCoeff.dw3);
    let mut shift_left = q_delta;
    if q_delta > D38_EXACT_ALIGN_DIGITS - m_digit_len {
        shift_left = q_delta.min((38 - m_digit_len).max(0));
    }

    let m_aligned = if shift_left == 0 {
        mCoeff
    } else {
        mulPow10_256_256(mCoeff.dw0, mCoeff.dw1, mCoeff.dw2, mCoeff.dw3, shift_left)
    };
    let q_align = mQ - shift_left;
    let gap = q_align - nQ;
    verify!("", gap >= 0);

    let qr = div_256_pow10_checked_q256res(nCoeff, gap);
    let n_aligned = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
    let coeff_sum = add_256_256x256(
        m_aligned.dw0,
        m_aligned.dw1,
        m_aligned.dw2,
        m_aligned.dw3,
        n_aligned.dw0,
        n_aligned.dw1,
        n_aligned.dw2,
        n_aligned.dw3,
    );
    d38_finalize_256(sign, q_align, coeff_sum, qr.residue)
}

// Opposite signs: magnitude subtraction with possible cancellation. Extra
// headroom preserves precision; the n-side residue inverts when |m| >= |n|.
fn d38_addWideUnlikeSign(
    mSign: bool,
    mQ: i64,
    mCoeff: U256,
    nSign: bool,
    nQ: i64,
    nCoeff: U256,
) -> D38 {
    let q_delta = mQ - nQ;
    verify!("", q_delta >= 0);
    let m_digit_len = digitLen_int_256(mCoeff.dw0, mCoeff.dw1, mCoeff.dw2, mCoeff.dw3);
    // Shift m left to full U256 capacity (77 digits): exact subtraction (gap==0)
    // exactly when cancellation can matter.
    let headroom = (77 - m_digit_len).max(0);
    let shift_left = q_delta.min(headroom);

    let m_aligned = if shift_left == 0 {
        mCoeff
    } else {
        mulPow10_256_256(mCoeff.dw0, mCoeff.dw1, mCoeff.dw2, mCoeff.dw3, shift_left)
    };
    let q_align = mQ - shift_left;
    let gap = q_align - nQ;
    verify!("", gap >= 0);

    let qr = div_256_pow10_checked_q256res(nCoeff, gap);
    let n_aligned = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
    let residue = qr.residue;

    let ds = subAbs_d256swap_256x256(
        m_aligned.dw0,
        m_aligned.dw1,
        m_aligned.dw2,
        m_aligned.dw3,
        n_aligned.dw0,
        n_aligned.dw1,
        n_aligned.dw2,
        n_aligned.dw3,
    );
    let diff = ds.diff256();
    if diff == U256::zero() && residue == RESIDUE_EXACT {
        return D38_ZERO;
    }
    if ds.swap {
        // |n| > |m|: result takes n's sign; m was exact, no inversion.
        return d38_finalize_256(nSign, q_align, diff, residue);
    }
    // |m| >= |n|: a non-exact n-residue means diff is one ULP too large by a
    // sub-ULP amount — decrement and invert the residue.
    if residue == RESIDUE_EXACT {
        return d38_finalize_256(mSign, q_align, diff, RESIDUE_EXACT);
    }
    let one = U256::one();
    let dec = sub_256_256x256(
        diff.dw0, diff.dw1, diff.dw2, diff.dw3, one.dw0, one.dw1, one.dw2, one.dw3,
    );
    d38_finalize_256(mSign, q_align, dec, residueSubtractionInverse(residue))
}
