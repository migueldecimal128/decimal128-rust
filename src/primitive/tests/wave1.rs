// Correctness tests for the Phase-2 wave-1 bedrock (scalar / U128 / pow10
// tables / residue / divrem), checked against ground truth.

use crate::primitive::*;

#[test]
fn pow10_region_a_matches_ground_truth() {
    // Validates the whole 10^0..10^38 region of the flat table (78 limbs)
    // against native u128 exponentiation, through both the dword surface and
    // the composed whole-value accessor.
    let mut p: i64 = 0;
    while p <= 38 {
        let expect = 10u128.pow(p as u32);
        assert_eq!(pow10U128(p).0, expect, "10^{p}");
        assert_eq!(pow10_128_dw0(p), expect as i64, "10^{p} dw0");
        assert_eq!(pow10_128_dw1(p), (expect >> 64) as i64, "10^{p} dw1");
        p += 1;
    }
}

#[test]
fn pow5_64_matches_ground_truth() {
    let mut p: i64 = 0;
    while p <= 13 {
        assert_eq!(pow5_64(p), 5i64.pow(p as u32), "5^{p}");
        p += 1;
    }
}

#[test]
fn umul_hi_64_64x64_full_width() {
    // (2^64-1)^2 has high word 2^64-2.
    assert_eq!(umulHi_64_64x64(-1, -1), 0xFFFF_FFFF_FFFF_FFFEu64 as i64);
    assert_eq!(umulHi_64_64x64(1, 1), 0);
    // 2^32 * 2^32 = 2^64 -> high word 1.
    assert_eq!(umulHi_64_64x64(1 << 32, 1 << 32), 1);
}

#[test]
fn div_rem_q128r64_matches_u128() {
    let lo = 0x1122_3344_5566_7788u64 as i64;
    let hi = 0xFEDC_BA98_7654_3210u64 as i64; // high half with bit 63 set
    let x = ((hi as u64 as u128) << 64) | (lo as u64 as u128);
    let y = 0x9E37_79B9_7F4A_7C15u64;

    let qr = divRem_q128r64_128x64(lo, hi, y as i64);
    let quot = ((qr.quotDw1 as u64 as u128) << 64) | (qr.quotDw0 as u64 as u128);
    assert_eq!(quot, x / (y as u128));
    assert_eq!(qr.remDw0 as u64, (x % (y as u128)) as u64);
}

#[test]
fn div_rem_q128r128_matches_u128() {
    let xlo = 0xDEAD_BEEF_CAFE_BABEu64 as i64;
    let xhi = 0x0123_4567_89AB_CDEFu64 as i64;
    let ylo = 0xFFFF_FFFF_FFFF_FFFFu64 as i64;
    let yhi = 0x0000_0000_0000_00FFu64 as i64; // divisor > 2^64
    let x = ((xhi as u64 as u128) << 64) | (xlo as u64 as u128);
    let y = ((yhi as u64 as u128) << 64) | (ylo as u64 as u128);

    let qr = divRem_q128r128_128x128(xlo, xhi, ylo, yhi);
    let quot = ((qr.quotDw1 as u64 as u128) << 64) | (qr.quotDw0 as u64 as u128);
    let rem = ((qr.remDw1 as u64 as u128) << 64) | (qr.remDw0 as u64 as u128);
    assert_eq!(quot, x / y);
    assert_eq!(rem, x % y);
}

#[test]
fn residue_from_decimal_digit() {
    assert_eq!(residueFromDecimalDigit(0), RESIDUE_EXACT);
    assert_eq!(residueFromDecimalDigit(1), RESIDUE_LT_HALF);
    assert_eq!(residueFromDecimalDigit(4), RESIDUE_LT_HALF);
    assert_eq!(residueFromDecimalDigit(5), RESIDUE_HALF);
    assert_eq!(residueFromDecimalDigit(6), RESIDUE_GT_HALF);
    assert_eq!(residueFromDecimalDigit(9), RESIDUE_GT_HALF);
}

#[test]
fn residue_from_remainder_64() {
    assert_eq!(residueFromRemainderDivisor_64(0, 10), RESIDUE_EXACT);
    assert_eq!(residueFromRemainderDivisor_64(3, 10), RESIDUE_LT_HALF); // 6 < 10
    assert_eq!(residueFromRemainderDivisor_64(5, 10), RESIDUE_HALF); // 10 == 10
    assert_eq!(residueFromRemainderDivisor_64(7, 10), RESIDUE_GT_HALF); // 14 > 10
    // pow10 form looks up 10^1 = 10 as the divisor.
    assert_eq!(residueFromRemainderPow10_64(5, 1), RESIDUE_HALF);
}

#[test]
fn residue_from_remainder_128() {
    // divisor 10^20 (a 128-bit value); remainder = half the divisor -> HALF.
    let half = 5u128 * 10u128.pow(19); // = 10^20 / 2
    let lo = half as i64;
    let hi = (half >> 64) as i64;
    assert_eq!(residueFromRemainderPow10_128(lo, hi, 20), RESIDUE_HALF);
    assert_eq!(residueFromRemainderPow10_128(0, 0, 20), RESIDUE_EXACT);
}
