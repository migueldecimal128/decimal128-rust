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

/// Production runtime guard (§9.2). Aborts via [`impossible`] when `cond` is
/// false; survives into release builds. Argument order mirrors the Swift
/// reference (`demand("msg") { cond }`): message first, condition second. An
/// empty `msg` (`""`) is a legal omission and renders as `"demand failed"`.
#[inline(always)]
#[track_caller]
pub(crate) fn demand(msg: &str, cond: bool) {
    if !cond {
        impossible(if msg.is_empty() { "demand failed" } else { msg });
    }
}

/// Unconditional abort marking unreachable code (§9.3). Returns the never type
/// `!` — Rust's equivalent of Swift `-> Never` / C `noreturn`.
#[inline(always)]
#[track_caller]
pub(crate) fn impossible(msg: &str) -> ! {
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
