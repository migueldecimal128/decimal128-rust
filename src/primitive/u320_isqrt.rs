// Floor square root of a U320: Newton from above, s <- (s + r/s) / 2 with the 320/160
// MG divide, until s stops decreasing (about three divides for 95-96-digit radicands).
// Nothing in the library uses it now; it is kept, with its tests, from the D48 work.
// The floor root is unique, so the result is the same in every
// port whatever the start.
//
// In Rust: the core is no_std, where f64::sqrt does not exist, so the start comes from
// core's exact u128::isqrt. Radicands of at most 128 bits use u128::isqrt directly
// (exact; no Newton, no seed, and no 2^64 - 1 edge). Larger radicands start from
// s0 = isqrt(t) of the top <= 126 bits t = r >> shift (shift even); the start
// (s0 + 1) * 2^(shift/2) is above the root, since
// sqrt(r) < sqrt(t + 1) * 2^(shift/2) <= (s0 + 1) * 2^(shift/2) (R-8).

use super::u320::{U192, U320, add_320_320x320, bitLen_int_320, shl_320_320, shr_320_320};
use super::u320_div_mg::divRem_320_160_mg;

/// floor(sqrt(r)); the root of a U320 is < 2^160, returned as a U192.
pub(crate) fn isqrt_320(r: U320) -> U192 {
    let bits = bitLen_int_320(r);
    if bits <= 128 {
        let t = (r.dw0 as u64 as u128) | ((r.dw1 as u64 as u128) << 64);
        return U192::from_dw0(t.isqrt() as u64 as i64);
    }
    // Top 125-126 bits with an even shift (bits > 128, so shift >= 2).
    let shift = (bits - 125) & !1;
    let top = shr_320_320(r, shift);
    let t = (top.dw0 as u64 as u128) | ((top.dw1 as u64 as u128) << 64);
    let s0 = t.isqrt() as u64; // < 2^63
    let mut x = shl_320_320(U320::from_dw0((s0 + 1) as i64), shift >> 1);
    // Near 2^320 the start can reach 2^160; the root is below it, so the
    // largest 160-bit value is still a start from above (and a valid divisor).
    if bitLen_int_320(x) > 160 {
        x = U320::new(-1, -1, (u64::MAX >> 32) as i64, 0, 0);
    }
    loop {
        let q = divRem_320_160_mg(r, x.to_u192()).quot();
        let y = shr_320_320(add_320_320x320(x, q), 1);
        if y >= x {
            break;
        }
        x = y;
    }
    x.to_u192()
}
