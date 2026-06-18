// Tier 0 (PrimitiveLayer.md §3.2): the irreducible scalar operations.
// Dword operands cross the uniform API as signed i64 (the JVM `long`
// contract); the `u` op prefix marks the unsigned semantics the bodies
// apply via bit-pattern reinterpretation (D11). On Rust, `i64 as u64` is the
// zero-cost reinterpretation; widening to u128 always goes *through* u64 so
// the sign bit is never extended.

/// High 64 bits of the unsigned 64×64 product.
#[inline(always)]
pub(crate) fn umulHi_64_64x64(a: i64, b: i64) -> i64 {
    ((a as u64 as u128).wrapping_mul(b as u64 as u128) >> 64) as i64
}

/// Unsigned 64÷64 quotient.
#[inline(always)]
pub(crate) fn udiv_64_64x64(a: i64, b: i64) -> i64 {
    ((a as u64) / (b as u64)) as i64
}

/// Unsigned 64÷64 remainder.
#[inline(always)]
pub(crate) fn urem_64_64x64(a: i64, b: i64) -> i64 {
    ((a as u64) % (b as u64)) as i64
}

/// −1/0/+1 unsigned compare. (`Ordering` is `#[repr(i8)]` with
/// Less/Equal/Greater = −1/0/1, so the cast yields the sign code directly.)
#[inline(always)]
pub(crate) fn ucmp_int_64x64(a: i64, b: i64) -> i64 {
    (a as u64).cmp(&(b as u64)) as i64
}

/// Leading zero count; `clz_int_64(0) == 64`.
#[inline(always)]
pub(crate) fn clz_int_64(a: i64) -> i64 {
    (a as u64).leading_zeros() as i64
}

/// Logical right shift; `n` in `0..64`.
///
/// Added for core's Knuth D denormalization, which shifts a full-width
/// dword right — the signed-Long platforms must spell that `ushr`/`>>>`,
/// a logical-shift confinement case parent §4.3 names. In the tier-0
/// table per D11.
#[inline(always)]
pub(crate) fn ushr_64_64(a: i64, n: i64) -> i64 {
    verify!("", n >= 0 && n < 64);
    ((a as u64).wrapping_shr(n as u32)) as i64
}

/// High 32 bits of a dword, zero-extended (the value occupies bits 0..<32).
/// A logical shift: signed-Long platforms spell this `ushr 32` / `>>> 32`.
#[inline(always)]
pub(crate) fn hi32_64(dw: i64) -> i64 {
    ((dw as u64) >> 32) as i64
}

/// Low 32 bits of a dword, zero-extended.
#[inline(always)]
pub(crate) fn lo32_64(dw: i64) -> i64 {
    ((dw as u64) & 0xFFFF_FFFF) as i64
}
