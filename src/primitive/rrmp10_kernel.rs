// The rrmp10 kernel unit (PrimitiveLayer.md D16).
//
// Range-reciprocal division by powers of 10: multiply by a precomputed
// variable-length multiplier and shift. The two entry points return
// Quot128Residue directly (D17). Everything below them is platform-local
// decomposition (§3.4): the kernels pipeline partial products through a u128
// carry-save accumulator. All tables live in rrmp10_tables.rs.

use super::quot128_residue::Quot128Residue;
use super::residue::Residue;
use super::rrmp10_tables::{
    RRMP10_LOOKUP_128, RRMP10_LOOKUP_256_34, RRMP10_LOOKUP_256_38, RRMP10_PARAMS,
};
use crate::verify::demand;

// MARK: - Descriptor unpacking
//
// Each record-starting entry packs:
//   0..15 mDwordLen | 16..31 shift S | 32..39 maxProdDwordLen
//   40..47 K=pow10  | 48..55 qMax     | 56..63 qMin

#[inline(always)]
fn unpackQMin(d: u64) -> i64 {
    (d >> 56) as i64
}
#[inline(always)]
fn unpackQMax(d: u64) -> i64 {
    ((d >> 48) & 0xFF) as i64
}
#[inline(always)]
fn unpackK(d: u64) -> i64 {
    ((d >> 40) & 0xFF) as i64
}
#[inline(always)]
fn unpackProdDwordLen(d: u64) -> i64 {
    ((d >> 32) & 0xFF) as i64
}
#[inline(always)]
fn unpackS(d: u64) -> i64 {
    ((d >> 16) & 0xFFFF) as i64
}
#[inline(always)]
fn unpackMDwordLen(d: u64) -> i64 {
    (d & 0xFFFF) as i64
}

// MARK: - Quotient assembler

struct QuotientLimbs {
    limbs: [u64; 4],
    next_index: usize,
}

impl QuotientLimbs {
    #[inline(always)]
    fn new() -> QuotientLimbs {
        QuotientLimbs {
            limbs: [0; 4],
            next_index: 0,
        }
    }

    #[inline(always)]
    fn append(&mut self, value: u64) {
        self.limbs[self.next_index] = value;
        self.next_index += 1;
    }

    #[inline(always)]
    fn set(&mut self, index: usize, value: u64) {
        self.limbs[index] = value;
    }
}

// MARK: - Shift-parameter packet

struct ShiftParams {
    fraction_bit_len: i64,
    sticky_bits_pow2: u64,
    shift_right_non_zero_mask: u64,
    shift_right: i64,
    shift_left: i64,
    half_ulp_bit_mask: u64,
    fraction_tail_mask: u64,
}

#[inline(always)]
fn makeShiftParams(descriptor: u64, kPow10: i64, x0: u64) -> ShiftParams {
    let shift = unpackS(descriptor);
    let fraction_bit_len = shift + 1;

    let dividend_shift_right = kPow10 - 1;
    verify!("", dividend_shift_right >= 1 && dividend_shift_right < 64);
    let sticky_bits_pow2 = x0 & ((1u64 << (dividend_shift_right as u32)) - 1);

    let modulus_bit_len = fraction_bit_len & 0x3F;
    let shift_right_non_zero_mask: u64 = if modulus_bit_len != 0 { u64::MAX } else { 0 };
    let shift_right = modulus_bit_len;
    let shift_left = (64 - modulus_bit_len) & 0x3F;
    let half_ulp_bit_index = (fraction_bit_len - 1) & 0x3F;
    let half_ulp_bit_mask: u64 = 1u64 << (half_ulp_bit_index as u32);
    let fraction_tail_mask: u64 = half_ulp_bit_mask - 1;

    ShiftParams {
        fraction_bit_len,
        sticky_bits_pow2,
        shift_right_non_zero_mask,
        shift_right,
        shift_left,
        half_ulp_bit_mask,
        fraction_tail_mask,
    }
}

// MARK: - Lookup accessors (Int-returning; D16)

#[inline(always)]
pub(crate) fn rrmp10Lookup128(i: i64) -> i64 {
    RRMP10_LOOKUP_128[i as usize] as i64
}

#[inline(always)]
pub(crate) fn rrmp10Lookup256_34(i: i64) -> i64 {
    RRMP10_LOOKUP_256_34[i as usize] as i64
}

#[inline(always)]
pub(crate) fn rrmp10Lookup256_38(i: i64) -> i64 {
    RRMP10_LOOKUP_256_38[i as usize] as i64
}

// MARK: - Uniform entry points (D16)

/// Divides a 128-bit dividend (dw1 nonzero) by `10^pow10` via the
/// range-reciprocal multiplier at `pIndex`.
pub(crate) fn divPow10_q128res_128_rrmp10(
    xDw0: i64,
    xDw1: i64,
    pIndex: i64,
    pow10: i64,
) -> Quot128Residue {
    let xd0 = xDw0 as u64;
    let xd1 = xDw1 as u64;
    let descriptor = RRMP10_PARAMS[pIndex as usize];
    verify!("", pow10 == unpackK(descriptor));
    // digitLen >= 21 -> dw1 != 0.
    verify!("", xd1 != 0);

    let sp = makeShiftParams(descriptor, pow10, xd0);
    let dsr = pow10 - 1;
    let dsl = 64 - dsr;

    let d0 = (xd1 << (dsl as u32)) | (xd0 >> (dsr as u32));
    let d1 = xd1 >> (dsr as u32);

    let m_off = pIndex + 1;
    let m_len = unpackMDwordLen(descriptor);

    let mut quot = QuotientLimbs::new();
    let (round_bit, sticky_cmp) = rrmp10_kernel_128(
        &mut quot,
        m_off,
        m_len,
        d1,
        d0,
        sp.fraction_bit_len,
        sp.shift_right_non_zero_mask,
        sp.shift_right,
        sp.shift_left,
        sp.half_ulp_bit_mask,
        sp.fraction_tail_mask,
    );

    // 128-bit-path quotients have at most 18 digits.
    verify!("", (quot.limbs[3] | quot.limbs[2]) == 0);
    Quot128Residue::new(
        quot.limbs[0] as i64,
        quot.limbs[1] as i64,
        residueFromRoundBitStickyBitsStickyBits(round_bit, sticky_cmp, sp.sticky_bits_pow2),
    )
}

/// Divides a 256-bit dividend (dw2 nonzero) by `10^pow10` via the
/// range-reciprocal multiplier at `pIndex`.
pub(crate) fn divPow10_q128res_256_rrmp10(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    pIndex: i64,
    pow10: i64,
) -> Quot128Residue {
    let xd0 = xDw0 as u64;
    let xd1 = xDw1 as u64;
    let xd2 = xDw2 as u64;
    let xd3 = xDw3 as u64;
    let descriptor = RRMP10_PARAMS[pIndex as usize];
    verify!("", pow10 == unpackK(descriptor));
    // digitLen >= 54 -> dw2 != 0.
    verify!("", xd2 != 0);

    let sp = makeShiftParams(descriptor, pow10, xd0);
    let dsr = pow10 - 1;
    let dsl = 64 - dsr;

    let d0 = (xd1 << (dsl as u32)) | (xd0 >> (dsr as u32));
    let d1 = (xd2 << (dsl as u32)) | (xd1 >> (dsr as u32));
    let d2 = (xd3 << (dsl as u32)) | (xd2 >> (dsr as u32));
    let d3 = xd3 >> (dsr as u32);

    let m_off = pIndex + 1;
    let m_len = unpackMDwordLen(descriptor);

    let mut quot = QuotientLimbs::new();
    let (round_bit, sticky_cmp) = if d3 != 0 {
        rrmp10_kernel_256(
            &mut quot,
            m_off,
            m_len,
            d3,
            d2,
            d1,
            d0,
            sp.fraction_bit_len,
            sp.shift_right_non_zero_mask,
            sp.shift_right,
            sp.shift_left,
            sp.half_ulp_bit_mask,
            sp.fraction_tail_mask,
        )
    } else {
        rrmp10_kernel_192(
            &mut quot,
            m_off,
            m_len,
            d2,
            d1,
            d0,
            sp.fraction_bit_len,
            sp.shift_right_non_zero_mask,
            sp.shift_right,
            sp.shift_left,
            sp.half_ulp_bit_mask,
            sp.fraction_tail_mask,
        )
    };

    demand(
        "rrmp10: result did not fit in 128 bits",
        (quot.limbs[3] | quot.limbs[2]) == 0,
    );
    Quot128Residue::new(
        quot.limbs[0] as i64,
        quot.limbs[1] as i64,
        residueFromRoundBitStickyBitsStickyBits(round_bit, sticky_cmp, sp.sticky_bits_pow2),
    )
}

// MARK: - Residue packing

#[inline(always)]
fn residueFromRoundBitStickyBitsStickyBits(
    isolated_round_bit: u64,
    sticky_bits_frac_compare: i64,
    sticky_bits_pow2: u64,
) -> Residue {
    let sticky_bit = (sticky_bits_frac_compare >= 0 || sticky_bits_pow2 != 0) as i64;
    let round_bit = (isolated_round_bit != 0) as i64;
    (round_bit << 1) | sticky_bit
}

// MARK: - Kernels

#[inline(always)]
fn rrmp10_kernel_256(
    quot: &mut QuotientLimbs,
    mOff: i64,
    mLen: i64,
    n3: u64,
    n2: u64,
    n1: u64,
    n0: u64,
    fractionBitLen: i64,
    shiftRightNonZeroMask: u64,
    shiftRight: i64,
    shiftLeft: i64,
    halfUlpBitMask: u64,
    fractionTailMask: u64,
) -> (u64, i64) {
    let mut isolated_round_bit: u64 = 0;
    let mut fraction_bits_remaining = fractionBitLen;
    let mut sticky_bits_frac_compare: i64 = 0;
    verify!("", (fractionBitLen + 63) >> 6 >= mLen);

    let mut z_1: u64 = 0;

    let mut pp31_4: u64 = 0;
    let mut pp31_3: u64 = 0;
    let mut pp31_2: u64 = 0;
    let mut pp31_1: u64 = 0;
    let mut pp30_3: u64 = 0;
    let mut pp30_2: u64 = 0;
    let mut pp30_1: u64 = 0;
    let mut pp21_3: u64 = 0;
    let mut pp21_2: u64 = 0;
    let mut pp21_1: u64 = 0;
    let mut pp20_2: u64 = 0;
    let mut pp20_1: u64 = 0;
    let mut pp11_2: u64 = 0;
    let mut pp11_1: u64 = 0;
    let mut pp10_1: u64 = 0;
    let mut pp01_1: u64 = 0;
    let mut carry_1: u64 = 0;

    let mut m_i: i64 = 0;
    while m_i < mLen {
        let mx = RRMP10_PARAMS[(mOff + m_i) as usize];

        let prod0 = (mx as u128) * (n0 as u128);
        let pp01_0 = (prod0 >> 64) as u64;
        let pp00_0 = prod0 as u64;
        let prod1 = (mx as u128) * (n1 as u128);
        let pp11_0 = (prod1 >> 64) as u64;
        let pp10_0 = prod1 as u64;
        let prod2 = (mx as u128) * (n2 as u128);
        let pp21_0 = (prod2 >> 64) as u64;
        let pp20_0 = prod2 as u64;
        let prod3 = (mx as u128) * (n3 as u128);
        let pp31_0 = (prod3 >> 64) as u64;
        let pp30_0 = prod3 as u64;

        let s = (pp31_4 as u128)
            + (pp30_3 as u128)
            + (pp21_3 as u128)
            + (pp20_2 as u128)
            + (pp11_2 as u128)
            + (pp10_1 as u128)
            + (pp01_1 as u128)
            + (pp00_0 as u128)
            + (carry_1 as u128);
        let carry_0 = (s >> 64) as u64;
        let z_0 = s as u64;

        processLimbLoop(
            z_0,
            z_1,
            mx,
            &mut fraction_bits_remaining,
            &mut isolated_round_bit,
            &mut sticky_bits_frac_compare,
            halfUlpBitMask,
            fractionTailMask,
            shiftLeft,
            shiftRight,
            shiftRightNonZeroMask,
            quot,
        );

        z_1 = z_0;

        pp31_4 = pp31_3;
        pp31_3 = pp31_2;
        pp31_2 = pp31_1;
        pp31_1 = pp31_0;
        pp30_3 = pp30_2;
        pp30_2 = pp30_1;
        pp30_1 = pp30_0;
        pp21_3 = pp21_2;
        pp21_2 = pp21_1;
        pp21_1 = pp21_0;
        pp20_2 = pp20_1;
        pp20_1 = pp20_0;
        pp11_2 = pp11_1;
        pp11_1 = pp11_0;
        pp10_1 = pp10_0;
        pp01_1 = pp01_0;
        carry_1 = carry_0;
        m_i += 1;
    }

    // --- tail ---
    let s1 = (pp31_4 as u128)
        + (pp30_3 as u128)
        + (pp21_3 as u128)
        + (pp20_2 as u128)
        + (pp11_2 as u128)
        + (pp10_1 as u128)
        + (pp01_1 as u128)
        + (carry_1 as u128);
    let carry1 = (s1 >> 64) as u64;
    let z1 = s1 as u64;
    processLimbTail(
        z1,
        z_1,
        &mut fraction_bits_remaining,
        &mut isolated_round_bit,
        &mut sticky_bits_frac_compare,
        halfUlpBitMask,
        fractionTailMask,
        shiftLeft,
        shiftRight,
        shiftRightNonZeroMask,
        quot,
    );

    let s2 = (pp31_3 as u128)
        + (pp30_2 as u128)
        + (pp21_2 as u128)
        + (pp20_1 as u128)
        + (pp11_1 as u128)
        + (carry1 as u128);
    let carry2 = (s2 >> 64) as u64;
    let z2 = s2 as u64;
    processLimbTail(
        z2,
        z1,
        &mut fraction_bits_remaining,
        &mut isolated_round_bit,
        &mut sticky_bits_frac_compare,
        halfUlpBitMask,
        fractionTailMask,
        shiftLeft,
        shiftRight,
        shiftRightNonZeroMask,
        quot,
    );

    let s3 = (pp31_2 as u128) + (pp30_1 as u128) + (pp21_1 as u128) + (carry2 as u128);
    let carry3 = (s3 >> 64) as u64;
    let z3 = s3 as u64;
    processLimbTail(
        z3,
        z2,
        &mut fraction_bits_remaining,
        &mut isolated_round_bit,
        &mut sticky_bits_frac_compare,
        halfUlpBitMask,
        fractionTailMask,
        shiftLeft,
        shiftRight,
        shiftRightNonZeroMask,
        quot,
    );

    let z4 = pp31_1.wrapping_add(carry3);
    processLimbTail(
        z4,
        z3,
        &mut fraction_bits_remaining,
        &mut isolated_round_bit,
        &mut sticky_bits_frac_compare,
        halfUlpBitMask,
        fractionTailMask,
        shiftLeft,
        shiftRight,
        shiftRightNonZeroMask,
        quot,
    );

    verify!("", fraction_bits_remaining <= 0);

    let q4 = (z4 >> (shiftRight as u32)) & shiftRightNonZeroMask;
    if q4 != 0 {
        let ni = quot.next_index;
        quot.set(ni, q4);
    }

    (isolated_round_bit, sticky_bits_frac_compare)
}

#[inline(always)]
fn rrmp10_kernel_192(
    quot: &mut QuotientLimbs,
    mOff: i64,
    mLen: i64,
    n2: u64,
    n1: u64,
    n0: u64,
    fractionBitLen: i64,
    shiftRightNonZeroMask: u64,
    shiftRight: i64,
    shiftLeft: i64,
    halfUlpBitMask: u64,
    fractionTailMask: u64,
) -> (u64, i64) {
    let mut isolated_round_bit: u64 = 0;
    let mut fraction_bits_remaining = fractionBitLen;
    let mut sticky_bits_frac_compare: i64 = 0;
    verify!("", (fractionBitLen + 63) >> 6 >= mLen);

    let mut z_1: u64 = 0;

    let mut pp21_3: u64 = 0;
    let mut pp21_2: u64 = 0;
    let mut pp21_1: u64 = 0;
    let mut pp20_2: u64 = 0;
    let mut pp20_1: u64 = 0;
    let mut pp11_2: u64 = 0;
    let mut pp11_1: u64 = 0;
    let mut pp10_1: u64 = 0;
    let mut pp01_1: u64 = 0;
    let mut carry_1: u64 = 0;

    let mut m_i: i64 = 0;
    while m_i < mLen {
        let mx = RRMP10_PARAMS[(mOff + m_i) as usize];

        let prod0 = (mx as u128) * (n0 as u128);
        let pp01_0 = (prod0 >> 64) as u64;
        let pp00_0 = prod0 as u64;
        let prod1 = (mx as u128) * (n1 as u128);
        let pp11_0 = (prod1 >> 64) as u64;
        let pp10_0 = prod1 as u64;
        let prod2 = (mx as u128) * (n2 as u128);
        let pp21_0 = (prod2 >> 64) as u64;
        let pp20_0 = prod2 as u64;

        let s = (pp21_3 as u128)
            + (pp20_2 as u128)
            + (pp11_2 as u128)
            + (pp10_1 as u128)
            + (pp01_1 as u128)
            + (pp00_0 as u128)
            + (carry_1 as u128);
        let carry_0 = (s >> 64) as u64;
        let z_0 = s as u64;

        processLimbLoop(
            z_0,
            z_1,
            mx,
            &mut fraction_bits_remaining,
            &mut isolated_round_bit,
            &mut sticky_bits_frac_compare,
            halfUlpBitMask,
            fractionTailMask,
            shiftLeft,
            shiftRight,
            shiftRightNonZeroMask,
            quot,
        );

        z_1 = z_0;

        pp21_3 = pp21_2;
        pp21_2 = pp21_1;
        pp21_1 = pp21_0;
        pp20_2 = pp20_1;
        pp20_1 = pp20_0;
        pp11_2 = pp11_1;
        pp11_1 = pp11_0;
        pp10_1 = pp10_0;
        pp01_1 = pp01_0;
        carry_1 = carry_0;
        m_i += 1;
    }

    let s1 = (pp21_3 as u128)
        + (pp20_2 as u128)
        + (pp11_2 as u128)
        + (pp10_1 as u128)
        + (pp01_1 as u128)
        + (carry_1 as u128);
    let carry1 = (s1 >> 64) as u64;
    let z1 = s1 as u64;
    processLimbTail(
        z1,
        z_1,
        &mut fraction_bits_remaining,
        &mut isolated_round_bit,
        &mut sticky_bits_frac_compare,
        halfUlpBitMask,
        fractionTailMask,
        shiftLeft,
        shiftRight,
        shiftRightNonZeroMask,
        quot,
    );

    let s2 = (pp21_2 as u128) + (pp20_1 as u128) + (pp11_1 as u128) + (carry1 as u128);
    let carry2 = (s2 >> 64) as u64;
    let z2 = s2 as u64;
    processLimbTail(
        z2,
        z1,
        &mut fraction_bits_remaining,
        &mut isolated_round_bit,
        &mut sticky_bits_frac_compare,
        halfUlpBitMask,
        fractionTailMask,
        shiftLeft,
        shiftRight,
        shiftRightNonZeroMask,
        quot,
    );

    let z3 = pp21_1.wrapping_add(carry2);
    processLimbTail(
        z3,
        z2,
        &mut fraction_bits_remaining,
        &mut isolated_round_bit,
        &mut sticky_bits_frac_compare,
        halfUlpBitMask,
        fractionTailMask,
        shiftLeft,
        shiftRight,
        shiftRightNonZeroMask,
        quot,
    );

    verify!("", fraction_bits_remaining <= 0);

    let q3 = (z3 >> (shiftRight as u32)) & shiftRightNonZeroMask;
    if q3 != 0 {
        let ni = quot.next_index;
        quot.set(ni, q3);
    }

    (isolated_round_bit, sticky_bits_frac_compare)
}

#[inline(always)]
fn rrmp10_kernel_128(
    quot: &mut QuotientLimbs,
    mOff: i64,
    mLen: i64,
    n1: u64,
    n0: u64,
    fractionBitLen: i64,
    shiftRightNonZeroMask: u64,
    shiftRight: i64,
    shiftLeft: i64,
    halfUlpBitMask: u64,
    fractionTailMask: u64,
) -> (u64, i64) {
    let mut isolated_round_bit: u64 = 0;
    let mut fraction_bits_remaining = fractionBitLen;
    let mut sticky_bits_frac_compare: i64 = 0;
    verify!("", (fractionBitLen + 63) >> 6 >= mLen);

    let mut z_1: u64 = 0;

    let mut pp11_2: u64 = 0;
    let mut pp11_1: u64 = 0;
    let mut pp10_1: u64 = 0;
    let mut pp01_1: u64 = 0;
    let mut carry_1: u64 = 0;

    let mut m_i: i64 = 0;
    while m_i < mLen {
        let mx = RRMP10_PARAMS[(mOff + m_i) as usize];

        let prod0 = (mx as u128) * (n0 as u128);
        let pp01_0 = (prod0 >> 64) as u64;
        let pp00_0 = prod0 as u64;
        let prod1 = (mx as u128) * (n1 as u128);
        let pp11_0 = (prod1 >> 64) as u64;
        let pp10_0 = prod1 as u64;

        let s = (pp11_2 as u128)
            + (pp10_1 as u128)
            + (pp01_1 as u128)
            + (pp00_0 as u128)
            + (carry_1 as u128);
        let carry_0 = (s >> 64) as u64;
        let z_0 = s as u64;

        processLimbLoop(
            z_0,
            z_1,
            mx,
            &mut fraction_bits_remaining,
            &mut isolated_round_bit,
            &mut sticky_bits_frac_compare,
            halfUlpBitMask,
            fractionTailMask,
            shiftLeft,
            shiftRight,
            shiftRightNonZeroMask,
            quot,
        );

        z_1 = z_0;

        pp11_2 = pp11_1;
        pp11_1 = pp11_0;
        pp10_1 = pp10_0;
        pp01_1 = pp01_0;
        carry_1 = carry_0;
        m_i += 1;
    }

    let s1 = (pp11_2 as u128) + (pp10_1 as u128) + (pp01_1 as u128) + (carry_1 as u128);
    let carry1 = (s1 >> 64) as u64;
    let z1 = s1 as u64;
    processLimbTail(
        z1,
        z_1,
        &mut fraction_bits_remaining,
        &mut isolated_round_bit,
        &mut sticky_bits_frac_compare,
        halfUlpBitMask,
        fractionTailMask,
        shiftLeft,
        shiftRight,
        shiftRightNonZeroMask,
        quot,
    );

    let z2 = pp11_1.wrapping_add(carry1);
    processLimbTail(
        z2,
        z1,
        &mut fraction_bits_remaining,
        &mut isolated_round_bit,
        &mut sticky_bits_frac_compare,
        halfUlpBitMask,
        fractionTailMask,
        shiftLeft,
        shiftRight,
        shiftRightNonZeroMask,
        quot,
    );

    verify!("", fraction_bits_remaining <= 0);

    let q2 = (z2 >> (shiftRight as u32)) & shiftRightNonZeroMask;
    if q2 != 0 {
        let ni = quot.next_index;
        quot.set(ni, q2);
    }

    (isolated_round_bit, sticky_bits_frac_compare)
}

// MARK: - Limb processing helpers

#[inline(always)]
fn processLimbLoop(
    z_curr: u64,
    z_prev: u64,
    mX: u64,
    fractionBitsRemaining: &mut i64,
    isolatedRoundBit: &mut u64,
    stickyBitsFracCompare: &mut i64,
    halfUlpBitMask: u64,
    fractionTailMask: u64,
    shiftLeft: i64,
    shiftRight: i64,
    shiftRightNonZeroMask: u64,
    quot: &mut QuotientLimbs,
) {
    if *fractionBitsRemaining > 0 {
        *fractionBitsRemaining -= 64;
        let mask: u64;
        if *fractionBitsRemaining <= 0 {
            *isolatedRoundBit = z_curr & halfUlpBitMask;
            mask = fractionTailMask;
        } else {
            mask = u64::MAX;
        }
        if mask != 0 {
            let masked = z_curr & mask;
            let cmp = masked.cmp(&mX) as i64;
            if cmp != 0 {
                *stickyBitsFracCompare = cmp;
            }
        }
    } else {
        let q0 = (z_curr << (shiftLeft as u32))
            | ((z_prev >> (shiftRight as u32)) & shiftRightNonZeroMask);
        quot.append(q0);
    }
}

#[inline(always)]
fn processLimbTail(
    z_curr: u64,
    z_prev: u64,
    fractionBitsRemaining: &mut i64,
    isolatedRoundBit: &mut u64,
    stickyBitsFracCompare: &mut i64,
    halfUlpBitMask: u64,
    fractionTailMask: u64,
    shiftLeft: i64,
    shiftRight: i64,
    shiftRightNonZeroMask: u64,
    quot: &mut QuotientLimbs,
) {
    if *fractionBitsRemaining > 0 {
        *fractionBitsRemaining -= 64;
        let mask: u64;
        if *fractionBitsRemaining <= 0 {
            *isolatedRoundBit = z_curr & halfUlpBitMask;
            mask = fractionTailMask;
        } else {
            mask = u64::MAX;
        }
        if mask != 0 && (z_curr & mask) != 0 {
            *stickyBitsFracCompare = 1;
        }
    } else {
        let q0 = (z_curr << (shiftLeft as u32))
            | ((z_prev >> (shiftRight as u32)) & shiftRightNonZeroMask);
        quot.append(q0);
    }
}
