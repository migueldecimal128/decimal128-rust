// Knuth Algorithm D multi-word division (base 2^32) over a fixed 32-slot scratch
// buffer, specialized for a 128-bit divisor whose top 64 bits are nonzero. Each
// slot holds one base-2^32 limb zero-extended into an i64. The BCE mask 0x1F
// wraps indices modulo 32.
//
// Scratch layout: 0 sentinel | 1..9 UN (normalized dividend) | 10..17 VN
// (normalized divisor) | 18..25 Q (quotient) | 26..31 unused.

use crate::primitive::{
    Quot256Rem128, U128, U256, bitLen_int_256, clz_int_64, hi32_64, lo32_64, ucmp_int_64x64,
    udiv_64_64x64, ushr_64_64,
};

type KnuthScratch = [i64; 32];

const KNUTHD_BCE: i64 = 0x1F;
const KNUTHD_UN: i64 = 1;
const KNUTHD_VN: i64 = 10;
const KNUTHD_Q: i64 = 18;

#[inline(always)]
fn idx(i: i64) -> usize {
    (i & KNUTHD_BCE) as usize
}

#[inline(always)]
fn loadDividendIntoScratch(scratch: &mut KnuthScratch, x: U256) {
    scratch[idx(KNUTHD_UN)] = lo32_64(x.dw0);
    scratch[idx(KNUTHD_UN + 1)] = hi32_64(x.dw0);
    scratch[idx(KNUTHD_UN + 2)] = lo32_64(x.dw1);
    scratch[idx(KNUTHD_UN + 3)] = hi32_64(x.dw1);
    scratch[idx(KNUTHD_UN + 4)] = lo32_64(x.dw2);
    scratch[idx(KNUTHD_UN + 5)] = hi32_64(x.dw2);
    scratch[idx(KNUTHD_UN + 6)] = lo32_64(x.dw3);
    scratch[idx(KNUTHD_UN + 7)] = hi32_64(x.dw3);
    // scratch[KNUTHD_UN + 8] stays 0 (high guard)
}

#[inline(always)]
fn assembleU256FromScratch(scratch: &KnuthScratch, offset: i64) -> U256 {
    let w0 = (scratch[idx(offset + 1)] << 32) | scratch[idx(offset)];
    let w1 = (scratch[idx(offset + 3)] << 32) | scratch[idx(offset + 2)];
    let w2 = (scratch[idx(offset + 5)] << 32) | scratch[idx(offset + 4)];
    let w3 = (scratch[idx(offset + 7)] << 32) | scratch[idx(offset + 6)];
    U256::new(w0, w1, w2, w3)
}

/// Knuth D specialized for a 128-bit divisor with nonzero top 64 bits.
pub(crate) fn div_256_128_q256r128_knuth(x: U256, y0: U128) -> Quot256Rem128 {
    verify!("", (y0.0 >> 64) != 0);
    verify!("", bitLen_int_256(x.dw0, x.dw1, x.dw2, x.dw3) > 128);

    let mut scratch: KnuthScratch = [0; 32];

    loadDividendIntoScratch(&mut scratch, x);
    let m = ((bitLen_int_256(x.dw0, x.dw1, x.dw2, x.dw3) - 1) >> 5) + 1;

    // Load 4 limbs of divisor.
    scratch[idx(KNUTHD_VN)] = lo32_64(y0.dw0());
    scratch[idx(KNUTHD_VN + 1)] = hi32_64(y0.dw0());
    scratch[idx(KNUTHD_VN + 2)] = lo32_64(y0.dw1());
    scratch[idx(KNUTHD_VN + 3)] = hi32_64(y0.dw1());

    // n: 3 if y0 < 2^96, else 4.
    let n: i64 = if ushr_64_64(y0.dw1(), 32) == 0 { 3 } else { 4 };

    // Normalization shift based on the top non-zero VN limb.
    let s = clz_int_64(scratch[idx(KNUTHD_VN + n - 1)]) - 32;
    if s != 0 {
        normalizeShiftLeft(&mut scratch, KNUTHD_VN + n, s);
    }

    knuthCore(&mut scratch, m, n);

    // Denormalize the n-limb remainder and pack into U128.
    denormalizeRemainderShiftRight(&mut scratch, n, s);
    let r0 = (scratch[idx(KNUTHD_UN + 1)] << 32) | scratch[idx(KNUTHD_UN)];
    let r1 = (scratch[idx(KNUTHD_UN + 3)] << 32) | scratch[idx(KNUTHD_UN + 2)];
    let quotient = assembleU256FromScratch(&scratch, KNUTHD_Q);
    Quot256Rem128::new(
        quotient.dw0,
        quotient.dw1,
        quotient.dw2,
        quotient.dw3,
        r0,
        r1,
    )
}

fn knuthCore(scratch: &mut KnuthScratch, m: i64, n: i64) {
    verify!("", m >= 3 && m <= 8);
    verify!("", n >= 2 && n <= 8);
    verify!("", m >= n);

    let vn_1 = scratch[idx(KNUTHD_VN + n - 1)];
    let vn_2 = scratch[idx(KNUTHD_VN + n - 2)];

    let mut j = m - n;
    while j >= 0 {
        let un_j_n = idx(KNUTHD_UN + j + n);

        // Estimate qhat = (un[j+n] * B + un[j+n-1]) / vn[n-1].
        let hi = scratch[un_j_n];
        let lo = scratch[idx(KNUTHD_UN + j + n - 1)];
        let num = (hi << 32) | lo;
        let mut qhat = udiv_64_64x64(num, vn_1);
        let mut rhat = num.wrapping_sub(qhat.wrapping_mul(vn_1));

        // Two-digit correction.
        loop {
            let lhs = qhat.wrapping_mul(vn_2);
            let rhs = (rhat << 32) | scratch[idx(KNUTHD_UN + j + n - 2)];
            if (ushr_64_64(qhat, 32) == 0) && (ucmp_int_64x64(lhs, rhs) <= 0) {
                break;
            }
            qhat = qhat.wrapping_sub(1);
            rhat = rhat.wrapping_add(vn_1);
            if ushr_64_64(rhat, 32) != 0 {
                break;
            }
        }

        // Multiply and subtract: un[j..j+n] -= qhat * vn[0..n-1].
        let mut carry: i64 = 0;
        let mut i = 0;
        while i < n {
            let un_j_i = idx(KNUTHD_UN + j + i);
            let prod = qhat.wrapping_mul(scratch[idx(KNUTHD_VN + i)]);
            let prod_hi = ushr_64_64(prod, 32);
            let prod_lo = prod & 0xFFFF_FFFF;
            let t = scratch[un_j_i].wrapping_sub(prod_lo).wrapping_sub(carry);
            scratch[un_j_i] = t & 0xFFFF_FFFF;
            // t can be negative; arithmetic right shift propagates sign.
            carry = prod_hi.wrapping_sub(t >> 32);
            i += 1;
        }
        let t_final = scratch[un_j_n].wrapping_sub(carry);
        scratch[un_j_n] = t_final & 0xFFFF_FFFF;

        // Record quotient digit; subtract 1 if we went negative (added back below).
        let borrow = (t_final >> 63) & 1;
        scratch[idx(KNUTHD_Q + j)] = qhat.wrapping_sub(borrow) & 0xFFFF_FFFF;

        if t_final < 0 {
            // Add-back: restore by adding the divisor.
            let mut c2: i64 = 0;
            i = 0;
            while i < n {
                let un_j_i = idx(KNUTHD_UN + j + i);
                let sum = scratch[un_j_i]
                    .wrapping_add(scratch[idx(KNUTHD_VN + i)])
                    .wrapping_add(c2);
                scratch[un_j_i] = sum & 0xFFFF_FFFF;
                c2 = sum >> 32;
                i += 1;
            }
            scratch[un_j_n] = scratch[un_j_n].wrapping_add(c2) & 0xFFFF_FFFF;
        }
        j -= 1;
    }
}

#[inline(always)]
fn normalizeShiftLeft(scratch: &mut KnuthScratch, length: i64, bitCount: i64) {
    let right = 32 - bitCount;
    let mut i = length - 1;
    while i >= 1 {
        scratch[idx(i)] =
            ((scratch[idx(i)] << bitCount) | (scratch[idx(i - 1)] >> right)) & 0xFFFF_FFFF;
        i -= 1;
    }
}

#[inline(always)]
fn denormalizeRemainderShiftRight(scratch: &mut KnuthScratch, length: i64, bitCount: i64) {
    let left = 32 - bitCount;
    let mut i = 0;
    while i < length {
        let id = KNUTHD_UN + i;
        scratch[idx(id)] =
            ((scratch[idx(id + 1)] << left) | (scratch[idx(id)] >> bitCount)) & 0xFFFF_FFFF;
        i += 1;
    }
}
