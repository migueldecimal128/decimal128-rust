// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The Möller–Granlund DIV3BY2 step (divRem_q64r128_192x128x64_v_mg) against the
// BigInt oracle, with half the inputs drawn just below the divisor, where the
// quotient estimate reaches 2^64 - 1. The step once computed its remainder as
// (n1:n0) - (q+1)*d, and q + 1 wrapped to 0 there (wrong D128 quotients
// whenever a quotient limb was all ones).

use crate::primitive::*;
use crate::test_support::*;

fn big(hi: u64, lo: u64) -> BI {
    (BI::from(hi) << 64) + BI::from(lo)
}

/// One DIV3BY2 step on (n2:n1:n0) / (d1:d0), (n2:n1) < (d1:d0), d1's top bit set.
fn check(n2: u64, n1: u64, n0: u64, d1: u64, d0: u64) {
    let v = vReciprocal_64_128_mg(d1 as i64, d0 as i64);
    let s =
        divRem_q64r128_192x128x64_v_mg(n2 as i64, n1 as i64, n0 as i64, d1 as i64, d0 as i64, v);
    let num = (big(n2, n1) << 64) + BI::from(n0);
    let d = big(d1, d0);
    assert_eq!(
        BI::from(s.quotDw0 as u64),
        &num / &d,
        "q: n={n2}:{n1}:{n0} d={d1}:{d0}"
    );
    assert_eq!(
        big(s.remDw1 as u64, s.remDw0 as u64),
        &num % &d,
        "r: n={n2}:{n1}:{n0} d={d1}:{d0}"
    );
}

#[test]
fn div3by2_near_the_top_and_random() {
    let mut rng = SplitMix64(64);
    for t in 0..200_000 {
        let d1 = rng.next() | (1 << 63);
        let d0 = rng.next();
        let (mut n2, mut n1);
        if t % 2 == 0 {
            // (n2:n1) = d - 1 - small: the estimate lands on 2^64 - 1.
            let a = rng.next();
            let small = a >> (rng.next() % 64);
            let (lo, b) = d0.overflowing_sub(small);
            n1 = lo;
            n2 = d1.wrapping_sub(b as u64);
            let (lo2, b2) = n1.overflowing_sub(1);
            n1 = lo2;
            n2 = n2.wrapping_sub(b2 as u64);
        } else {
            n2 = rng.next() % d1;
            n1 = rng.next();
        }
        check(n2, n1, rng.next(), d1, d0);
    }
    // The extreme: (n2:n1) = d - 1 and n0 = 2^64 - 1, quotient 2^64 - 1.
    check(u64::MAX, u64::MAX - 1, u64::MAX, u64::MAX, u64::MAX);
    check((1 << 63) - 1, u64::MAX, u64::MAX, 1 << 63, 0); // (n2:n1) = d - 1
}
