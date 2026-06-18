// Range-Recip-Mul-Pow10 (RRMP10) — the CORE strategy layer of the D16 split:
// the digitLen range demands and the digitLen->pIndex lookup choice. The kernels
// and tables live in the primitive layer; direction semantics live in round.rs.
// Index 0 of RRMP10_PARAMS is a reserved "no entry" sentinel.

use crate::primitive::{
    Quot128Residue, Quot256Residue, U128, U256, digitLen_int_128, digitLen_int_256,
    divPow10_q128res_128_rrmp10, divPow10_q128res_256_rrmp10, rrmp10Lookup128, rrmp10Lookup256_34,
    rrmp10Lookup256_38,
};
use crate::verify::{demand, impossible};

pub(crate) const RRMP10_Q_MIN_128: i64 = 21;
pub(crate) const RRMP10_Q_MAXX_128: i64 = 39; // exclusive
pub(crate) const RRMP10_K_MIN: i64 = 20;
pub(crate) const RRMP10_K_MAXX_128: i64 = 38; // exclusive

pub(crate) const RRMP10_Q_MIN_256_34: i64 = 54;
pub(crate) const RRMP10_Q_MIN_256_38: i64 = 58;
pub(crate) const RRMP10_Q_MAXX_256: i64 = 78; // exclusive

/// Divides a 128-bit dividend by `10^pow10`. digitLen in 21..38, pow10 in 20..37.
pub(crate) fn div_128_pow10_q128res_rrmp10(x: U128, pow10: i64) -> Quot128Residue {
    let digit_len = digitLen_int_128(x.dw0(), x.dw1());
    demand(
        "divRrmp10_128: digitLen out of range",
        digit_len >= RRMP10_Q_MIN_128 && digit_len < RRMP10_Q_MAXX_128,
    );
    demand(
        "divRrmp10_128: pow10 out of range",
        pow10 >= RRMP10_K_MIN && pow10 < RRMP10_K_MAXX_128,
    );
    // The lookup triangle only has rows for k < q; k >= q is a quotient-zero
    // (or ltHalf) case the caller must catch upstream.
    demand("divRrmp10_128: pow10 must be < digitLen", pow10 < digit_len);

    let row = digit_len - RRMP10_Q_MIN_128; // 0..17
    let row_start = row * (row + 1) / 2;
    let p_index = rrmp10Lookup128(row_start + (pow10 - RRMP10_K_MIN));

    divPow10_q128res_128_rrmp10(x.dw0(), x.dw1(), p_index, pow10)
}

/// Divides a 256-bit dividend by `10^pow10` to a 34- or 38-digit result.
pub(crate) fn div_256_pow10_q128res_rrmp10(x: U256, pow10: i64) -> Quot128Residue {
    let digit_len = digitLen_int_256(x.dw0, x.dw1, x.dw2, x.dw3);
    let p_index = rrmp10PIndex256(digit_len, digit_len - pow10);

    let qr = divPow10_q128res_256_rrmp10(x.dw0, x.dw1, x.dw2, x.dw3, p_index, pow10);
    verify!("", digitLen_int_128(qr.quotDw0, qr.quotDw1) <= 38);
    qr
}

/// Divides a 256-bit dividend by `10^pow10` to a 34- or 38-digit result.
pub(crate) fn div_256_pow10_q256res_rrmp10(x: U256, pow10: i64) -> Quot256Residue {
    let digit_len = digitLen_int_256(x.dw0, x.dw1, x.dw2, x.dw3);
    let p_index = rrmp10PIndex256(digit_len, digit_len - pow10);

    let qr = divPow10_q128res_256_rrmp10(x.dw0, x.dw1, x.dw2, x.dw3, p_index, pow10);
    Quot256Residue::new(qr.quotDw0, qr.quotDw1, 0, 0, qr.residue)
}

/// Picks the parameter-table entry for a 256-bit reduction to `k` (34 or 38).
fn rrmp10PIndex256(digitLen: i64, k: i64) -> i64 {
    if k == 34 {
        demand(
            "divRrmp10_256: digitLen out of range for reduction to 34 digits",
            digitLen >= RRMP10_Q_MIN_256_34 && digitLen < RRMP10_Q_MAXX_256,
        );
        return rrmp10Lookup256_34(digitLen - RRMP10_Q_MIN_256_34);
    }
    if k == 38 {
        demand(
            "divRrmp10_256: digitLen out of range for reduction to 38 digits",
            digitLen >= RRMP10_Q_MIN_256_38 && digitLen < RRMP10_Q_MAXX_256,
        );
        return rrmp10Lookup256_38(digitLen - RRMP10_Q_MIN_256_38);
    }
    impossible("divRrmp10_256: can only reduce to 34 or 38 digits")
}
