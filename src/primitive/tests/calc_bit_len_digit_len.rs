// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use crate::primitive::*;
use crate::test_support::*;

const TCS: [(u128, i64); 4] = [
    (1, 1),
    (99999999999999999999999999999999999999, 38),
    (100000000000000000000000000000000000000, 39),
    (100000000000000000000000000000000000001, 39),
];

#[test]
fn test_cases() {
    for (a, expected) in TCS {
        let observed = digitLen_int_128(a as i64, (a >> 64) as i64);
        assert_eq!(
            observed, expected,
            "calcDigitLen({a}) = {observed}, expected {expected}"
        );
    }
}

// Boundary sweep ported from decimal128-kotlin TestCalcDigitCount64:
// every power of 10 is tested at 10^k - 1, 10^k, and 10^k + 1, since the
// bitLen-based estimate is only ever off at a power-of-10 boundary.

#[test]
fn boundary_sweep128() {
    assert_eq!(digitLen_int_128(0, 0), 0);
    assert_eq!(digitLen_int_128(-1, -1), 39);

    let mut p: u128 = 1; // 10^k
    for k in 0..=38 {
        // for k == 0, 10^0 - 1 == 0, which has digitLen 0 == k
        let pm1 = p - 1;
        let pp1 = p + 1;
        assert_eq!(
            digitLen_int_128(pm1 as i64, (pm1 >> 64) as i64),
            k,
            "10^{k} - 1"
        );
        assert_eq!(
            digitLen_int_128(p as i64, (p >> 64) as i64),
            k + 1,
            "10^{k}"
        );
        assert_eq!(
            digitLen_int_128(pp1 as i64, (pp1 >> 64) as i64),
            k + 1,
            "10^{k} + 1"
        );
        if k < 38 {
            p *= 10;
        }
    }
}

#[test]
fn boundary_sweep256() {
    assert_eq!(digitLen_int_256(0, 0, 0, 0), 0);
    assert_eq!(digitLen_int_256(-1, -1, -1, -1), 78);

    // bitLen 129: (129 * 1233) >> 12 == 38, exercises the max(_, 39) clamp
    assert_eq!(digitLen_int_256(0, 0, 1, 0), 39);

    let one = U256::one();
    let mut p = one; // 10^k
    for k in 0..=77 {
        // for k == 0, 10^0 - 1 == 0, which has digitLen 0 == k
        let pm1 = sub_256_256x256(
            p.dw0, p.dw1, p.dw2, p.dw3, one.dw0, one.dw1, one.dw2, one.dw3,
        );
        let pp1 = add_256_256x64(p.dw0, p.dw1, p.dw2, p.dw3, 1);
        assert_eq!(
            digitLen_int_256(pm1.dw0, pm1.dw1, pm1.dw2, pm1.dw3),
            k,
            "10^{k} - 1"
        );
        assert_eq!(
            digitLen_int_256(p.dw0, p.dw1, p.dw2, p.dw3),
            k + 1,
            "10^{k}"
        );
        assert_eq!(
            digitLen_int_256(pp1.dw0, pp1.dw1, pp1.dw2, pp1.dw3),
            k + 1,
            "10^{k} + 1"
        );
        if k < 77 {
            p = mul_256_256x64(p.dw0, p.dw1, p.dw2, p.dw3, 10);
        }
    }
}

#[test]
fn randomized128() {
    let mut rng = SplitMix64(0x0128_D161_7E11);
    for _ in 0..10_000 {
        let bit_len = rng.range(1, 128);
        let full = rng.next_u128();
        let x = full >> (128 - bit_len);
        let expected = if x == 0 {
            0
        } else {
            x.to_string().len() as i64
        };
        let observed = digitLen_int_128(x as i64, (x >> 64) as i64);
        assert_eq!(
            observed, expected,
            "calcDigitLen({x}) = {observed}, expected {expected}"
        );
    }
}

#[test]
fn randomized256() {
    let mut rng = SplitMix64(0x0256_D161_7E11);
    for _ in 0..2_000 {
        let digit_len = rng.range(1, 77);
        let mut s = rng.range(1, 9).to_string();
        for _ in 1..digit_len {
            s += &rng.range(0, 9).to_string();
        }
        let v = u256_of(&s.parse::<BI>().unwrap());
        let observed = digitLen_int_256(v.dw0, v.dw1, v.dw2, v.dw3);
        assert_eq!(
            observed, digit_len,
            "calcDigitLen({s}) = {observed}, expected {digit_len}"
        );
    }
}

fn expected_digit_len(v: &BI) -> i64 {
    if is_zero(v) {
        0
    } else {
        v.to_string().len() as i64
    }
}

#[test]
fn bit_len_and_digit_len_128() {
    let limbs: [i64; 5] = [0, 1, -1, i64::MIN, 0x0123_4567_89AB_CDEF];
    for hi in limbs {
        for lo in limbs {
            let v = big128(lo, hi);
            assert_eq!(bitLen_int_128(lo, hi), bit_len(&v), "bitLen {v}");
            assert_eq!(
                digitLen_int_128(lo, hi),
                expected_digit_len(&v),
                "digitLen {v}"
            );
        }
    }
}

#[test]
fn bit_len_and_digit_len_256() {
    let m: i64 = -1;
    let vals: [[i64; 4]; 8] = [
        [0, 0, 0, 0],
        [1, 0, 0, 0],
        [m, m, 0, 0],
        [m, m, m, 0],
        [m, m, m, m],
        [0x0123_4567_89AB_CDEF, 0xCAFE, 0xBEEF, 0x42],
        [0, 0, 1, 0],
        [0, 0, 0, 1],
    ];
    for x in vals {
        let v = big256(x[0], x[1], x[2], x[3]);
        assert_eq!(
            bitLen_int_256(x[0], x[1], x[2], x[3]),
            bit_len(&v),
            "bitLen {v}"
        );
        assert_eq!(
            digitLen_int_256(x[0], x[1], x[2], x[3]),
            expected_digit_len(&v),
            "digitLen {v}"
        );
    }
}
