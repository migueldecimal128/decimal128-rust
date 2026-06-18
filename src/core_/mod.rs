//! Core tier — the `D128` / `D38` engine.
//!
//! Required IEEE 754-2019 operations (add/sub/mul/div/fma/sqrt/compare/parse),
//! the rounding + finalize pipeline, and the `D38` intermediate engine, plus
//! the math / print / interchange / finance sub-tiers. Crate-private;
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
#![allow(clippy::too_many_arguments, clippy::manual_range_contains)]

mod bexp_minmax;
mod comparison754;
mod context;
mod d128;
mod d128_arith_addsub;
mod d128_arith_compare;
mod d128_arith_div;
mod d128_arith_fma;
mod d128_arith_mul;
mod d128_compound;
mod d128_constants;
mod d128_ctx_min_max;
mod d128_exp;
mod d128_exp_constants;
mod d128_log;
mod d128_log_constants;
mod d128_logb_scaleb;
mod d128_min_max;
mod d128_next_up_down;
mod d128_non_computational;
mod d128_parse;
mod d128_pow;
mod d128_pown;
#[cfg(feature = "std")]
mod d128_print;
mod d128_rootn;
mod d128_serde_bid;
mod d128_serde_dpd;
mod d128_sqrt;
mod d128_strip_trailing_zeros;
mod d128_to_integral;
mod d128_total_order;
mod d38;
mod d38_addsub;
mod d38_compare;
mod d38_div;
mod d38_finalize;
mod d38_fma;
mod d38_round_to_integral;
mod d38_sqrt;
mod div_barrett;
mod div_knuth;
mod div_pow10;
mod div_range_recip_mul_pow10;
mod exception754;
mod finalize;
mod flags;
mod integer_parse_print;
mod invalid_cause;
mod magnitude_limits;
mod parse_status;
mod residue;
mod round;
mod u256_div;
mod u256_sqrt;

#[cfg(all(test, feature = "std"))]
mod rosetta;
#[cfg(test)]
mod wave_a_tests;
#[cfg(test)]
mod wave_b_tests;
#[cfg(test)]
mod wave_c_tests;
#[cfg(test)]
mod wave_d_tests;
#[cfg(test)]
mod wave_e_tests;
#[cfg(test)]
mod wave_f_tests;
#[cfg(test)]
mod wave_g_tests;
#[cfg(test)]
mod wave_h_tests;
#[cfg(test)]
mod wave_i_tests;
#[cfg(test)]
mod wave_j_tests;

pub(crate) use bexp_minmax::*;
pub(crate) use comparison754::*;
pub(crate) use context::*;
pub(crate) use d38::*;
pub(crate) use d38_addsub::*;
pub(crate) use d38_compare::*;
pub(crate) use d38_div::*;
pub(crate) use d38_finalize::*;
pub(crate) use d38_fma::*;
pub(crate) use d38_round_to_integral::*;
pub(crate) use d38_sqrt::*;
pub(crate) use d128::*;
pub(crate) use d128_arith_addsub::*;
pub(crate) use d128_arith_compare::*;
pub(crate) use d128_arith_div::*;
pub(crate) use d128_arith_fma::*;
pub(crate) use d128_arith_mul::*;
pub(crate) use d128_compound::*;
pub(crate) use d128_constants::*;
pub(crate) use d128_ctx_min_max::*;
pub(crate) use d128_exp::*;
pub(crate) use d128_exp_constants::*;
pub(crate) use d128_log::*;
pub(crate) use d128_log_constants::*;
pub(crate) use d128_logb_scaleb::*;
pub(crate) use d128_min_max::*;
pub(crate) use d128_next_up_down::*;
pub(crate) use d128_non_computational::*;
pub(crate) use d128_parse::*;
pub(crate) use d128_pow::*;
pub(crate) use d128_pown::*;
#[cfg(feature = "std")]
pub(crate) use d128_print::*;
pub(crate) use d128_rootn::*;
pub(crate) use d128_serde_bid::*;
pub(crate) use d128_serde_dpd::*;
pub(crate) use d128_sqrt::*;
pub(crate) use d128_strip_trailing_zeros::*;
pub(crate) use d128_to_integral::*;
pub(crate) use d128_total_order::*;
pub(crate) use div_barrett::*;
pub(crate) use div_knuth::*;
pub(crate) use div_pow10::*;
pub(crate) use div_range_recip_mul_pow10::*;
pub(crate) use exception754::*;
pub(crate) use finalize::*;
pub(crate) use flags::*;
pub(crate) use integer_parse_print::*;
pub(crate) use invalid_cause::*;
pub(crate) use magnitude_limits::*;
pub(crate) use parse_status::*;
pub(crate) use residue::*;
pub(crate) use round::*;
pub(crate) use u256_div::*;
pub(crate) use u256_sqrt::*;
