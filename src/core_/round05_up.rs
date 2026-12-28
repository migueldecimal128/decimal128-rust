// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The cold route for GDAS round-05up. The rounding engine (round.rs, finalize.rs)
// never sees ROUND_05_UP. Instead, each operation's rounding entry recognizes it and
// re-enters itself with ROUND_TOWARD_ZERO and a local flag sink, then finishes here:
// when the truncated result is inexact and its last digit is 0 or 5, add one unit in
// the last place.
//
// That gives the round-05up result because the two directions agree on everything
// but that one digit:
// - Round-05up truncates, then moves away from zero only when the discarded digits
//   are nonzero and the kept last digit is 0 or 5.
// - Adding one to a last digit of 0 or 5 never carries, so the exponent and the
//   digit count are those of the truncated result.
// - On overflow, toward-zero gives the largest finite value, whose last digit is 9,
//   so it is unchanged; round-05up also gives the largest finite value.
// - A result that toward-zero collapses to zero is inexact with last digit 0, so it
//   becomes one unit at the result's exponent (for underflow, the smallest
//   subnormal), the round-05up result.
// - The flags are the same: the increment never crosses into or out of the
//   subnormal range, and never reaches the overflow threshold.
//
// In Rust: no closures in the core (CrossPlatformArchitecture.md Section 4), so each
// entry spells the re-entry itself; the local sink is a fresh Context:
//
//     if rounding == Round::ROUND_05_UP {
//         let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
//         let t = op_rnd_ctxnull(..., Round::ROUND_TOWARD_ZERO, Some(&tz));
//         return round05Up_finish_ctxnull(t, &tz, ctxnull);
//     }

use super::context::Context;
use super::d128::{D128, d128_isFinite, d128_qExp, d128_u128};
use super::exception754::Exception754;

/// Round-05up from the toward-zero result: adds one unit in the last place when
/// inexact is set and the finite result's last digit is 0 or 5; otherwise returns
/// truncated unchanged.
pub(crate) fn round05Up_fromTowardZero(truncated: D128, inexact: bool) -> D128 {
    if !inexact || !d128_isFinite(truncated) {
        return truncated;
    }
    // A last digit of 0 or 5 is a coefficient that is a multiple of 5.
    let coeff = d128_u128(truncated);
    if !isMultipleOf5_128(coeff.dw0(), coeff.dw1()) {
        return truncated;
    }
    // The coefficient ends in 0 or 5, so it is at most 10^34 - 5: one more stays
    // canonical, and the carry out of the low word lands in the coefficient bits
    // of the high word, leaving the sign and exponent alone.
    let lo = truncated.ubdLo64.wrapping_add(1);
    let hi = truncated.ubdHi64.wrapping_add(if lo == 0 { 1 } else { 0 });
    let r = D128 {
        ubdLo64: lo,
        ubdHi64: hi,
    };
    verify!("", d128_qExp(r) == d128_qExp(truncated));
    r
}

/// Adds every flag in local to ctxnull's sink (no-op for a None context).
pub(crate) fn round05Up_mergeFlags_ctxnull(local: &Context, ctxnull: Option<&Context>) {
    if let Some(ctx) = ctxnull {
        ctx.merge_raw(local.raw());
    }
}

/// Finishes the route: merges the local flags into ctxnull and applies
/// round05Up_fromTowardZero with the local inexact flag.
pub(crate) fn round05Up_finish_ctxnull(
    truncated: D128,
    local: &Context,
    ctxnull: Option<&Context>,
) -> D128 {
    round05Up_mergeFlags_ctxnull(local, ctxnull);
    round05Up_fromTowardZero(truncated, local.isSet(Exception754::INEXACT))
}

/// Whether the 128-bit unsigned value (dw1:dw0) is a multiple of 5. Because
/// 2^32 = 1 (mod 5), the value is congruent to the sum of its four 32-bit
/// pieces; that sum is below 2^34, so one signed remainder finishes it.
fn isMultipleOf5_128(dw0: i64, dw1: i64) -> bool {
    let mask: i64 = 0xFFFF_FFFF;
    let sum = (dw0 & mask) + ((dw0 >> 32) & mask) + (dw1 & mask) + ((dw1 >> 32) & mask);
    (sum % 5) == 0
}
