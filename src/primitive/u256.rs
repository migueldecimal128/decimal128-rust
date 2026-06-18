// The U256 magnitude type (PrimitiveLayer.md §4.2): four i64 limbs, ascending
// (D23) — the uniform cross-platform surface. No language has a native 256-bit
// type, so U256 is always a four-dword struct; the `lo`/`hi` u128 halves are
// primitive-interior reconstructions (§3.4).
//
// Deferred to wave 3 (need `fusedMulPow10Add` / alloc): `from`, `toU256`,
// `description`, and the `divRem(u64)` method (its sole consumer is `description`).

use core::cmp::Ordering;

use super::calc_bit_len_digit_len::bitLen_int_256;
use super::u128_arith::fromLoHi_128_64x64;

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

    // Primitive-interior sugar (§3.4); core uses bitLen_int_256. Used by the
    // 256÷64 divisor-width dispatch.
    #[inline(always)]
    pub(crate) fn bitLen(self) -> i64 {
        let hi = self.hi();
        if hi != 0 {
            return 256 - hi.leading_zeros() as i64;
        }
        128 - self.lo().leading_zeros() as i64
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
#[inline(always)]
pub(crate) fn shr1_256_256(xDw0: i64, xDw1: i64, xDw2: i64, xDw3: i64) -> U256 {
    let lo = fromLoHi_128_64x64(xDw0, xDw1).0;
    let hi = fromLoHi_128_64x64(xDw2, xDw3).0;
    let new_lo = (lo >> 1) | (hi << 127);
    let new_hi = hi >> 1;
    U256::from_hi_lo(new_hi, new_lo)
}

/// Returns `x` shifted right by `n` bits; `n` in `0..256`.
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
