// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Validates divPow10_q128res_192_recipmul (the 3x3 narrowed kernel: x / 10^pow10
// when A = x>>(pow10-1) < 2^191, pow10 1..77 -> 128-bit quotient;
// DivPow10RecipMul192WorkOrder.md) against two oracles: a self-contained
// round-trip (reconstruct r = x - q*10^k; assert 0 <= r < 10^k and the residue
// matches r vs 10^k/2), and -- PRIMARY -- bit-identity with the 4x4
// divPow10_q128res_256_recipmul. Domain: x < 2^256, q < 2^128, AND the 3x3 gate
// bitLen(x) <= 190 + pow10. Boundary vectors + a deterministic random sweep.

use crate::primitive::*;
use crate::test_support::SplitMix64;

fn u256_of_pow10(k: i64) -> U256 {
    if k <= 38 {
        U256::from_lo(pow10U128(k).0)
    } else {
        let i = k - 39;
        U256::new(
            pow10_256_dw0(i),
            pow10_256_dw1(i),
            pow10_256_dw2(i),
            pow10_256_dw3(i),
        )
    }
}

fn mul_q_tenk(q_dw0: i64, q_dw1: i64, ten_k: U256) -> U256 {
    let p0 = mul_256_128x128(q_dw0, q_dw1, ten_k.dw0, ten_k.dw1);
    let p1 = mul_256_128x128(q_dw0, q_dw1, ten_k.dw2, ten_k.dw3);
    add_256_256x256(p0.dw0, p0.dw1, p0.dw2, p0.dw3, 0, 0, p1.dw0, p1.dw1)
}

// A = x>>(k-1) < 2^191  <=>  bitLen(x) <= 190 + k (the 3x3 gate).
fn a_fits_191(x: U256, k: i64) -> bool {
    bitLen_int_256(x.dw0, x.dw1, x.dw2, x.dw3) <= 190 + k
}

fn check(x: U256, k: i64) {
    let g = divPow10_q128res_192_recipmul(x.dw0, x.dw1, x.dw2, x.dw3, k);
    // (1) round-trip oracle
    let ten_k = u256_of_pow10(k);
    let qy = mul_q_tenk(g.quotDw0, g.quotDw1, ten_k);
    let r = sub_256_256x256(x.dw0, x.dw1, x.dw2, x.dw3, qy.dw0, qy.dw1, qy.dw2, qy.dw3);
    assert!(qy <= x, "quotient too large (k={k})");
    assert!(r < ten_k, "remainder >= divisor (k={k})");
    let half = shr1_256_256(ten_k.dw0, ten_k.dw1, ten_k.dw2, ten_k.dw3);
    let expect = if r == U256::zero() {
        RESIDUE_EXACT
    } else if r < half {
        RESIDUE_LT_HALF
    } else if r == half {
        RESIDUE_HALF
    } else {
        RESIDUE_GT_HALF
    };
    assert!(g.residue == expect, "residue (k={k})");
    // (2) PRIMARY: bit-identical to the 4x4 256-kernel
    let g256 = divPow10_q128res_256_recipmul(x.dw0, x.dw1, x.dw2, x.dw3, k);
    assert!(
        g.quotDw0 == g256.quotDw0 && g.quotDw1 == g256.quotDw1 && g.residue == g256.residue,
        "3x3 != 4x4 (k={k})"
    );
}

fn max_q(k: i64) -> u128 {
    if k <= 38 {
        u128::MAX
    } else {
        let g = divPow10_q128res_256_recipmul(-1, -1, -1, -1, k);
        ((g.quotDw1 as u64 as u128) << 64) | (g.quotDw0 as u64 as u128)
    }
}

#[test]
fn recipmul192_boundary_vectors_all_k() {
    let max256 = U256::new(-1, -1, -1, -1);
    let one = U256::new(1, 0, 0, 0);
    for k in 1..=77 {
        let ten_k = u256_of_pow10(k);
        let half = shr1_256_256(ten_k.dw0, ten_k.dw1, ten_k.dw2, ten_k.dw3);
        let half_m1 = sub_256_256x256(half.dw0, half.dw1, half.dw2, half.dw3, 1, 0, 0, 0);
        let half_p1 = add_256_256x256(half.dw0, half.dw1, half.dw2, half.dw3, 1, 0, 0, 0);
        let ten_k_m1 = sub_256_256x256(ten_k.dw0, ten_k.dw1, ten_k.dw2, ten_k.dw3, 1, 0, 0, 0);
        let mq = max_q(k);
        let ms: [u128; 7] = [0, 1, 2, 3, mq / 2, mq.wrapping_sub(1), mq];
        let offsets = [U256::zero(), one, half_m1, half, half_p1, ten_k_m1];
        for &m in ms.iter() {
            if m > mq {
                continue;
            }
            let base = mul_q_tenk(m as i64, (m >> 64) as i64, ten_k);
            let room = sub_256_256x256(
                max256.dw0, max256.dw1, max256.dw2, max256.dw3, base.dw0, base.dw1, base.dw2,
                base.dw3,
            );
            for off in offsets {
                if off > room {
                    continue;
                }
                let x = add_256_256x256(
                    base.dw0, base.dw1, base.dw2, base.dw3, off.dw0, off.dw1, off.dw2, off.dw3,
                );
                if a_fits_191(x, k) {
                    check(x, k);
                }
            }
        }
    }
}

#[test]
fn recipmul192_random_sweep_all_k() {
    let mut rng = SplitMix64(0x0192_0192_0192_0192);
    for k in 1..=77 {
        let ten_k = u256_of_pow10(k);
        for _ in 0..1500 {
            if k <= 38 {
                let q = rng.next_u128();
                let r = rng.next_u128() % pow10U128(k).0;
                let base = mul_q_tenk(q as i64, (q >> 64) as i64, ten_k);
                let x = add_256_256x256(
                    base.dw0,
                    base.dw1,
                    base.dw2,
                    base.dw3,
                    r as i64,
                    (r >> 64) as i64,
                    0,
                    0,
                );
                if a_fits_191(x, k) {
                    check(x, k);
                }
            } else {
                let x = U256::new(
                    rng.next() as i64,
                    rng.next() as i64,
                    rng.next() as i64,
                    rng.next() as i64,
                );
                if a_fits_191(x, k) {
                    check(x, k);
                }
            }
        }
    }
}

// MARK: - Dispatch (BigInt oracle)

use crate::core_::div_256_pow10_q128res;
use crate::test_support::{BI, big128, random_below, ten, u256_of};

fn big_fits_191(x: &BI, k: i64) -> bool {
    (x >> (k - 1)) < (BI::from(1) << 191)
}

fn expected_residue_big(r: &BI, pow: &BI) -> Residue {
    if *r == BI::from(0) {
        return RESIDUE_EXACT;
    }
    match (r << 1u32).cmp(pow) {
        core::cmp::Ordering::Less => RESIDUE_LT_HALF,
        core::cmp::Ordering::Equal => RESIDUE_HALF,
        core::cmp::Ordering::Greater => RESIDUE_GT_HALF,
    }
}

// The dispatch gate: bitLen(x) <= 190 + pow10  <=>  A = x>>(pow10-1) < 2^191.
#[test]
fn dispatch_gate_equivalence() {
    let mut rng = SplitMix64(0x0DE7_0DE7_0DE7_0DE7);
    let two256 = BI::from(1) << 256;
    let mut checked = 0;
    for k in 1..=77 {
        for _ in 0..500 {
            let x = random_below(&two256, &mut rng);
            let xu = u256_of(&x);
            let bl = bitLen_int_256(xu.dw0, xu.dw1, xu.dw2, xu.dw3);
            assert_eq!(
                bl <= 190 + k,
                big_fits_191(&x, k),
                "gate mismatch k={k} x={x}"
            );
            checked += 1;
        }
    }
    println!("recipmul192 gate: validated {checked} predicates");
    assert!(checked > 0);
}

// The Core dispatcher (div_256_pow10_q128res) must be correct on both sides of
// the gate: 3x3 when A < 2^191, 4x4 otherwise. Inputs have x.hi != 0 (256-path)
// and straddle the A = 2^191 threshold where it is reachable (k >= ~28).
#[test]
fn dispatch_correct_both_branches() {
    let mut rng = SplitMix64(0x0C0F_FEE0_C0FF_EE00);
    let one = BI::from(1);
    let two128 = &one << 128;
    let two256m1 = (&one << 256) - &one;
    let (mut took192, mut took256) = (0, 0);
    for k in 1..=77 {
        let pow_k = ten(k);
        let mut max_q = &two128 - &one;
        let max_q_by_x = &two256m1 / &pow_k;
        if max_q_by_x < max_q {
            max_q = max_q_by_x;
        }
        let max_q_excl = &max_q + &one;
        for _ in 0..400 {
            let q = random_below(&max_q_excl, &mut rng);
            let r = random_below(&pow_k, &mut rng);
            let x = &q * &pow_k + &r;
            if x < two128 || x > two256m1 {
                continue; // x.hi != 0, < 2^256
            }
            let g = div_256_pow10_q128res(u256_of(&x), k);
            assert_eq!(
                big128(g.quotDw0, g.quotDw1),
                q,
                "dispatch quot 10^{k} x={x}"
            );
            assert_eq!(
                g.residue,
                expected_residue_big(&r, &pow_k),
                "dispatch residue 10^{k} x={x}"
            );
            if big_fits_191(&x, k) {
                took192 += 1;
            } else {
                took256 += 1;
            }
        }
    }
    println!("recipmul192 dispatch: 3x3-branch {took192}, 4x4-branch {took256}");
    assert!(took192 > 0 && took256 > 0); // both branches genuinely exercised
}
