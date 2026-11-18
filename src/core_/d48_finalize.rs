// Round a (sign, qExp, coefficient, residue) into a 48-digit D48 (round-half-
// even): one entry over U320 (Swift D48Finalize.swift, C D48Finalize.c), where
// D38 has d38_finalize_128 and d38_finalize_256.

use super::d48::{D48, D48_ZERO, d48_fromSignQExp_160};
use super::residue::residueMerge;
use crate::primitive::{
    Quot320Residue, RESIDUE_GT_HALF, RESIDUE_HALF, Residue, U320, add_320_320x64, digitLen_320,
    divPow10_q320res, divPow10_q320res_320_recipmul_1, divPow10_q320res_320_recipmul_47,
    divPow10_q320res_320_recipmul_48,
};

// 10^47 and 10^48 as literals (D-4): the carry check and the carry result;
// every other power of ten is read at its width.
const D48_POW10_47: U320 = U320::new(
    0x5986_8000_0000_0000,
    0xB4A0_5BC8_A8A4_DE84_u64 as i64,
    0x1184_27B3,
    0,
    0,
);
const D48_POW10_48: U320 = U320::new(
    0x7F41_0000_0000_0000,
    0x0E43_95D6_9670_B12B,
    0xAF29_8D05,
    0,
    0,
);

#[inline(always)]
fn roundsHalfEven(residue: Residue, coeff: U320) -> bool {
    (residue == RESIDUE_GT_HALF) || ((residue == RESIDUE_HALF) && ((coeff.dw0 & 1) != 0))
}

/// Round a < 10^48 coefficient by `residue`; a carry to 10^48 rescales to
/// 10^47 at qExp + 1.
#[inline(always)]
fn d48_scaleDownTail(sign: bool, qExp: i64, coeff: U320, residue: Residue) -> D48 {
    verify!("", coeff < D48_POW10_48);
    let candidate = if roundsHalfEven(residue, coeff) {
        add_320_320x64(coeff, 1)
    } else {
        coeff
    };
    if candidate < D48_POW10_48 {
        if candidate.is_zero() {
            return D48_ZERO;
        }
        return d48_fromSignQExp_160(sign, qExp, candidate.to_u192());
    }
    // Round pushed us to == 10^48: scale down by 10 (exact).
    verify!("", candidate == D48_POW10_48);
    d48_fromSignQExp_160(sign, qExp.wrapping_add(1), D48_POW10_47.to_u192())
}

/// Rounds (sign, qExp, coefficient, residue) into a 48-digit D48
/// (ties-to-even): one entry over U320, where D38 has d38_finalize_128 and
/// _256.
pub(crate) fn d48_finalize_320(sign: bool, qExp: i64, coeff: U320, residue: Residue) -> D48 {
    let digit_len = digitLen_320(coeff);
    if digit_len <= 48 {
        return d48_scaleDownTail(sign, qExp, coeff, residue);
    }
    let q_delta = digit_len - 48;
    // Fast paths for the common drops (Swift Phase 5 fix 2): products of two
    // 48-digit values have 95-96 digits; divide quotients 49.
    let qr: Quot320Residue = if q_delta == 48 {
        divPow10_q320res_320_recipmul_48(coeff)
    } else if q_delta == 47 {
        divPow10_q320res_320_recipmul_47(coeff)
    } else if q_delta == 1 {
        divPow10_q320res_320_recipmul_1(coeff)
    } else {
        divPow10_q320res(coeff, q_delta)
    };
    let total_residue = residueMerge(qr.residue, residue);
    d48_scaleDownTail(sign, qExp.wrapping_add(q_delta), qr.quot(), total_residue)
}
