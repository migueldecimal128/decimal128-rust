// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Tier-0 conformance (PrimitiveLayer.md Section 3.2). The cases deliberately
// exercise the sign boundary, where the unsigned contract diverges from a
// signed i64, since that divergence is the whole reason these ops are named.

use crate::primitive::*;
use crate::test_support::*;

const MAX_U: i64 = -1; // 2^64 - 1, "-1" signed
const BIT63: i64 = i64::MIN; // 2^63, "min" signed

#[test]
fn umul_hi_matches_big_integer() {
    let xs: [i64; 8] = [
        0,
        1,
        2,
        10,
        BIT63,
        MAX_U,
        0x0123_4567_89AB_CDEF,
        0xDEAD_BEEF_CAFE_BABEu64 as i64,
    ];
    for a in xs {
        for b in xs {
            let expected = (ubig(a) * ubig(b)) >> 64;
            assert_eq!(
                ubig(umulHi_64_64x64(a, b)),
                expected,
                "umulHi({}, {})",
                a as u64,
                b as u64
            );
        }
    }
}

#[test]
fn udiv_urem_unsigned_semantics() {
    // MAX_U / 2: signed division of -1 would give 0; unsigned must give 2^63 - 1.
    assert_eq!(udiv_64_64x64(MAX_U, 2), 0x7FFF_FFFF_FFFF_FFFF);
    assert_eq!(urem_64_64x64(MAX_U, 2), 1);
    // BIT63 (2^63) / 3.
    assert_eq!(ubig(udiv_64_64x64(BIT63, 3)), ubig(BIT63) / BI::from(3u64));
    assert_eq!(ubig(urem_64_64x64(BIT63, 3)), ubig(BIT63) % BI::from(3u64));
    assert_eq!(udiv_64_64x64(5, 7), 0);
    assert_eq!(urem_64_64x64(5, 7), 5);
}

#[test]
fn ucmp_is_minus_one_zero_plus_one_across_sign_boundary() {
    // Signed: BIT63 < 1. Unsigned: BIT63 (2^63) > 1.
    assert_eq!(ucmp_int_64x64(BIT63, 1), 1);
    assert_eq!(ucmp_int_64x64(1, BIT63), -1);
    assert_eq!(ucmp_int_64x64(MAX_U, MAX_U), 0);
    assert_eq!(ucmp_int_64x64(MAX_U, 0), 1); // 2^64-1 > 0
    assert_eq!(ucmp_int_64x64(0, 1), -1);
}

#[test]
fn clz_defined_at_zero_and_boundaries() {
    assert_eq!(clz_int_64(0), 64);
    assert_eq!(clz_int_64(BIT63), 0); // top bit set
    assert_eq!(clz_int_64(MAX_U), 0);
    assert_eq!(clz_int_64(1), 63);
    assert_eq!(clz_int_64(0xFF), 56);
}

#[test]
fn ushr_is_logical_not_arithmetic() {
    // Arithmetic >> on MAX_U (-1) stays -1; logical >>> must zero-fill.
    assert_eq!(ushr_64_64(MAX_U, 1), 0x7FFF_FFFF_FFFF_FFFF);
    assert_eq!(ushr_64_64(MAX_U, 63), 1);
    assert_eq!(ushr_64_64(MAX_U, 0), MAX_U);
    assert_eq!(ushr_64_64(BIT63, 63), 1);
}

#[test]
fn hi32_lo32_split_dword() {
    let v = 0xDEAD_BEEF_CAFE_BABEu64 as i64;
    assert_eq!(hi32_64(v), 0x0000_0000_DEAD_BEEF);
    assert_eq!(lo32_64(v), 0x0000_0000_CAFE_BABE);
    // Reassembly round-trips.
    assert_eq!((hi32_64(v) << 32) | lo32_64(v), v);
    assert_eq!(hi32_64(0xCAFE_BABE & 0xFFFF_FFFF), 0);
}
