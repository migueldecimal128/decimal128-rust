// D48 divide (round-half-even; Swift D48Div.swift, C D48Div.c). Mirrors
// d38_divide: the numerator is scaled so the quotient lands in [10^47, 10^49)
// -- 48 or 49 digits -- and the full U320 quotient goes to d48_finalize_320,
// which scales the 49-digit case down. So the result always has exactly 48
// digits, exact quotients included. The division is the 320/160 MG kernel.

use super::d48::*;
use super::d48_finalize::d48_finalize_320;
use crate::primitive::{U320, divRem_320_160_mg, mulPow10_320, residueFromRemainderDivisor_320};

/// D48 divide (ties-to-even). Mirrors d38_divide: the numerator is scaled so
/// the quotient lands in [10^47, 10^49) -- 48 or 49 digits -- and the full U320
/// quotient goes to d48_finalize_320, which scales the 49-digit case down. So
/// the result always has exactly 48 digits, exact quotients included. The
/// division is the 320/160 MG kernel.
pub(crate) fn d48_divide(x: D48, y: D48) -> D48 {
    verify!("", !d48_isZero(y));
    if d48_isZero(x) {
        return D48_ZERO;
    }
    let z_sign = d48_signFlag(x) != d48_signFlag(y);
    let digit_len_delta = d48_digitLen(x) - d48_digitLen(y);
    let numerator_scale = 48 - digit_len_delta;
    verify!("", numerator_scale > 0);

    // At most 48 + digitLen(y) <= 96 digits: fits U320.
    let scaled_numerator = mulPow10_320(d48_u320(x), numerator_scale);
    let qr = divRem_320_160_mg(scaled_numerator, d48_u160(y));
    let residue = residueFromRemainderDivisor_320(U320::from_u192(qr.rem()), d48_u320(y));

    // x/y = quotient * 10^(qExp(x) - qExp(y) - numeratorScale).
    let q_exp = d48_qExp(x) - d48_qExp(y) - numerator_scale;
    d48_finalize_320(z_sign, q_exp, qr.quot(), residue)
}
