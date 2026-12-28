// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use crate::primitive::*;
use crate::test_support::*;

struct TC {
    name: &'static str,
    x: [i64; 4],
    y: u128,
}

#[rustfmt::skip]
const CASES: &[TC] = &[
    TC { name: "y in 64 bits, small", x: [0xDEADBEEFCAFEBABEu64 as i64, 0x12345678, 0x0, 0x0], y: 0xF4243 },
    TC { name: "y=1 (identity)", x: [0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64], y: 0x1 },
    TC { name: "y=UInt64.max, x=max256", x: [0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64], y: 0xFFFFFFFFFFFFFFFF },
    TC { name: "x<y, both 128-bit", x: [0x23456789ABCDEF01, 0x1, 0x0, 0x0], y: 0x20000000000000000 },
    TC { name: "x=y, both 128-bit", x: [0x123456789ABCDEF0, 0xDEADBEEFCAFEBABEu64 as i64, 0x0, 0x0], y: 0xDEADBEEFCAFEBABE123456789ABCDEF0 },
    TC { name: "x>y, both 128-bit, exact", x: [0x0, 0x5, 0x0, 0x0], y: 0x10000000000000000 },
    TC { name: "x>y, both 128-bit, with remainder", x: [0x7, 0x100, 0x0, 0x0], y: 0x10000000000000000 },
    TC { name: "x=2^128-1, y=2^65", x: [0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0x0, 0x0], y: 0x20000000000000000 },
    TC { name: "x=2^128-1, y=2^128-1", x: [0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0x0, 0x0], y: 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF },
    TC { name: "knuth y=2^65, x=2^200", x: [0x0, 0x0, 0x100, 0x0], y: 0x20000000000000000 },
    TC { name: "knuth y=2^65+1, x=max256", x: [0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64], y: 0x20000000000000001 },
    TC { name: "knuth y=2^96-1, x=max256", x: [0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64], y: 0xFFFFFFFFFFFFFFFFFFFFFFFF },
    TC { name: "knuth y=2^96, x=max256 (boundary n=3 vs n=4)", x: [0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64], y: 0x1000000000000000000000000 },
    TC { name: "knuth y=2^96+1, x=max256 (just over n=4 boundary)", x: [0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64], y: 0x1000000000000000000000001 },
    TC { name: "knuth y=2^127 (top bit only), x=max256", x: [0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64], y: 0x80000000000000000000000000000000 },
    TC { name: "knuth y=UInt128.max, x=max256", x: [0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64], y: 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF },
    TC { name: "knuth y=UInt128.max-1, x=max256", x: [0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64], y: 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFE },
    TC { name: "knuth messy n=3", x: [0xFEDCBA987654321, 0xFEDCBA9876543210u64 as i64, 0x123456789ABCDEF0, 0xDEADBEEFCAFEBABEu64 as i64], y: 0x1000000019E3779B97F4A7C15 },
    TC { name: "knuth messy n=4", x: [0x6666777788889999, 0x2222333344445555, 0xEEEEFFFF00001111u64 as i64, 0xAAAABBBBCCCCDDDDu64 as i64], y: 0xDEADBEEFCAFEBABE9E3779B97F4A7C15 },
    TC { name: "knuth y=2^96+3, x=y*7", x: [0x15, 0x0, 0x7, 0x0], y: 0x1000000000000000000000003 },
    TC { name: "knuth y=10^20, x=y*10", x: [0x35C9ADC5DEA00000, 0x36, 0x0, 0x0], y: 0x56BC75E2D63100000 },
    TC { name: "knuth y=10^25, x=y*7 (exact)", x: [0x9A8C08FA06000000u64 as i64, 0x39E713, 0x0, 0x0], y: 0x84595161401484A000000 },
    TC { name: "knuth bitLenDelta=1, n=3", x: [0xFFFFFFFFFFFFFFFFu64 as i64, 0xFFFFFFFFFFFFFFFFu64 as i64, 0x1, 0x0], y: 0x1000000008000000000000000 },
    TC { name: "knuth bitLenDelta=1, n=4", x: [0x0, 0x0, 0x0, 0xFFFFFFFFFFFFFFFFu64 as i64], y: 0x80000000000000000000000000000000 },
];

fn check(x: U256, y: u128, label: &str) {
    let qr = u256DivRem128(x, U128(y));
    let q = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
    let r = fromLoHi_128_64x64(qr.remDw0, qr.remDw1);

    // Remainder strictly less than divisor.
    assert!(r.0 < y, "remainder >= divisor for {label}");

    // Round-trip invariant: q * y + r == x.
    let product = mul_256_256x128(q.dw0, q.dw1, q.dw2, q.dw3, y as i64, (y >> 64) as i64);
    let reconstructed = add_256_256x128(
        product.dw0,
        product.dw1,
        product.dw2,
        product.dw3,
        r.dw0(),
        r.dw1(),
    );
    assert!(reconstructed == x, "round-trip failed for {label}");
}

#[test]
fn test_case() {
    for tc in CASES {
        check(U256::new(tc.x[0], tc.x[1], tc.x[2], tc.x[3]), tc.y, tc.name);
    }
}

#[test]
fn div_rem128_randomized() {
    let mut rng = SplitMix64(0x0256_0128_D1F0);
    for _ in 0..2_000 {
        let x = U256::new(
            rng.next() as i64,
            rng.next() as i64,
            rng.next() as i64,
            rng.next() as i64,
        );
        // Random y in (1, u128::MAX]; force at least one bit set.
        let y = rng.next_u128().max(2);
        check(x, y, "random");
    }
}
