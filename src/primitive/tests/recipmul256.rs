// Validates divPow10_q128res_256_recipmul (256-bit dividend / coefficient > 128
// bits -> 128-bit quotient, pow10 1..77; PrimitiveLayer.md D47) against a
// round-trip oracle: from the kernel's (q, residue), reconstruct r = x - q*10^k
// and assert 0 <= r < 10^k (q correct) and that the residue matches the exact
// comparison of r against 10^k/2. This needs no big-integer reference -- the
// round-trip uniquely determines (q, residue). Covers per-k boundary vectors
// hitting the residue transitions exactly at small q AND at top-of-range (the
// worst case for reciprocal exactness), plus a deterministic random sweep.

use crate::primitive::*;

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

// q * 10^k for q < 2^128, computed as the low 256 bits via two non-guarded
// 128x128->256 partials (mul_256_256x256 asserts no overflow even for products
// in [2^256-2^129, 2^256), so it can't be used near the top of range). The
// caller guarantees the true product is < 2^256, so the dropped bits are zero.
fn mul_q_tenk(q_dw0: i64, q_dw1: i64, ten_k: U256) -> U256 {
    let p0 = mul_256_128x128(q_dw0, q_dw1, ten_k.dw0, ten_k.dw1); // q * lo128(10^k)
    let p1 = mul_256_128x128(q_dw0, q_dw1, ten_k.dw2, ten_k.dw3); // q * hi128(10^k)
    // result = p0 + (p1's low 128 bits << 128)
    add_256_256x256(p0.dw0, p0.dw1, p0.dw2, p0.dw3, 0, 0, p1.dw0, p1.dw1)
}

// The round-trip check: kernel(x) must give q,residue consistent with the exact
// x / 10^k, verified by reconstructing r = x - q*10^k.
fn check(x: U256, k: i64) {
    let g = divPow10_q128res_256_recipmul(x.dw0, x.dw1, x.dw2, x.dw3, k);
    let ten_k = u256_of_pow10(k);
    let qy = mul_q_tenk(g.quotDw0, g.quotDw1, ten_k);
    let r = sub_256_256x256(x.dw0, x.dw1, x.dw2, x.dw3, qy.dw0, qy.dw1, qy.dw2, qy.dw3);
    assert!(qy <= x, "quotient too large (k={k})"); // q*10^k <= x: q not too big
    assert!(r < ten_k, "remainder >= divisor (k={k})"); // r < 10^k: q not too small
    // residue: compare r against 10^k / 2 (avoids 2*r overflowing U256 at k=77).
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
}

// The largest quotient keeping x < 2^256 with q < 2^128. For k <= 38 the q < 2^128
// bound binds (10^k * 2^128 < 2^256); for k >= 39 it is floor((2^256-1)/10^k),
// which the kernel itself computes for x = 2^256-1 (in contract there since the
// quotient is then < 2^128) -- self-validated by the round-trip on that input.
fn max_q(k: i64) -> u128 {
    if k <= 38 {
        u128::MAX
    } else {
        let g = divPow10_q128res_256_recipmul(-1, -1, -1, -1, k);
        ((g.quotDw1 as u64 as u128) << 64) | (g.quotDw0 as u64 as u128)
    }
}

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
        ((self.next() as u128) << 64) | (self.next() as u128)
    }
}

#[test]
fn recipmul256_boundary_vectors_all_k() {
    // m*10^k + {0, 1, half-1, half, half+1, 10^k-1} for m in {0,1,2,3, maxQ/2,
    // maxQ-1, maxQ}: maxQ is the largest quotient keeping x < 2^256, so the
    // top-of-range cases land exactly on the EXACT/HALF/GT residue transitions.
    let max256 = U256::new(-1, -1, -1, -1); // 2^256 - 1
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
            // room = (2^256-1) - base: an offset is in range iff off <= room.
            let room = sub_256_256x256(
                max256.dw0, max256.dw1, max256.dw2, max256.dw3, base.dw0, base.dw1, base.dw2,
                base.dw3,
            );
            for off in offsets {
                if off > room {
                    continue; // x = base + off would exceed 2^256 - 1
                }
                let x = add_256_256x256(
                    base.dw0, base.dw1, base.dw2, base.dw3, off.dw0, off.dw1, off.dw2, off.dw3,
                );
                check(x, k);
            }
        }
    }
}

#[test]
fn recipmul256_random_sweep_all_k() {
    let mut rng = SplitMix64 {
        state: 0x0F1E_2D3C_4B5A_6987,
    };
    for k in 1..=77 {
        let ten_k = u256_of_pow10(k);
        for _ in 0..1500 {
            if k <= 38 {
                // 10^k fits u128; any q < 2^128 keeps x < 2^256. x = q*10^k + r.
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
                check(x, k);
            } else {
                // 10^k * 2^128 >= 2^256, so any U256 x has x/10^k < 2^128: feed a
                // full-range random x (its remainder spans all of [0, 10^k)).
                let x = U256::new(
                    rng.next() as i64,
                    rng.next() as i64,
                    rng.next() as i64,
                    rng.next() as i64,
                );
                check(x, k);
            }
        }
    }
}
