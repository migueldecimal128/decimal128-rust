// Comparisons against 10^p for the D48 domain (D48RustWorkOrder.md; Swift
// U320Pow10.swift, C U320Pow10.h): the digit count, and the residue of a
// remainder against a power of ten or a general divisor. Every power of ten is
// read at its own width from regions A/B (10^0..10^77, the u128 POW10 store) or
// region C (10^78..10^96, POW10_320_DW); none is built as a five-limb value.

use super::primitive_tables::{
    pow10_128_dw0, pow10_128_dw1, pow10_256_dw0, pow10_256_dw1, pow10_256_dw2, pow10_256_dw3,
    pow10_320_dw0, pow10_320_dw1, pow10_320_dw2, pow10_320_dw3, pow10_320_dw4,
};
use super::residue::{RESIDUE_EXACT, RESIDUE_GT_HALF, RESIDUE_HALF, RESIDUE_LT_HALF, Residue};
use super::u128_arith::cmp_int_128x128;
use super::u320::{U320, add_320_320x320, bitLen_int_320, cmp_int_320x320};

/// -1, 0 or 1 as x <, ==, > 10^p, 0 <= p <= 96. Compares only the limbs 10^p
/// occupies; any nonzero limb of x above them makes x larger.
#[inline(always)]
pub(crate) fn cmp_int_320_pow10(x: U320, p: i64) -> i64 {
    verify!("", (p >= 0) && (p <= 96));
    if p <= 38 {
        if (x.dw2 | x.dw3 | x.dw4) != 0 {
            return 1;
        }
        return cmp_int_128x128(x.dw0, x.dw1, pow10_128_dw0(p), pow10_128_dw1(p));
    }
    if p <= 77 {
        if x.dw4 != 0 {
            return 1;
        }
        let i = p - 39;
        return cmp_int_320x320(
            x,
            U320::new(
                pow10_256_dw0(i),
                pow10_256_dw1(i),
                pow10_256_dw2(i),
                pow10_256_dw3(i),
                0,
            ),
        );
    }
    let i = p - 78;
    cmp_int_320x320(
        x,
        U320::new(
            pow10_320_dw0(i),
            pow10_320_dw1(i),
            pow10_320_dw2(i),
            pow10_320_dw3(i),
            pow10_320_dw4(i),
        ),
    )
}

/// Decimal digit count; 0 for x == 0 (as digitLen_int_128). The bit-length
/// estimate picks 10^lo, and the comparison runs at that power's width.
#[inline(always)]
pub(crate) fn digitLen_320(x: U320) -> i64 {
    let bits = bitLen_int_320(x);
    if bits == 0 {
        return 0;
    }
    let lo = (bits * 1233) >> 12; // <= 96 for bits <= 320
    if cmp_int_320_pow10(x, lo) < 0 {
        lo
    } else {
        lo + 1
    }
}

/// Residue of `rem` against 10^p, 0 <= rem < 10^p, p <= 48: for the add/sub
/// paths where the smaller operand drops entirely. rem < 10^48 < 2^160, so
/// 2*rem and 10^p both fit three limbs.
#[inline]
pub(crate) fn residueFromRemainderPow10_320(rem: U320, p: i64) -> Residue {
    verify!("", (p >= 0) && (p <= 48));
    verify!("rem >= 10^p", cmp_int_320_pow10(rem, p) < 0);
    if rem.is_zero() {
        return RESIDUE_EXACT;
    }
    let c = cmp_int_320_pow10(add_320_320x320(rem, rem), p);
    if c < 0 {
        RESIDUE_LT_HALF
    } else if c == 0 {
        RESIDUE_HALF
    } else {
        RESIDUE_GT_HALF
    }
}

/// Residue of `rem` against a general divisor, 0 <= rem < divisor <= 10^96 (so
/// 2*rem < 2^320): the D48 divide's remainder.
#[inline]
pub(crate) fn residueFromRemainderDivisor_320(rem: U320, divisor: U320) -> Residue {
    verify!("rem >= divisor", rem < divisor);
    if rem.is_zero() {
        return RESIDUE_EXACT;
    }
    let c = cmp_int_320x320(add_320_320x320(rem, rem), divisor);
    if c < 0 {
        RESIDUE_LT_HALF
    } else if c == 0 {
        RESIDUE_HALF
    } else {
        RESIDUE_GT_HALF
    }
}
