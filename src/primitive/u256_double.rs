// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// f64 bridges for the square-root seed (Core U256Sqrt). Both are decimal-agnostic
// bit math: render a 256-bit unsigned integer down to a f64 (floor of its top 53
// bits) so the hardware sqrt can produce a ~15-digit seed, then widen that seed back
// into a 128-bit unsigned integer.

use super::calc_bit_len_digit_len::bitLen_int_256;
use super::u128::U128;
use super::u128_arith::shl_128_128;
use super::u256::{U256, shr_256_256};

/// `x * 2^n` built by constructing the power of two directly -- no libm
/// dependency. `n` must keep `n + 1023` inside the f64 exponent field
/// (0 < n + 1023 < 2047), which holds for every bit index of a U256.
#[inline(always)]
fn scalb2(x: f64, n: i64) -> f64 {
    x * f64::from_bits(((n + 1023) as u64) << 52)
}

/// Renders the top (at most) 53 bits of `x`, scaled by their bit position --
/// i.e. `x` floored to f64 precision. Used only to seed the Newton
/// iteration, so discarding the low bits is immaterial.
pub(crate) fn u256ToFloorDouble(x: U256) -> f64 {
    let bit_len = bitLen_int_256(x.dw0, x.dw1, x.dw2, x.dw3);
    if bit_len == 0 {
        return 0.0;
    }
    let hi_bit_len = 53.min(bit_len);
    let hi_bit_index = bit_len - hi_bit_len;
    // After dropping the low `hi_bit_index` bits, <=53 bits remain — all in dw0.
    let top_bits = shr_256_256(x.dw0, x.dw1, x.dw2, x.dw3, hi_bit_index);
    let hi_bits = (top_bits.dw0 as u64) as f64;
    scalb2(hi_bits, hi_bit_index)
}

/// Widens a finite, non-negative f64's integer value to a 128-bit
/// unsigned integer, truncating any fraction. The seed value -- `sqrt` of a
/// ~48-digit radicand -- is <= ~24 digits ~= 80 bits, so it always fits U128.
pub(crate) fn u128FromDouble(d: f64) -> U128 {
    let bits = d.to_bits();
    let exp = ((bits >> 52) & 0x7FF) as i64 - 1023;
    if exp < 0 {
        return U128(0);
    }
    let significand = (bits & ((1u64 << 52) - 1)) | (1u64 << 52);
    if exp <= 52 {
        return U128((significand >> ((52 - exp) as u32)) as u128);
    }
    shl_128_128(significand as i64, 0, exp - 52)
}
