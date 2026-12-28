// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// hashKey, a non-computational operation: the canonical hash key of a value
// (WrapperLayer.md Section 4.2). Two values have equal keys exactly when they
// compare equal under IEEE ==, or are both NaN. A hash is built over the key,
// never over the stored words.

use super::d128::{D128, d128_hi49, d128_isFinite, d128_isNaN, d128_qExp, d128_signBit};
use crate::primitive::strip_s128sc_128;

// Tags of a HashKey: the kind and the sign in one field. A finite tag is the
// sign bit, so it is HASHKEY_POS or HASHKEY_NEG; an infinity's tag is
// HASHKEY_POS_INF plus the sign bit.
pub(crate) const HASHKEY_POS: i64 = 0; // a positive finite value, or any zero
pub(crate) const HASHKEY_NEG: i64 = 1; // a negative non-zero finite value
pub(crate) const HASHKEY_POS_INF: i64 = 2; // +inf
pub(crate) const HASHKEY_NEG_INF: i64 = 3; // -inf
pub(crate) const HASHKEY_NAN: i64 = 4; // a NaN, quiet or signaling, of either sign

// 5^-1 mod 2^64: n * INV5_64 mod 2^64 maps the multiples of 5 below 2^64 onto
// [0, MAX_QUOT5_64] and nothing else there.
const INV5_64: u64 = 0xCCCC_CCCC_CCCC_CCCD;

// floor((2^64-1)/5).
const MAX_QUOT5_64: u64 = 0x3333_3333_3333_3333;

// floor((2^64-1)/10).
const MAX_QUOT10_64: u64 = 0x1999_9999_9999_9999;

/// The canonical hash key of a value.
///
/// A non-zero finite value has its coefficient with all trailing zeros removed and
/// its exponent raised by their count, so every member of a cohort gives one key.
/// A zero gives the key of +0E+0, an infinity its sign alone and a NaN its kind
/// alone. The exponent is not capped by the format's range: the key is not an
/// encoding. The kind and the sign share the one `tag` field, so the key has four
/// fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct HashKey {
    /// Coefficient bits 63..0; zero for zero, infinities and NaN.
    pub(crate) coeffDw0: i64,
    /// Coefficient bits 112..64; zero for zero, infinities and NaN.
    pub(crate) coeffDw1: i64,
    /// Exponent of the stripped coefficient; zero for zero, infinities and NaN.
    pub(crate) exp: i64,
    /// One of HASHKEY_POS .. HASHKEY_NAN.
    pub(crate) tag: i64,
}

impl HashKey {
    #[inline(always)]
    fn new(coeffDw0: i64, coeffDw1: i64, exp: i64, tag: i64) -> HashKey {
        HashKey {
            coeffDw0,
            coeffDw1,
            exp,
            tag,
        }
    }
}

/// Returns the canonical hash key of `x`: equal keys exactly when
/// `d128_isEqual(x, y)`, or both are NaN.
///
/// Most coefficients end in a non-zero digit and are their own key, which one
/// modular-inverse divisibility test settles. A one-word coefficient `c` is a
/// multiple of 10 iff rotr(c * 5^-1 mod 2^64, 1) <= floor((2^64-1)/10): the rotate
/// moves bit 0 to bit 63, so an odd `c` fails the compare. A two-word coefficient
/// hi*2^64 + lo is = lo + hi + carry (mod 5), since 2^64 = 1 (mod 5) and a carry
/// out of lo + hi is 2^64 again; it is a multiple of 10 iff lo is even and that
/// sum is a multiple of 5. A multiple of 10 is stripped by
/// `u64StripAllTrailingZeroDigits` (one word) or `strip_s128sc_128` (two words).
pub(crate) fn d128_hashKey(x: D128) -> HashKey {
    if !d128_isFinite(x) {
        if d128_isNaN(x) {
            return HashKey::new(0, 0, 0, HASHKEY_NAN);
        }
        return HashKey::new(0, 0, 0, HASHKEY_POS_INF + d128_signBit(x));
    }
    let cDw0 = x.ubdLo64;
    let cDw1 = d128_hi49(x);
    if (cDw0 | cDw1) == 0 {
        return HashKey::new(0, 0, 0, HASHKEY_POS);
    }
    let tag = d128_signBit(x);
    let exp = d128_qExp(x);
    if cDw1 == 0 {
        let c = cDw0 as u64;
        let q = c.wrapping_mul(INV5_64);
        if ((q >> 1) | (q << 63)) > MAX_QUOT10_64 {
            return HashKey::new(cDw0, 0, exp, tag);
        }
        let (stripped, count) = u64StripAllTrailingZeroDigits(c);
        return HashKey::new(stripped as i64, 0, exp + count, tag);
    }
    // Both tests are folded into one bit so the common exit takes no branch on
    // the parity of the coefficient.
    let (sum, carry) = (cDw0 as u64).overflowing_add(cDw1 as u64);
    let notMul5: i64 = if (sum.wrapping_add(carry as u64).wrapping_mul(INV5_64)) > MAX_QUOT5_64 {
        1
    } else {
        0
    };
    if (notMul5 | (cDw0 & 1)) != 0 {
        return HashKey::new(cDw0, cDw1, exp, tag);
    }
    let ss = strip_s128sc_128(cDw0, cDw1, 33);
    HashKey::new(ss.strippedDw0, ss.strippedDw1, exp + ss.stripCount, tag)
}

/// Removes every trailing zero digit of `c0`, a non-zero multiple of 10, and
/// returns the stripped value and the count removed. After the first division by
/// 10 at most 18 zeros remain, and exact tests at 10^16, 10^8, 10^4, 10^2 and 10,
/// each taken when it divides, remove any such count. Every divisor is a constant,
/// so each test is a multiplication.
fn u64StripAllTrailingZeroDigits(c0: u64) -> (u64, i64) {
    verify!("", (c0 != 0) && ((c0 % 10) == 0));
    let mut c = c0 / 10;
    let mut count = 1;
    if (c % 10_000_000_000_000_000) == 0 {
        c /= 10_000_000_000_000_000;
        count += 16;
    }
    if (c % 100_000_000) == 0 {
        c /= 100_000_000;
        count += 8;
    }
    if (c % 10_000) == 0 {
        c /= 10_000;
        count += 4;
    }
    if (c % 100) == 0 {
        c /= 100;
        count += 2;
    }
    if (c % 10) == 0 {
        c /= 10;
        count += 1;
    }
    (c, count)
}

/// An unseeded 64-bit hash of `x`: equal hashes when `d128_isEqual(x, y)`, and
/// one hash for every NaN. It is a fixed function of the value (the same in
/// every process): the four fields of `d128_hashKey(x)` mixed by the murmur3
/// 64-bit finalizer, the same function as decimal128-c's `d128_hash64`.
/// Decimal128's `Hash` feeds the key to the caller's `Hasher` instead; this is
/// for a hash that must not change between runs.
pub(crate) fn d128_hash64(x: D128) -> u64 {
    let k = d128_hashKey(x);
    let expTag = ((k.exp as u32 as u64) << 32) | (k.tag as u32 as u64);
    let mut h = fmix64(k.coeffDw0 as u64);
    h = fmix64(h ^ k.coeffDw1 as u64);
    fmix64(h ^ expTag)
}

/// The murmur3 64-bit finalizer: every input bit affects every output bit.
#[inline(always)]
fn fmix64(mut h: u64) -> u64 {
    h ^= h >> 33;
    h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    h ^= h >> 33;
    h = h.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    h ^= h >> 33;
    h
}
