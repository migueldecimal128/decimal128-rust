// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// divRem_q128r64_192x64 (PrimitiveLayer.md D54) against a round-trip oracle
// (q*y + r == x, 0 <= r < y, via the crate's tested mul_256_256x128 and
// add_256_256x128), and the one-word-divisor branch of u256DivRem_128 /
// u256DivResidue_128 against the old full-quotient path (u256DivRem128 +
// 128-bit residue) that sqrt keeps.

use crate::primitive::*;

struct Rng(u64);

impl Rng {
    fn next_rand(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

// Round-trip oracle: q*y + r == x and 0 <= r < y uniquely determine (q, r).
fn check_primitive(x0: u64, x1: u64, x2: u64, y: u64) {
    let qr = divRem_q128r64_192x64(x0 as i64, x1 as i64, x2 as i64, y as i64);
    let qy = mul_256_256x128(qr.quotDw0, qr.quotDw1, 0, 0, y as i64, 0);
    let back = add_256_256x128(qy.dw0, qy.dw1, qy.dw2, qy.dw3, qr.remDw0, 0);
    assert!(
        back == U256::new(x0 as i64, x1 as i64, x2 as i64, 0) && (qr.remDw0 as u64) < y,
        "divRem_q128r64_192x64({x2:016x}:{x1:016x}:{x0:016x} / {y:016x}) round-trip fails"
    );
}

// New one-word branch vs the old full-quotient path: identical q, r, residue.
fn check_differential(x0: u64, x1: u64, x2: u64, y: u64) {
    let x = U256::new(x0 as i64, x1 as i64, x2 as i64, 0);
    let d = U128(y as u128);
    let old = u256DivRem128(x, d);
    let old_res = residueFromRemainderDivisor_128(old.remDw0, old.remDw1, d.dw0(), d.dw1());
    let got = u256DivRem_128(x, d);
    assert!(
        got.quotDw0 == old.quotDw0
            && got.quotDw1 == old.quotDw1
            && old.quotDw2 == 0
            && old.quotDw3 == 0
            && got.remDw0 == old.remDw0
            && got.remDw1 == old.remDw1,
        "u256DivRem_128 differs from old path (y={y:016x})"
    );
    let gr = u256DivResidue_128(x, d);
    assert!(
        gr.quotDw0 == old.quotDw0 && gr.quotDw1 == old.quotDw1 && gr.residue == old_res,
        "u256DivResidue_128 differs from old path (y={y:016x})"
    );
}

// Random (x2, y) with x2 <u y, the primitive's precondition.
fn rand_case(rng: &mut Rng) -> (u64, u64, u64, u64) {
    let bits = 1 + (rng.next_rand() % 64) as u32;
    let mut uy = rng.next_rand() >> (64 - bits);
    if uy < 2 {
        uy = 2;
    }
    let x0 = rng.next_rand();
    let x1 = rng.next_rand();
    let x2 = rng.next_rand() % uy;
    (x0, x1, x2, uy)
}

// Decimal digit count of the 128-bit value (c1:c0); 0 for zero.
fn digit_len(mut c0: u64, mut c1: u64) -> i64 {
    let mut n = 0;
    while c0 != 0 || c1 != 0 {
        let qr = divRem_q128r64_128x64(c0 as i64, c1 as i64, 10);
        c0 = qr.quotDw0 as u64;
        c1 = qr.quotDw1 as u64;
        n += 1;
    }
    n
}

#[test]
fn div192() {
    let mut rng = Rng(0x0D54_D54D_54D5_4D54);
    let m = u64::MAX;
    let ys: [u64; 13] = [
        1,
        2,
        3,
        10,
        0xFFFF,
        0x10000,
        0xFFFF_FFFF,
        0x1_0000_0000,
        1 << 62,
        1 << 63,
        m,
        999_999_999_999_999_999,
        1_000_000_000_000_000_000,
    ];
    let lows: [(u64, u64); 5] = [(0, 0), (m, m), (1, 0), (m, 0), (0, m)];
    for &y in &ys {
        for x2 in [0, 1, y / 2, y - 1] {
            if x2 >= y {
                continue;
            }
            for &(l0, l1) in &lows {
                check_primitive(l0, l1, x2, y);
                check_differential(l0, l1, x2, y);
            }
        }
    }
    for _ in 0..500_000 {
        let (x0, x1, x2, y) = rand_case(&mut rng);
        check_primitive(x0, x1, x2, y);
        check_differential(x0, x1, x2, y);
    }
    // The d128 divide's own inputs: a coefficient of dx digits scaled by 10^k
    // over every one-word divisor width dy (1..19 digits), k making the
    // quotient 34-35 digits (the WD scaled path).
    for _ in 0..200_000 {
        let dy = 1 + (rng.next_rand() % 19) as i64;
        let dx = 1 + (rng.next_rand() % 34) as i64;
        let lo = pow10_128_dw0(dy - 1) as u64;
        let y = lo + rng.next_rand() % (pow10_128_dw0(dy) as u64 - lo);
        let mut c0 = rng.next_rand();
        let mut c1 = rng.next_rand() >> 15;
        while digit_len(c0, c1) > dx {
            c0 = (c0 >> 3) | (c1 << 61);
            c1 >>= 3;
        }
        if c0 == 0 && c1 == 0 {
            continue;
        }
        let k = 34 - (digit_len(c0, c1) - dy);
        let x = mulPow10_256_128(c0 as i64, c1 as i64, k);
        assert!(
            x.dw3 == 0,
            "scaled dividend exceeds 192 bits (dx={dx} dy={dy} k={k})"
        );
        check_differential(x.dw0 as u64, x.dw1 as u64, x.dw2 as u64, y);
    }
}
