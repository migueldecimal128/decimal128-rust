// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// U256 -- a pure 256-bit arithmetic magnitude (PrimitiveLayer.md Section 4.2): four
// signed i64 dwords, dw0 least significant (D23/D28). The field list (names, types,
// order) is the uniform cross-platform surface.
//
// In Rust: no language has a native 256-bit type, so U256 is a four-dword struct; the
// lo/hi u128 halves are primitive-interior reconstructions (PrimitiveLayer.md Section
// 3.4). Not ported: toU256 and the divRem(u64) method.

use core::cmp::Ordering;

use super::calc_bit_len_digit_len::bitLen_int_256;
#[cfg(feature = "std")]
use super::calc_bit_len_digit_len::digitLen_int_256;
#[cfg(feature = "std")]
use super::mul_pow10::fusedMulPow10Add_256_256x64;
use super::u128_arith::fromLoHi_128_64x64;
#[cfg(feature = "std")]
use super::u256_divrem64::divRem256by64_typed;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct U256 {
    pub(crate) dw0: i64,
    pub(crate) dw1: i64,
    pub(crate) dw2: i64,
    pub(crate) dw3: i64,
}

impl U256 {
    /// Canonical ascending-limb constructor.
    #[inline(always)]
    pub(crate) fn new(dw0: i64, dw1: i64, dw2: i64, dw3: i64) -> U256 {
        U256 { dw0, dw1, dw2, dw3 }
    }

    // UInt128 half view (Swift-local §3.4; reconstructed from limbs).
    #[inline(always)]
    pub(crate) fn lo(self) -> u128 {
        fromLoHi_128_64x64(self.dw0, self.dw1).0
    }
    #[inline(always)]
    pub(crate) fn hi(self) -> u128 {
        fromLoHi_128_64x64(self.dw2, self.dw3).0
    }

    /// From u128 hi/lo halves (decompose to limbs).
    #[inline(always)]
    pub(crate) fn from_hi_lo(hi: u128, lo: u128) -> U256 {
        U256::new(lo as i64, (lo >> 64) as i64, hi as i64, (hi >> 64) as i64)
    }

    /// From a single u128 low half.
    #[inline(always)]
    pub(crate) fn from_lo(lo: u128) -> U256 {
        U256::new(lo as i64, (lo >> 64) as i64, 0, 0)
    }

    #[inline(always)]
    pub(crate) fn zero() -> U256 {
        U256::new(0, 0, 0, 0)
    }
    #[inline(always)]
    pub(crate) fn one() -> U256 {
        U256::from_lo(1)
    }

    // Primitive-interior sugar (Section 3.4); internal -- core uses bitLen_int_256.
    #[inline(always)]
    pub(crate) fn bitLen(self) -> i64 {
        let hi = self.hi();
        if hi != 0 {
            return 256 - hi.leading_zeros() as i64;
        }
        128 - self.lo().leading_zeros() as i64
    }
}

// Decimal parse/print (Swift-local §3.4; debug + test support). They use `String`,
// so they are gated on the `std` feature; the core compute path never touches them.
// Parsing takes underscores and aborts on a non-digit or more than 77 significant
// digits; it accumulates 19-digit chunks through fusedMulPow10Add, and printing
// extracts 19-digit chunks via the 256/64 divide.
#[cfg(feature = "std")]
impl U256 {
    /// Parses an unsigned decimal string (underscores allowed, leading zeros
    /// stripped), accumulating 19-digit chunks. Up to 77 significant digits;
    /// anything else is impossible.
    pub(crate) fn from(str: &str) -> U256 {
        let mut result = U256::zero();
        let mut accumulator19: u64 = 0;
        let mut accumulator19_digit_count: i64 = 0;
        let mut total_significant_digits: i64 = 0;
        let mut seen_non_zero = false;

        let bytes = str.as_bytes();
        let mut i_b = 0;
        while i_b < bytes.len() {
            let byte = bytes[i_b];
            i_b += 1;
            if byte == 0x5F {
                // '_'
                continue;
            }
            if !(0x30..=0x39).contains(&byte) {
                crate::verify::impossible("U256::from: invalid character");
            }
            let digit = (byte - 0x30) as u64;

            // Leading-zero stripping: skip '0' until a non-zero is seen.
            if !seen_non_zero {
                if digit == 0 {
                    continue;
                }
                seen_non_zero = true;
            }

            total_significant_digits += 1;
            if total_significant_digits > 77 {
                crate::verify::impossible("U256::from: more than 77 significant digits");
            }

            accumulator19 = accumulator19.wrapping_mul(10).wrapping_add(digit);
            accumulator19_digit_count += 1;

            if accumulator19_digit_count == 19 {
                result = fusedMulPow10Add_256_256x64(result, 19, accumulator19);
                accumulator19 = 0;
                accumulator19_digit_count = 0;
            }
        }

        // Tail flush.
        if accumulator19_digit_count > 0 {
            result = fusedMulPow10Add_256_256x64(result, accumulator19_digit_count, accumulator19);
        }
        result
    }

    pub(crate) fn description(self) -> String {
        let mut digit_count = digitLen_int_256(self.dw0, self.dw1, self.dw2, self.dw3);
        if digit_count == 0 {
            return "0".to_string();
        }
        // Extract 19-digit chunks from the low end, prepending each. 10^19 fits in
        // u64, so the 256/64 divide gives hardware 128/64 division per limb.
        let chunk_divisor: u64 = 10_000_000_000_000_000_000;
        let mut current = self;
        let mut lower_chunks = String::new();
        while digit_count > 19 {
            let qr = divRem256by64_typed(current, chunk_divisor);
            let q = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
            let r = qr.remDw0 as u64;
            let chunk_str = r.to_string();
            let pad = 19 - chunk_str.len();
            lower_chunks = format!("{}{}{}", "0".repeat(pad), chunk_str, lower_chunks);
            current = q;
            digit_count -= 19;
        }
        // The final (most-significant) chunk uses only the remaining digits; all in lo.
        format!("{}{}", current.lo(), lower_chunks)
    }
}

impl Ord for U256 {
    #[inline(always)]
    fn cmp(&self, other: &U256) -> Ordering {
        // Unsigned magnitude order: hi half first, then lo half.
        self.hi().cmp(&other.hi()).then(self.lo().cmp(&other.lo()))
    }
}

impl PartialOrd for U256 {
    #[inline(always)]
    fn partial_cmp(&self, other: &U256) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

// MARK: - The U256 shift family (PrimitiveLayer.md §4.2)

/// Returns `x` shifted left by exactly 1 bit.
#[inline(always)]
pub(crate) fn shl1_256_256(xDw0: i64, xDw1: i64, xDw2: i64, xDw3: i64) -> U256 {
    let lo = fromLoHi_128_64x64(xDw0, xDw1).0;
    let hi = fromLoHi_128_64x64(xDw2, xDw3).0;
    let new_hi = (hi << 1) | (lo >> 127);
    let new_lo = lo << 1;
    U256::from_hi_lo(new_hi, new_lo)
}

/// Returns `x` shifted right by exactly 1 bit.
/// The bottom bit of `hi` flows into the top bit of the new `lo`.
#[inline(always)]
pub(crate) fn shr1_256_256(xDw0: i64, xDw1: i64, xDw2: i64, xDw3: i64) -> U256 {
    let lo = fromLoHi_128_64x64(xDw0, xDw1).0;
    let hi = fromLoHi_128_64x64(xDw2, xDw3).0;
    let new_lo = (lo >> 1) | (hi << 127);
    let new_hi = hi >> 1;
    U256::from_hi_lo(new_hi, new_lo)
}

/// Returns `x` shifted right by `n` bits; `n` in `0..<256`.
#[inline(always)]
pub(crate) fn shr_256_256(xDw0: i64, xDw1: i64, xDw2: i64, xDw3: i64, n: i64) -> U256 {
    verify!("", n >= 0 && n < 256);
    let lo = fromLoHi_128_64x64(xDw0, xDw1).0;
    let hi = fromLoHi_128_64x64(xDw2, xDw3).0;
    if n == 0 {
        return U256::from_hi_lo(hi, lo);
    }
    if n < 128 {
        let new_lo = (lo >> (n as u32)) | (hi << ((128 - n) as u32));
        let new_hi = hi >> (n as u32);
        return U256::from_hi_lo(new_hi, new_lo);
    }
    // 128 <= n < 256
    U256::from_hi_lo(0, hi >> ((n - 128) as u32))
}

/// Primitive-interior typed spelling (§3.4); internal — invisible to core.
#[inline(always)]
pub(crate) fn shr_256_256_typed(x: U256, n: i64) -> U256 {
    shr_256_256(x.dw0, x.dw1, x.dw2, x.dw3, n)
}
