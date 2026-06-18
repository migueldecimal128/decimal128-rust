// Direct division by 10^pow10 via the general 128/128 divRem primitive (no
// Barrett / reciprocal machinery), classifying the discarded residue in place
// (D42). Backs the Core divPow10 dispatch for the mid-range pow10 cases.

use super::primitive_tables::{pow10_128_dw0, pow10_128_dw1};
use super::quot128_residue::Quot128Residue;
use super::residue::residueFromRemainderDivisor_128;
use super::u128_divrem::divRem_q128r128_128x128;

/// `x / 10^pow10` (128-bit dividend): quotient + classified residue.
pub(crate) fn divPow10_q128res_128_direct(xDw0: i64, xDw1: i64, pow10: i64) -> Quot128Residue {
    // Look the divisor up once and reuse it for divide and residue.
    let divDw0 = pow10_128_dw0(pow10);
    let divDw1 = pow10_128_dw1(pow10);
    let qr = divRem_q128r128_128x128(xDw0, xDw1, divDw0, divDw1);
    let residue = residueFromRemainderDivisor_128(qr.remDw0, qr.remDw1, divDw0, divDw1);
    Quot128Residue::new(qr.quotDw0, qr.quotDw1, residue)
}
