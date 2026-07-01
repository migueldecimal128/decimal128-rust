// D38 division (round-half-even, no flags), targeting 38 digits. Scales the
// numerator so the quotient carries a full 38-39 digits, takes the U256 quotient
// from u256DivRem128, and lets finalize38_256 scale the 39-digit case back down.

use super::d38::{D38, D38_ZERO, d38_digitLen, d38_isZero, d38_qExp, d38_signFlag};
use super::d38_finalize::finalize38_256;
use super::u256_div::u256DivRem128;
use crate::primitive::{U256, mulPow10_256_128, residueFromRemainderDivisor_128};

pub(crate) fn d38_divide(x: D38, y: D38) -> D38 {
    verify!("", !d38_isZero(y));
    if (d38_isZero(x)) {
        return D38_ZERO;
    }
    let z_sign = d38_signFlag(x) != d38_signFlag(y);
    let digit_len_delta = d38_digitLen(x) - d38_digitLen(y);
    let numerator_scale = 38 - digit_len_delta;
    verify!("", numerator_scale > 0);

    // Scale x's coefficient so the quotient carries a full 38-39 digits.
    let scaled_numerator = mulPow10_256_128(x.coeffLo64, x.coeffHi64, numerator_scale);
    let y_u128 = super::d38::d38_u128(y);
    let qr = u256DivRem128(scaled_numerator, y_u128);
    let quot = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
    let residue = residueFromRemainderDivisor_128(qr.remDw0, qr.remDw1, y_u128.dw0(), y_u128.dw1());

    // x/y = quotient * 10^(qExp(x) - qExp(y) - numeratorScale).
    let q_exp = d38_qExp(x) - d38_qExp(y) - numerator_scale;
    return finalize38_256(z_sign, q_exp, quot, residue);
}
