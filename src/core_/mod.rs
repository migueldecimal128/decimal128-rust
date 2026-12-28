// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

//! Core tier — the `D128` engine.
//!
//! Required IEEE 754-2019 operations (add/sub/mul/div/fma/sqrt/compare/parse),
//! the rounding + finalize pipeline, and the multiple-precision evaluation of
//! the elementary functions, plus the math / print / interchange / finance sub-tiers. Crate-private;
//! transliterated from the Swift `Core` target.
//!
//! Named `core_` (not `core`) to avoid shadowing the `::core` standard library
//! crate, which this `no_std`-capable crate references throughout.
//!
//! Populated in Phases 3+ (transliterated from `Sources/Core/*`).

// Mirror the Swift reference's identifiers verbatim (camelCase fns,
// SCREAMING_SNAKE core-enum variants) for cross-port grep parity (D-R8/§6.2);
// the limb-major API takes many dword args and verify predicates spell explicit
// ranges. Scoped to this tier and its submodules.
#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]
#![allow(clippy::upper_case_acronyms)]
#![allow(
    clippy::too_many_arguments,
    clippy::manual_range_contains,
    clippy::manual_rotate
)]

mod ascii_4_digits;
#[cfg(feature = "std")]
mod basic_finance;
mod bexp_minmax;
mod comparison754;
mod context;
mod d128;
mod d128_arith_add;
mod d128_arith_compare;
mod d128_arith_div;
mod d128_arith_fma;
mod d128_arith_mul;
mod d128_arith_sub;
mod d128_codec_bid;
mod d128_codec_dpd;
mod d128_compound;
mod d128_constants;
mod d128_ctx_min_max;
mod d128_exp;
mod d128_hash_key;
mod d128_hyperbolic;
mod d128_hypot;
mod d128_inverse_trig;
mod d128_log;
mod d128_logb_scaleb;
mod d128_logp1_expm1;
mod d128_min_max;
mod d128_next_up_down;
mod d128_non_computational;
mod d128_parse;
mod d128_pow;
mod d128_pow_fixed_point;
mod d128_pown;
mod d128_powr;
#[cfg(feature = "std")]
mod d128_print;
mod d128_rootn;
mod d128_rsqrt;
mod d128_sqrt;
mod d128_strip_trailing_zeros;
mod d128_to_integral;
mod d128_total_order;
mod d128_trig;
mod d128_trig_pi;
mod div_pow10;
mod elementary_tables;
mod exception754;
mod finalize;
mod finalize_tte;
mod fixed_point_elementary;
mod fixed_point_exp_log;
mod fixed_point_hyperbolic;
mod fixed_point_trig;
mod fixed_point_trig_tables;
mod flags;
mod integer_parse_print;
mod invalid_cause;
mod multi_precision_elementary;
mod parse_status;
mod residue;
mod round;
mod round05_up;
mod u256_sqrt;
mod wide_precision_arithmetic;
mod wide_precision_kernel;
mod wide_precision_tables;

#[cfg(test)]
mod tests;

#[cfg(feature = "std")]
pub(crate) use basic_finance::*;
pub(crate) use bexp_minmax::*;
pub(crate) use comparison754::*;
pub(crate) use context::*;
pub(crate) use d128::*;
pub(crate) use d128_arith_add::*;
pub(crate) use d128_arith_compare::*;
pub(crate) use d128_arith_div::*;
pub(crate) use d128_arith_fma::*;
pub(crate) use d128_arith_mul::*;
pub(crate) use d128_arith_sub::*;
pub(crate) use d128_codec_bid::*;
pub(crate) use d128_codec_dpd::*;
pub(crate) use d128_compound::*;
pub(crate) use d128_constants::*;
pub(crate) use d128_ctx_min_max::*;
pub(crate) use d128_exp::*;
pub(crate) use d128_hash_key::*;
pub(crate) use d128_hyperbolic::*;
pub(crate) use d128_hypot::*;
pub(crate) use d128_inverse_trig::*;
pub(crate) use d128_log::*;
pub(crate) use d128_logb_scaleb::*;
pub(crate) use d128_logp1_expm1::*;
pub(crate) use d128_min_max::*;
pub(crate) use d128_next_up_down::*;
pub(crate) use d128_non_computational::*;
pub(crate) use d128_parse::*;
pub(crate) use d128_pow::*;
pub(crate) use d128_pow_fixed_point::*;
pub(crate) use d128_pown::*;
pub(crate) use d128_powr::*;
#[cfg(feature = "std")]
pub(crate) use d128_print::*;
pub(crate) use d128_rootn::*;
pub(crate) use d128_rsqrt::*;
pub(crate) use d128_sqrt::*;
pub(crate) use d128_strip_trailing_zeros::*;
pub(crate) use d128_to_integral::*;
pub(crate) use d128_total_order::*;
pub(crate) use d128_trig::*;
pub(crate) use d128_trig_pi::*;
pub(crate) use div_pow10::*;
pub(crate) use exception754::*;
pub(crate) use finalize::*;
pub(crate) use finalize_tte::*;
pub(crate) use fixed_point_elementary::*;
pub(crate) use flags::*;
pub(crate) use integer_parse_print::*;
pub(crate) use invalid_cause::*;
pub(crate) use multi_precision_elementary::*;
pub(crate) use parse_status::*;
pub(crate) use residue::*;
pub(crate) use round::*;
pub(crate) use round05_up::*;
pub(crate) use u256_sqrt::*;
