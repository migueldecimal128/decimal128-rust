// Non-computational sign manipulations (IEEE 754 §5.5.1): negate / abs / copy /
// copySign. Each transplants or flips the sign bit (dfd bit 113 = ubdHi64 bit
// 49) with no rounding or flag effect.

use super::d128::D128;

#[inline(always)]
pub(crate) fn d128_negate(x: D128) -> D128 {
    return D128::new(x.ubdLo64, x.ubdHi64 ^ (1i64 << 49));
}

#[inline(always)]
pub(crate) fn d128_negate_if(x: D128, performNegation: bool) -> D128 {
    return D128::new(x.ubdLo64, x.ubdHi64 ^ ((performNegation as i64) << 49));
}

#[inline(always)]
pub(crate) fn d128_abs(x: D128) -> D128 {
    return D128::new(x.ubdLo64, x.ubdHi64 & !(1i64 << 49));
}

#[inline(always)]
pub(crate) fn d128_copy(x: D128) -> D128 {
    return x;
}

#[inline(always)]
pub(crate) fn d128_copySign(x: D128, signDonor: D128) -> D128 {
    let sign_bit = 1i64 << 49;
    return D128::new(
        x.ubdLo64,
        (x.ubdHi64 & !sign_bit) | (signDonor.ubdHi64 & sign_bit),
    );
}
