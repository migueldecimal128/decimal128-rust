// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use crate::primitive::*;
use crate::test_support::*;

struct TC {
    name: &'static str,
    x: &'static str, // decimal string for U256
    pow10: i64,
    expected_q: &'static str, // decimal string for U256
    expected_r: u64,
}

#[rustfmt::skip]
const CASES: &[TC] = &[
    TC { name: "pow10=1, x=0", x: "0", pow10: 1, expected_q: "0", expected_r: 0 },
    TC { name: "pow10=1, x=10 (exact)", x: "10", pow10: 1, expected_q: "1", expected_r: 0 },
    TC { name: "pow10=1, x=27", x: "27", pow10: 1, expected_q: "2", expected_r: 7 },
    TC { name: "pow10=1, x=9 (less than divisor)", x: "9", pow10: 1, expected_q: "0", expected_r: 9 },
    TC { name: "pow10=1, x=UInt64.max", x: "18446744073709551615", pow10: 1, expected_q: "1844674407370955161", expected_r: 5 },
    TC { name: "pow10=2, x=12345", x: "12345", pow10: 2, expected_q: "123", expected_r: 45 },
    TC { name: "pow10=3, x=1234567890", x: "1234567890", pow10: 3, expected_q: "1234567", expected_r: 890 },
    TC { name: "pow10=4, x=99999 (exact-1)", x: "99999", pow10: 4, expected_q: "9", expected_r: 9999 },
    TC { name: "pow10=4, x=2^128-1 (exercises 54_172 kernel)", x: "340282366920938463463374607431768211455", pow10: 4, expected_q: "34028236692093846346337460743176821", expected_r: 1455 },
    TC { name: "pow10=4, x=2^192-1 (exercises 54_226 kernel)", x: "6277101735386680763835789423207666416102355444464034512895", pow10: 4, expected_q: "627710173538668076383578942320766641610235544446403451", expected_r: 2895 },
    TC { name: "pow10=4, x=10^77-1 (max 77-digit value, exercises 54_256 kernel)", x: "99999999999999999999999999999999999999999999999999999999999999999999999999999", pow10: 4, expected_q: "9999999999999999999999999999999999999999999999999999999999999999999999999", expected_r: 9999 },
    TC { name: "pow10=5, x=10^10 (exact)", x: "10000000000", pow10: 5, expected_q: "100000", expected_r: 0 },
    TC { name: "pow10=6, x=10^12+1", x: "1000000000001", pow10: 6, expected_q: "1000000", expected_r: 1 },
    TC { name: "pow10=7, x=10^15-1", x: "999999999999999", pow10: 7, expected_q: "99999999", expected_r: 9999999 },
    TC { name: "pow10=10, x=10^20", x: "100000000000000000000", pow10: 10, expected_q: "10000000000", expected_r: 0 },
    TC { name: "pow10=13, x=10^26 (exact)", x: "100000000000000000000000000", pow10: 13, expected_q: "10000000000000", expected_r: 0 },
    TC { name: "pow10=10, x=2^128", x: "340282366920938463463374607431768211456", pow10: 10, expected_q: "34028236692093846346337460743", expected_r: 1768211456 },
    TC { name: "pow10=10, x=2^192-1 (exercises 32_192 kernel)", x: "6277101735386680763835789423207666416102355444464034512895", pow10: 10, expected_q: "627710173538668076383578942320766641610235544446", expected_r: 4034512895 },
    TC { name: "pow10=10, x=10^77-1 (max 77-digit value, exercises 54_256 kernel)", x: "9999999999_9999999999_9999999999_9999999999_9999999999_9999999999_9999999999_9999999", pow10: 10, expected_q: "9999999999999999999999999999999999999999999999999999999999999999999", expected_r: 9999999999 },
    TC { name: "pow10=13, x=10^77-1 (max 77-digit value, exercises 54_256 kernel)", x: "9999999999_9999999999_9999999999_9999999999_9999999999_9999999999_9999999999_9999999", pow10: 13, expected_q: "9999999999999999999999999999999999999999999999999999999999999999", expected_r: 9999999999999 },
    TC { name: "pow10=5, x=2^64 (just over 64-bit boundary)", x: "18446744073709551616", pow10: 5, expected_q: "184467440737095", expected_r: 51616 },
    TC { name: "pow10=5, x=2^128 (just over 128-bit boundary)", x: "340282366920938463463374607431768211456", pow10: 5, expected_q: "3402823669209384634633746074317682", expected_r: 11456 },
    TC { name: "pow10=5, x=2^192 (just over 192-bit boundary)", x: "6277101735386680763835789423207666416102355444464034512896", pow10: 5, expected_q: "62771017353866807638357894232076664161023554444640345", expected_r: 12896 },
];

fn to_u256(s: &str) -> U256 {
    u256_of(&s.replace('_', "").parse::<BI>().unwrap())
}

#[test]
fn barrett_div_pow10() {
    for tc in CASES {
        let x = to_u256(tc.x);
        let expected_q = to_u256(tc.expected_q);

        let qr = divPow10_q256r64_256_barrett(x.dw0, x.dw1, x.dw2, x.dw3, tc.pow10);
        let q = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
        let r = qr.remDw0 as u64;

        assert!(
            q == expected_q,
            "quotient mismatch for {}: expected {}",
            tc.name,
            tc.expected_q
        );
        assert_eq!(r, tc.expected_r, "remainder mismatch for {}", tc.name);

        // Round-trip: q * 10^pow10 + r == x
        let pow10_value = pow10_128_dw0(tc.pow10);
        let product = mul_256_256x64(q.dw0, q.dw1, q.dw2, q.dw3, pow10_value);
        let reconstructed =
            add_256_256x64(product.dw0, product.dw1, product.dw2, product.dw3, r as i64);
        assert!(reconstructed == x, "round-trip failed for {}", tc.name);
    }
}

#[test]
fn barrett_div_pow10_randomized() {
    let mut rng = SplitMix64(0x0BA2_2E77_D1F0_0010);
    for _ in 0..1_000 {
        let x = U256::new(
            rng.next() as i64,
            rng.next() as i64,
            rng.next() as i64,
            rng.next() as i64,
        );
        let pow10 = rng.range(1, 13);

        let qr = divPow10_q256r64_256_barrett(x.dw0, x.dw1, x.dw2, x.dw3, pow10);
        let q = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
        let r = qr.remDw0 as u64;

        let pow10_value = pow10_128_dw0(pow10) as u64;
        assert!(r < pow10_value, "remainder out of range");

        let product = mul_256_256x64(q.dw0, q.dw1, q.dw2, q.dw3, pow10_value as i64);
        let reconstructed =
            add_256_256x64(product.dw0, product.dw1, product.dw2, product.dw3, r as i64);
        assert!(
            reconstructed == x,
            "random round-trip failed: pow10={pow10}, r={r}"
        );
    }
}

// MARK: - 64-bit Barrett step and the 128-bit divide (native u128 oracle)

const DW64: [i64; 9] = [
    0,
    1,
    9,
    10,
    99,
    -1,
    i64::MIN,
    0x0123_4567_89AB_CDEF,
    1_000_000_000_000_000_000,
];

const X128: [(i64, i64); 8] = [
    (0, 0),
    (1, 0),
    (9, 0),
    (10, 0),
    (-1, 0),
    (-1, -1),
    (0x0123_4567_89AB_CDEF, 0x0000_0000_DEAD_BEEF),
    (-1, 0x0000_FFFF_FFFF_FFFF),
];

#[test]
fn barrett_step_matches_unsigned_div_rem() {
    for i in 1..=13 {
        let denom = pow5_64(i);
        let mu = BARRETT_POW5_MU[i as usize] as i64;
        for dw in DW64 {
            let r = divRem_q64r64_64x64x64_mu_barrettStep(dw, denom, mu);
            let (q, rem) = ((dw as u64) / (denom as u64), (dw as u64) % (denom as u64));
            assert_eq!(r.quotDw0 as u64, q, "q {} / 5^{i}", dw as u64);
            assert_eq!(r.remDw0 as u64, rem, "r {} % 5^{i}", dw as u64);
        }
    }
}

#[test]
fn barrett_pow10_exact_quotient_and_remainder() {
    for (x0, x1) in X128 {
        let x = fromLoHi_128_64x64(x0, x1).0;
        for p in 1..=13 {
            let d = pow10_128_dw0(p) as u128;
            let (q, rem) = (x / d, x % d);
            let r = divPow10_q128r64_128_barrett(x0, x1, p);
            assert_eq!(
                fromLoHi_128_64x64(r.quotDw0, r.quotDw1).0,
                q,
                "q {x} / 10^{p}"
            );
            assert_eq!(r.remDw0 as u64 as u128, rem, "r {x} % 10^{p}");
        }
    }
}
