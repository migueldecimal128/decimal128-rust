// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// U128 vocabulary conformance (PrimitiveLayer.md Section 5), cross-checked
// against BigInt as the unsigned 128-bit oracle. Operand pairs span the sign
// boundary and the carry/borrow boundary, where synthesized 128-bit arithmetic
// diverges from naive signed 64-bit work.

use core::cmp::Ordering;

use crate::primitive::*;
use crate::test_support::*;

// Representative limbs: zero, one, max, top-bit set, and arbitrary.
const LIMBS: [i64; 8] = [
    0,
    1,
    2,
    -1,
    i64::MIN,
    i64::MAX,
    0x0123_4567_89AB_CDEF,
    0xDEAD_BEEF_CAFE_BABEu64 as i64,
];

fn samples() -> Vec<U128> {
    LIMBS
        .iter()
        .flat_map(|&hi| LIMBS.iter().map(move |&lo| fromLoHi_128_64x64(lo, hi)))
        .collect()
}

fn val(v: U128) -> BI {
    big128(v.dw0(), v.dw1())
}

fn mod128(x: BI) -> BI {
    let m = BI::from(1) << 128;
    ((x % &m) + &m) % &m
}

#[test]
fn add_sub_mul_wrap_mod2pow128() {
    for x in samples() {
        for y in samples() {
            let (bx, by) = (val(x), val(y));
            assert_eq!(
                val(add_128_128x128(x.dw0(), x.dw1(), y.dw0(), y.dw1())),
                mod128(&bx + &by),
                "add"
            );
            assert_eq!(
                val(sub_128_128x128(x.dw0(), x.dw1(), y.dw0(), y.dw1())),
                mod128(&bx - &by),
                "sub"
            );
            assert_eq!(
                val(mul_128_128x128(x.dw0(), x.dw1(), y.dw0(), y.dw1())),
                mod128(&bx * &by),
                "mul"
            );
        }
    }
}

#[test]
fn bitwise_per_limb() {
    for x in samples() {
        for y in samples() {
            let (bx, by) = (val(x), val(y));
            assert_eq!(
                val(and_128_128x128(x.dw0(), x.dw1(), y.dw0(), y.dw1())),
                &bx & &by,
                "and"
            );
            assert_eq!(
                val(or_128_128x128(x.dw0(), x.dw1(), y.dw0(), y.dw1())),
                &bx | &by,
                "or"
            );
        }
        assert_eq!(
            val(not_128_128(x.dw0(), x.dw1())),
            (BI::from(1) << 128) - 1 - val(x),
            "not"
        );
    }
}

#[test]
fn shifts_across_all_boundaries() {
    let counts = [0, 1, 7, 31, 63, 64, 65, 100, 127];
    for x in samples() {
        let bx = val(x);
        for n in counts {
            assert_eq!(
                val(shl_128_128(x.dw0(), x.dw1(), n)),
                mod128(&bx << n),
                "shl by {n}"
            );
            assert_eq!(
                val(shr_128_128(x.dw0(), x.dw1(), n)),
                &bx >> n,
                "shr by {n}"
            );
        }
    }
}

#[test]
fn cmp_is_unsigned_minus_one_zero_plus_one() {
    for x in samples() {
        for y in samples() {
            let expected = match val(x).cmp(&val(y)) {
                Ordering::Less => -1,
                Ordering::Equal => 0,
                Ordering::Greater => 1,
            };
            assert_eq!(
                cmp_int_128x128(x.dw0(), x.dw1(), y.dw0(), y.dw1()),
                expected,
                "cmp {} {}",
                x.0,
                y.0
            );
        }
    }
    // Spot-check the sign boundary explicitly: 2^64 vs 1.
    assert_eq!(cmp_int_128x128(0, 1, 1, 0), 1);
    assert_eq!(cmp_int_128x128(1, 0, 0, 1), -1);
}

#[test]
fn is_zero_from_lo_hi() {
    assert!(isZero_bool_128(0, 0));
    assert!(!isZero_bool_128(1, 0));
    assert!(!isZero_bool_128(0, 1));
    let v = fromLoHi_128_64x64(0xAAAA, 0xBBBB);
    assert_eq!(v.dw0(), 0xAAAA);
    assert_eq!(v.dw1(), 0xBBBB);
}

#[test]
fn mul64x64_is_exact_full_width() {
    for a in LIMBS {
        for b in LIMBS {
            assert_eq!(val(mul_128_64x64(a, b)), ubig(a) * ubig(b), "mul_128_64x64");
        }
    }
}

#[test]
fn sub_abs_absolute_difference_and_swap_flag() {
    for x in samples() {
        for y in samples() {
            let (bx, by) = (val(x), val(y));
            let d = subAbs_d128swap_128x128(x.dw0(), x.dw1(), y.dw0(), y.dw1());
            let abs_diff = if bx >= by { &bx - &by } else { &by - &bx };
            assert_eq!(big128(d.diffDw0, d.diffDw1), abs_diff, "|x-y|");
            assert_eq!(d.swap, by > bx, "swap == (y > x)");
        }
    }
}
