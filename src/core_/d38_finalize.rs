// D38 finalize: reduce a 128- or 256-bit product to <= 38 digits (the D38
// intermediate precision), rounding ties-to-even and merging residues.

use super::d38::{D38, D38_ZERO};
use super::div_pow10::div_256_pow10_q128res;
use super::residue::residueMerge;
use crate::primitive::{
    POW10_38, RESIDUE_GT_HALF, RESIDUE_HALF, Residue, U128, U256, add_128_128x128,
    cmp_int_128x128_pow10, digitLen_int_256, div1e1_q128res_128_magic, fromLoHi_128_64x64,
    isZero_bool_128, pow10_128_dw0, pow10_128_dw1,
};

pub(crate) fn finalize38_128(sign: bool, qExp: i64, u128: U128, residue: Residue) -> D38 {
    if (cmp_int_128x128_pow10(u128.dw0(), u128.dw1(), 38) < 0) {
        let round_up: i64 =
            if (residue == RESIDUE_GT_HALF || (residue == RESIDUE_HALF && (u128.dw0() & 1) != 0)) {
                1
            } else {
                0
            };
        let rounded = add_128_128x128(u128.dw0(), u128.dw1(), round_up, 0);
        if (isZero_bool_128(rounded.dw0(), rounded.dw1())) {
            return D38_ZERO;
        }
        if (cmp_int_128x128_pow10(rounded.dw0(), rounded.dw1(), 38) < 0) {
            return D38::from_sign_qexp(sign, qExp, rounded.dw0(), rounded.dw1());
        }
        verify!("", rounded == POW10_38());
        return D38::from_sign_qexp(
            sign,
            qExp.wrapping_add(1),
            pow10_128_dw0(37),
            pow10_128_dw1(37),
        );
    }
    // u128 >= POW10_38: scale down by 10, merging residues.
    let qr = div1e1_q128res_128_magic(u128.dw0(), u128.dw1());
    let scaled_residue = qr.residue;
    let total_residue = residueMerge(scaled_residue, residue);
    return scaleDownTailD38(
        sign,
        qExp.wrapping_add(1),
        qr.quotDw0,
        qr.quotDw1,
        total_residue,
    );
}

pub(crate) fn finalize38_256(sign: bool, qExp: i64, u256: U256, residue: Residue) -> D38 {
    if (isZero_bool_128(u256.dw2, u256.dw3)) {
        return finalize38_128(sign, qExp, fromLoHi_128_64x64(u256.dw0, u256.dw1), residue);
    }
    let digit_len = digitLen_int_256(u256.dw0, u256.dw1, u256.dw2, u256.dw3);
    let q_delta = digit_len - 38;
    verify!("", q_delta > 0);
    let qr = div_256_pow10_q128res(u256, q_delta);
    let scaled_residue = qr.residue;
    let total_residue = residueMerge(scaled_residue, residue);
    return scaleDownTailD38(
        sign,
        qExp.wrapping_add(q_delta),
        qr.quotDw0,
        qr.quotDw1,
        total_residue,
    );
}

fn scaleDownTailD38(sign: bool, qExp: i64, u128Dw0: i64, u128Dw1: i64, residue: Residue) -> D38 {
    let round_up: i64 =
        if (residue == RESIDUE_GT_HALF || (residue == RESIDUE_HALF && (u128Dw0 & 1) != 0)) {
            1
        } else {
            0
        };
    let candidate = add_128_128x128(u128Dw0, u128Dw1, round_up, 0);
    if (cmp_int_128x128_pow10(candidate.dw0(), candidate.dw1(), 38) < 0) {
        if (isZero_bool_128(candidate.dw0(), candidate.dw1())) {
            return D38_ZERO;
        }
        return D38::from_sign_qexp(sign, qExp, candidate.dw0(), candidate.dw1());
    }
    verify!("", candidate == POW10_38());
    // Round pushed us to == POW10_38: scale down by 10 (exact).
    return D38::from_sign_qexp(
        sign,
        qExp.wrapping_add(1),
        pow10_128_dw0(37),
        pow10_128_dw1(37),
    );
}
