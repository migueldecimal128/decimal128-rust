// Validates divPow10_q128res_128_recipmul (single reciprocal-multiply kernel for
// x / 10^pow10, pow10 1..38) against the native u128 div/rem oracle: per-k
// boundary vectors around each residue transition (including top-of-range, the
// worst case for reciprocal exactness) and a deterministic random sweep. The
// oracle is the definition of the result, so any disagreement is a kernel (or
// M/S table) defect.

use crate::primitive::*;

fn expected_residue(rem: u128, div: u128) -> i64 {
    if rem == 0 {
        0
    } else {
        let d2 = rem * 2; // no overflow: 2*10^38 < 2^128
        1 + (d2 >= div) as i64 + (d2 > div) as i64
    }
}

fn check(x: u128, k: i64) {
    let div = pow10U128(k).0;
    let g = divPow10_q128res_128_recipmul(x as i64, (x >> 64) as i64, k);
    let q = fromLoHi_128_64x64(g.quotDw0, g.quotDw1).0;
    assert!(q == x / div, "recipmul quot x={x} k={k}");
    assert!(
        g.residue == expected_residue(x % div, div),
        "recipmul residue x={x} k={k}"
    );
}

// SplitMix64: deterministic, reproducible across runs and platforms.
struct SplitMix64 {
    state: u64,
}
impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn next_u128(&mut self) -> u128 {
        let lo = self.next() as u128;
        let hi = self.next() as u128;
        (hi << 64) | lo
    }
}

#[test]
fn recipmul_boundary_vectors_all_k() {
    // m*10^k + {0,1,half-1,half,half+1,10^k-1} for m in {0,1,2,3, maxM/2,
    // maxM-1, maxM}, where maxM is the largest m keeping x <= u128::MAX so the
    // top-of-range cases land exactly on the EXACT/HALF residue transitions.
    let mut k: i64 = 1;
    while k <= 38 {
        let ten_k = pow10U128(k).0;
        let half = ten_k >> 1;
        let max_m = (u128::MAX - (ten_k - 1)) / ten_k;
        let ms: [u128; 7] = [0, 1, 2, 3, max_m / 2, max_m.saturating_sub(1), max_m];
        for m in ms {
            if m > max_m {
                continue; // m*10^k + (10^k-1) would overflow u128
            }
            let base = m * ten_k;
            check(base, k); // EXACT
            check(base + 1, k); // LT (low)
            check(base + (half - 1), k); // LT (near half)
            check(base + half, k); // HALF
            check(base + (half + 1), k); // GT (near half)
            check(base + (ten_k - 1), k); // GT (high)
        }
        k += 1;
    }
}

#[test]
fn recipmul_random_sweep_all_k() {
    let mut rng = SplitMix64 {
        state: 0x1234_5678_9ABC_DEF0,
    };
    let mut k: i64 = 1;
    while k <= 38 {
        for _ in 0..2000 {
            // Vary magnitude: mask to a random bit length so small dividends are
            // covered alongside full-width ones.
            let bits = (rng.next() % 128) + 1; // 1..=128
            let raw = rng.next_u128();
            let x = if bits >= 128 {
                raw
            } else {
                raw & ((1u128 << bits) - 1)
            };
            check(x, k);
        }
        k += 1;
    }
}
