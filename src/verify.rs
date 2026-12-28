// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

//! The three internal assertion contracts (CrossPlatformArchitecture.md Section 9),
//! identical in behavior across every port and spelled in each language's idiom:
//!   - verify -- compile-gated state assertion (Section 9.1): checked only in a verify
//!     build, compiled to nothing otherwise.
//!   - demand -- production runtime guard (Section 9.2): always evaluated; routes
//!     through impossible on failure.
//!   - impossible -- unconditional abort for unreachable code (Section 9.3); it does
//!     not return.
//!
//! The empty string "" is the legal way to omit a message (the regime prohibits
//! defaulting it).
//!
//! In Rust: verify! is emitted only under the verify cargo feature, like Swift's
//! #if VERIFY_ENABLED; when the feature is off the condition is not even compiled. The
//! macro form is the sanctioned analogue of C's verify macro and the HLLs' closure form
//! (Section 9.1 names this a deliberate per-port divergence). impossible returns !, the
//! Rust spelling of Swift's Never. Messages are &str literals, so the contracts stay
//! no_std / alloc-free.

/// Production runtime guard (CrossPlatformArchitecture.md Section 9.2): always
/// evaluated; aborts through impossible when cond is false. Message first,
/// condition second. An empty msg renders as "demand failed".
#[inline(always)]
#[track_caller]
pub(crate) fn demand(msg: &str, cond: bool) {
    if !cond {
        impossible(if msg.is_empty() { "demand failed" } else { msg });
    }
}

/// Unconditional abort marking unreachable code (CrossPlatformArchitecture.md
/// Section 9.3); never returns.
#[inline(always)]
#[track_caller]
pub(crate) fn impossible(msg: &str) -> ! {
    // Returns the never type ! -- Rust's equivalent of Swift -> Never / C noreturn.
    panic!("{msg}")
}

/// Compile-gated state assertion (§9.1).
///
/// `verify!(msg, cond)` evaluates `cond` and aborts on failure — but only when
/// the `verify` feature is enabled. With the feature off it expands to nothing,
/// so neither the message nor the condition is compiled into the binary.
macro_rules! verify {
    ($msg:expr, $cond:expr) => {{
        #[cfg(feature = "verify")]
        {
            if !($cond) {
                let m: &str = $msg;
                $crate::verify::impossible(if m.is_empty() { "verify failed" } else { m });
            }
        }
    }};
}
