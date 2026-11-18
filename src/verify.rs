//! Internal assertion contracts — CrossPlatformArchitecture.md §9.
//!
//! Three contracts, identical in behavior across every port, spelled in each
//! language's idiom:
//!
//! - [`verify!`] — compile-gated state assertion (§9.1). Emitted only under
//!   the `verify` cargo feature, like Swift's `#if VERIFY_ENABLED`. When the
//!   feature is off the condition is not even compiled, so it costs nothing —
//!   the Rust macro form is the sanctioned analogue of C's `verify` macro and
//!   the HLLs' closure form (§9.1 names this a deliberate per-port divergence).
//! - [`demand`] — production runtime guard (§9.2): always evaluated, routes to
//!   `impossible` on failure.
//! - [`impossible`] — unconditional abort returning `!`, the Rust spelling of
//!   Swift's `Never` (§9.3).
//!
//! Messages are `&str` literals so the contracts stay `no_std`/alloc-free.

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
