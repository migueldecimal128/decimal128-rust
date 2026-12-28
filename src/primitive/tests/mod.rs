// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// In-crate test tree for the Primitive tier, gated `#[cfg(test)]` (compiled out
// of every non-test build). White-box (`pub(crate)`) tests must live in the
// crate; an external `tests/` crate sees only the public API. Files and test
// names follow the Swift reference's tests.

mod barrett_div_rem_pow10;
mod calc_bit_len_digit_len;
mod div192;
mod div_pow10_recip_mul128;
mod div_pow10_recip_mul192;
mod div_pow10_recip_mul256;
mod mul_pow10;
mod primitive_tables;
mod reciprocal_div_mg;
mod residue;
mod tier0;
#[cfg(feature = "std")]
mod trivial;
mod u128_arith;
mod u128_div10;
mod u128_div_rem;
mod u128_strip_trailing_zero_digits;
mod u256_add_sub;
mod u256_div;
mod u256_div_mg;
mod u256_div_rem64;
mod u256_mul;
#[cfg(feature = "std")]
mod u256_parse_print;
mod u256_shift;
