// The length family (PrimitiveLayer.md D6, D22): bitLen/digitLen over 128- and
// 256-bit magnitudes. Limb forms only (D23/D24): ascending dword limbs, trailing
// precomputed bitLen last. `digitLen_int_32` is the scalar member (D32). The Int
// helpers calcBitLenInt / calcDigitLen64 are platform-local decomposition (D6).
//
// `Int` is i64 on this port (D-R10); Swift `Int.bitWidth` is therefore 64.

use super::primitive_tables::{
    pow10_128_dw0, pow10_128_dw1, pow10_256_dw0, pow10_256_dw1, pow10_256_dw2, pow10_256_dw3,
};
use super::u128_arith::fromLoHi_128_64x64;
use super::u256::U256;

#[inline(always)]
fn calcBitLenInt(x: i64) -> i64 {
    verify!("", x >= 0);
    64 - (x as u64).leading_zeros() as i64
}

#[inline(always)]
pub(crate) fn digitLen_int_32(x: i64) -> i64 {
    verify!("", x >= 0);
    let bit_len = calcBitLenInt(x);
    let x64 = x as u64;
    calcDigitLen64(bit_len, x64)
}

#[inline(always)]
fn calcDigitLen64(bit_len: i64, x: u64) -> i64 {
    let lo_digit_count = (bit_len * 1233) >> 12;
    let hi_digit_count = lo_digit_count + 1;
    if x < pow10_128_dw0(lo_digit_count) as u64 {
        lo_digit_count
    } else {
        hi_digit_count
    }
}

#[inline(always)]
pub(crate) fn bitLen_int_128(xDw0: i64, xDw1: i64) -> i64 {
    128 - fromLoHi_128_64x64(xDw0, xDw1).0.leading_zeros() as i64
}

#[inline(always)]
pub(crate) fn digitLen_int_128(xDw0: i64, xDw1: i64) -> i64 {
    digitLen_int_128_withBitLen(xDw0, xDw1, bitLen_int_128(xDw0, xDw1))
}

#[inline(always)]
pub(crate) fn digitLen_int_128_withBitLen(xDw0: i64, xDw1: i64, bitLen: i64) -> i64 {
    let lo_digit_count = (bitLen * 1233) >> 12;
    let hi_digit_count = lo_digit_count + 1;
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let p = fromLoHi_128_64x64(pow10_128_dw0(lo_digit_count), pow10_128_dw1(lo_digit_count)).0;
    if x < p {
        lo_digit_count
    } else {
        hi_digit_count
    }
}

#[inline(always)]
pub(crate) fn bitLen_int_256(xDw0: i64, xDw1: i64, xDw2: i64, xDw3: i64) -> i64 {
    if (xDw2 | xDw3) != 0 {
        return 256 - fromLoHi_128_64x64(xDw2, xDw3).0.leading_zeros() as i64;
    }
    128 - fromLoHi_128_64x64(xDw0, xDw1).0.leading_zeros() as i64
}

#[inline(never)]
pub(crate) fn digitLen_int_256(xDw0: i64, xDw1: i64, xDw2: i64, xDw3: i64) -> i64 {
    if (xDw2 | xDw3) != 0 {
        return digitLen_int_256_withBitLen(
            xDw0,
            xDw1,
            xDw2,
            xDw3,
            bitLen_int_256(xDw0, xDw1, xDw2, xDw3),
        );
    }
    digitLen_int_128_withBitLen(xDw0, xDw1, bitLen_int_128(xDw0, xDw1))
}

#[inline(never)]
pub(crate) fn digitLen_int_256_withBitLen(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    bitLen: i64,
) -> i64 {
    if bitLen <= 128 {
        return digitLen_int_128_withBitLen(xDw0, xDw1, bitLen);
    }

    // bitLen > 128: needs POW10_256 lookup. POW10_256[0] = 10^39 has bit len 130.
    let lo_digit_count = ((bitLen * 1233) >> 12).max(39);
    let b = lo_digit_count - 39;
    let pow = U256::new(
        pow10_256_dw0(b),
        pow10_256_dw1(b),
        pow10_256_dw2(b),
        pow10_256_dw3(b),
    );
    let x = U256::new(xDw0, xDw1, xDw2, xDw3);
    if x < pow {
        lo_digit_count
    } else {
        lo_digit_count + 1
    }
}
