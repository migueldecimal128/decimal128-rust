//! Primitive tier — PrimitiveLayer.md.
//!
//! U128/U256 magnitude arithmetic, the flat-`i64` pow10 tables, and the
//! divPow10 kernels (Barrett / direct / RRMP10). Not decimal-specific.
//! Crate-private; the only supported import is the crate-root wrapper (D-R1).
//!
//! Conventions for every file in this tier:
//!
//! - Dword operands cross APIs as **signed `i64`** (§4.3); cast to `u64`/`u128`
//!   only inside bodies where unsigned semantics are required.
//! - Overflowing arithmetic uses `wrapping_*` — the Swift `&+`/`&<<`/`&>>`
//!   masking operators map here, never bare `+`/`<<` (D-R5).
//! - Native `u128` is permitted inside primitive bodies (D-R2, §4.6); the
//!   public `U128` surface still exposes signed `dw0`/`dw1` dwords.
//!
//! Populated in Phase 2 (transliterated from `Sources/Primitive/*` in the
//! Swift reference).

// Internal tiers mirror the Swift reference's identifiers verbatim (e.g.
// `umulHi_64_64x64`, `fromLoHi_128_64x64`) for cross-port grep parity (D-R8);
// the public wrapper stays idiomatic. Scoped to this tier and its submodules.
#![allow(non_snake_case)]
// The limb-major API inherently takes many dword args, and `verify`/bounds
// predicates spell explicit `>= lo && < hi` ranges; both are deliberate
// transliteration choices, not smells.
#![allow(clippy::too_many_arguments, clippy::manual_range_contains)]

mod barrett_step;
mod calc_bit_len_digit_len;
mod diff128_swap;
mod diff256_swap;
mod div_magic;
mod div_pow10_barrett;
mod div_pow10_recipmul128;
mod div_pow10_recipmul192;
mod div_pow10_recipmul192_tables;
mod div_pow10_recipmul256;
mod div_pow10_recipmul256_tables;
mod div_pow10_recipmul320;
mod div_pow10_recipmul320_tables;
mod mul_pow10;
mod primitive_tables;
mod quot128_rem128;
mod quot128_rem64;
mod quot128_residue;
mod quot256_rem128;
mod quot256_rem64;
mod quot256_residue;
mod quot320_rem160;
mod quot320_residue;
mod quot64_rem128;
mod quot64_rem64;
mod reciprocal_div_mg;
mod residue;
mod stripped128_strip_count;
mod tier0;
mod u128;
mod u128_arith;
mod u128_divrem;
mod u128_strip;
mod u256;
mod u256_addsub;
mod u256_div;
mod u256_div_mg;
mod u256_divrem64;
mod u256_double;
mod u256_mul;
#[cfg(feature = "std")]
mod u256_text;
mod u320;
mod u320_div_mg;
mod u320_isqrt;
mod u320_mul;
mod u320_pow10;

#[cfg(test)]
mod tests;

pub(crate) use barrett_step::*;
pub(crate) use calc_bit_len_digit_len::*;
pub(crate) use diff128_swap::*;
pub(crate) use diff256_swap::*;
pub(crate) use div_magic::*;
pub(crate) use div_pow10_barrett::*;
pub(crate) use div_pow10_recipmul128::*;
pub(crate) use div_pow10_recipmul192::*;
pub(crate) use div_pow10_recipmul256::*;
pub(crate) use div_pow10_recipmul320::*;
pub(crate) use mul_pow10::*;
pub(crate) use primitive_tables::*;
pub(crate) use quot64_rem64::*;
pub(crate) use quot64_rem128::*;
pub(crate) use quot128_rem64::*;
pub(crate) use quot128_rem128::*;
pub(crate) use quot128_residue::*;
pub(crate) use quot256_rem64::*;
pub(crate) use quot256_rem128::*;
pub(crate) use quot256_residue::*;
pub(crate) use quot320_rem160::*;
pub(crate) use quot320_residue::*;
pub(crate) use reciprocal_div_mg::*;
pub(crate) use residue::*;
pub(crate) use stripped128_strip_count::*;
pub(crate) use tier0::*;
pub(crate) use u128::*;
pub(crate) use u128_arith::*;
pub(crate) use u128_divrem::*;
pub(crate) use u128_strip::*;
pub(crate) use u256::*;
pub(crate) use u256_addsub::*;
pub(crate) use u256_div::*;
pub(crate) use u256_div_mg::*;
pub(crate) use u256_divrem64::*;
pub(crate) use u256_double::*;
pub(crate) use u256_mul::*;
#[cfg(feature = "std")]
pub(crate) use u256_text::*;
pub(crate) use u320::*;
pub(crate) use u320_div_mg::*;
pub(crate) use u320_isqrt::*;
pub(crate) use u320_mul::*;
pub(crate) use u320_pow10::*;
