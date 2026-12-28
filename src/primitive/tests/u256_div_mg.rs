// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Correctness sweep for the Möller–Granlund reciprocal divides that replaced
// Knuth Algorithm D. The oracle is the independent round-trip identity
// `q*y + r == x` with `0 <= r < y`, which uniquely determines (q, r) — so these
// checks need no reference divider. Covers all three production entry points:
//   - div_256_128_q128r128_mg   (≤128-bit-quotient divide hot path, Alg. 5 ×2)
//   - div_256_128_q256r128_mg   (full-quotient sqrt/D38 path, Alg. 5 loop)
//   - divRem_q256r64_256x64     (33–64-bit divisor arm, Alg. 4 ×4)

use crate::primitive::*;
use crate::test_support::*;

// 10^34 — the divFnzFnz numerator scale for equal-length operands.
const P10_34: u128 = 10_000_000_000_000_000_000_000_000_000_000_000;

/// Deterministic class-N divide input: scaledNumerator = cx * 10^34 (U256),
/// divisor = cy (U128), cx, cy ∈ [10^33, 10^34) → ~34-digit quotient (< 2^128)
/// and cy > 2^96 (the common D128 divide shape).
fn make_case(rng: &mut SplitMix64) -> (U256, u128) {
    let lo33: u128 = 1_000_000_000_000_000_000_000_000_000_000_000; // 10^33
    let span = P10_34 - lo33;
    let mut coeff = || lo33 + (rng.next_u128() % span);
    let (cx, cy) = (coeff(), coeff());
    (mul_256_128x128_typed(cx, P10_34), cy)
}

/// Round-trip oracle: q*y + r == x and r < y (y is 128-bit).
fn check_round_trip(x: U256, y: u128, q: U256, r: u128, label: &str) {
    assert!(r < y, "remainder >= divisor ({label})");
    let prod = mul_256_256x128(q.dw0, q.dw1, q.dw2, q.dw3, y as i64, (y >> 64) as i64);
    let recon = add_256_256x128(
        prod.dw0,
        prod.dw1,
        prod.dw2,
        prod.dw3,
        r as i64,
        (r >> 64) as i64,
    );
    assert!(recon == x, "round-trip q*y+r != x ({label}) y={y}");
}

// MARK: - 2-step divide hot path (q ≤ 128 bits)

#[test]
fn div_hot_path_class_n_randomized() {
    let mut rng = SplitMix64(0x0D1F_0001);
    for _ in 0..50_000 {
        let (x, y) = make_case(&mut rng);
        let mg = div_256_128_q128r128_mg(x, U128(y));
        let q = U256::new(mg.quotDw0, mg.quotDw1, 0, 0);
        let r = fromLoHi_128_64x64(mg.remDw0, mg.remDw1).0;
        check_round_trip(x, y, q, r, "classN");
    }
}

#[test]
fn div_hot_path_broad_sweep() {
    let mut rng = SplitMix64(0x0D1F_0002);
    let mut checked = 0;
    for _ in 0..200_000 {
        // Divisor: random, forced > 2^64, varied top-limb bit-length.
        let y_shift = rng.range(0, 63);
        let y_hi = (rng.next().max(1) >> y_shift) | 1;
        let y = ((y_hi as u128) << 64) | (rng.next() as u128);
        // Dividend: random 256-bit, varied size.
        let x_shift = rng.range(0, 127);
        let x_lo = rng.next_u128();
        let x_hi = rng.next_u128() >> x_shift;
        let x = U256::from_hi_lo(x_hi, x_lo);
        // In-contract for the 2-step wrapper: x > 2^128 and quotient ≤ 128 bits (xHi < y).
        if isZero_bool_128(x.dw2, x.dw3) || x_hi >= y {
            continue;
        }
        let mg = div_256_128_q128r128_mg(x, U128(y));
        let q = U256::new(mg.quotDw0, mg.quotDw1, 0, 0);
        let r = fromLoHi_128_64x64(mg.remDw0, mg.remDw1).0;
        check_round_trip(x, y, q, r, "broad2step");
        checked += 1;
    }
    assert!(checked > 50_000, "too few in-contract cases ({checked})");
}

// MARK: - Full-quotient path (q up to ~192 bits; sqrt / D38)

#[test]
fn div_full_quotient_broad_sweep() {
    let mut rng = SplitMix64(0x0D1F_0003);
    let mut checked = 0;
    for _ in 0..200_000 {
        let y_shift = rng.range(0, 63);
        let y_hi = (rng.next().max(1) >> y_shift) | 1;
        let y = ((y_hi as u128) << 64) | (rng.next() as u128);
        let x_lo = rng.next_u128();
        let x_hi = rng.next_u128();
        let x = U256::from_hi_lo(x_hi, x_lo);
        // General path contract: x > 2^128 and y > 2^64. Quotient may exceed 128 bits.
        if isZero_bool_128(x.dw2, x.dw3) {
            continue;
        }
        let mg = div_256_128_q256r128_mg(x, U128(y));
        let q = U256::new(mg.quotDw0, mg.quotDw1, mg.quotDw2, mg.quotDw3);
        let r = fromLoHi_128_64x64(mg.remDw0, mg.remDw1).0;
        check_round_trip(x, y, q, r, "fullQuot");
        checked += 1;
    }
    assert!(checked > 50_000, "too few in-contract cases ({checked})");
}

// MARK: - 33–64-bit divisor arm (Alg. 4 ×4, via the canonical dispatcher)

#[test]
fn div256by64_arm_broad_sweep() {
    let mut rng = SplitMix64(0x0D1F_0004);
    let mut checked = 0;
    for _ in 0..200_000 {
        // 33–64-bit divisor, not a power of two (so it reaches the M&G arm).
        let mut d0 = rng.next().max(1);
        d0 |= 1u64 << 32; // ensure > 2^32
        if (d0 & d0.wrapping_sub(1)) == 0 {
            d0 |= 3; // avoid power of two
        }
        let x_lo = rng.next_u128();
        let x_hi = rng.next_u128();
        let x = U256::from_hi_lo(x_hi, x_lo);

        let qr = divRem_q256r64_256x64(x.dw0, x.dw1, x.dw2, x.dw3, d0 as i64);
        let q = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
        let r = qr.remDw0 as u64 as u128;
        check_round_trip(x, d0 as u128, q, r, "arm256by64");
        checked += 1;
    }
    assert!(checked > 100_000, "too few cases ({checked})");
}
