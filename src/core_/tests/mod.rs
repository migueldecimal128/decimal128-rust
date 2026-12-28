// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// In-crate test tree for the Core tier. White-box (`pub(crate)`) tests must live
// in the crate — an external `tests/` crate sees only the public API — so they
// are gathered here, gated `#[cfg(test)]` (compiled out of every non-test
// build). Files and test names follow the Swift reference's tests; `rosetta` is
// the conformance harness (std-only, since it reads the corpora from the
// filesystem).

mod bexp_min_max;
mod bid128_round_trip;
mod bid64_decode;
mod codec_hex;
mod d128_sqrt;
#[cfg(feature = "std")]
mod d48_gap_lines;
mod dpd128_round_trip;
mod dpd64_decode;
#[cfg(feature = "std")]
mod dpd64_telco;
mod finance;
mod fits_int64;
#[cfg(feature = "std")]
mod golden_log_exp;
mod hash;
mod nan_paren_payload;
mod non_finite_payload;
mod parse_residual;
#[cfg(feature = "std")]
mod print_eight_digit_path;
mod quantize_coarser;
#[cfg(feature = "std")]
mod result_digest;
#[cfg(feature = "std")]
mod rosetta;
mod round05_up;
mod round_and_finalize128;
mod round_and_finalize256;
mod round_up;
mod to_uint64;
mod u256_div_pow10;
