// The 128-bit divRem family (PrimitiveLayer.md §4.2).

use super::quot128_rem64::Quot128Rem64;
use super::quot128_rem128::Quot128Rem128;
use super::u128::U128;
use super::u128_arith::fromLoHi_128_64x64;
use crate::verify::demand;

/// Returns `(x / y, x % y)` for a 64-bit divisor; `y` nonzero.
///
/// Mirrors the Swift two-step (`xDw1 / y`, then a 128÷64 of the carried
/// remainder joined with `xDw0`). Because `r1 < y`, the joined `(r1:xDw0)`
/// quotient fits in 64 bits, so the native `u128` divide reproduces
/// `dividingFullWidth` exactly.
#[inline(always)]
pub(crate) fn divRem_q128r64_128x64(xDw0: i64, xDw1: i64, y: i64) -> Quot128Rem64 {
    let xd0 = xDw0 as u64;
    let xd1 = xDw1 as u64;
    let yu = y as u64;
    demand("division by zero", yu != 0);
    let q1 = xd1 / yu;
    let r1 = xd1 % yu;
    let num = ((r1 as u128) << 64) | (xd0 as u128);
    let q0 = (num / (yu as u128)) as u64;
    let r0 = (num % (yu as u128)) as u64;
    Quot128Rem64::new(q0 as i64, q1 as i64, r0 as i64)
}

/// Returns `(x / y, x % y)`; `y` nonzero (D15). The native `u128` divide
/// subsumes the Swift JVM-family Knuth-D dispatch.
#[inline(always)]
pub(crate) fn divRem_q128r128_128x128(xDw0: i64, xDw1: i64, yDw0: i64, yDw1: i64) -> Quot128Rem128 {
    let y = fromLoHi_128_64x64(yDw0, yDw1).0;
    demand("division by zero", y != 0);
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let q = x / y;
    let r = x % y;
    Quot128Rem128::from_quot_rem(U128(q), U128(r))
}
