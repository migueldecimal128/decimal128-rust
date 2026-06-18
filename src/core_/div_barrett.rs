// Core composition over the primitive Barrett divPow10 unit: the chunked loop
// that chains BARRETT_POW10_MAX-sized steps for pow10 up to 77, merging the
// per-step residues. Strategy (D16); the single-step kernels are primitive.

use super::residue::residueMerge;
use crate::primitive::{
    BARRETT_POW10_MAX, Quot128Residue, RESIDUE_EXACT, U256, divPow10_q128res_128_barrett,
    divPow10_q256res_256_barrett, fromLoHi_128_64x64, isZero_bool_128,
};

pub(crate) fn div_256_pow10_q128res_barrett_loop(x: U256, pow10: i64) -> Quot128Residue {
    verify!("", pow10 >= 0 && pow10 <= 77);
    let mut pow10_remaining = pow10;
    let mut residue = RESIDUE_EXACT;
    let mut t256 = x;
    while !isZero_bool_128(t256.dw2, t256.dw3) && pow10_remaining > 0 {
        let pow10_step = pow10_remaining.min(BARRETT_POW10_MAX);
        let qr = divPow10_q256res_256_barrett(t256.dw0, t256.dw1, t256.dw2, t256.dw3, pow10_step);
        let q256 = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
        t256 = q256;
        residue = residueMerge(qr.residue, residue);
        pow10_remaining -= BARRETT_POW10_MAX;
    }
    crate::verify::demand("", isZero_bool_128(t256.dw2, t256.dw3));
    let mut t128 = fromLoHi_128_64x64(t256.dw0, t256.dw1);
    while pow10_remaining > 0 {
        let pow10_step = pow10_remaining.min(BARRETT_POW10_MAX);
        let qr = divPow10_q128res_128_barrett(t128.dw0(), t128.dw1(), pow10_step);
        let q128 = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
        t128 = q128;
        residue = residueMerge(qr.residue, residue);
        pow10_remaining -= BARRETT_POW10_MAX;
    }
    Quot128Residue::from_quot(t128, residue)
}
