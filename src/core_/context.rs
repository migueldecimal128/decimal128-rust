// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use core::cell::Cell;

use super::d128::{
    D128, D128_NEG_INFINITY, D128_POS_INFINITY, D128_QNAN0, d128_isNaN, d128_isQuietNaN,
    d128_isSignaling, d128_quieted,
};
use super::exception754::Exception754;
use super::flags::Flags;
use super::invalid_cause::InvalidCause;
use super::round::Round;

/// Configuration and flag-accumulation context for decimal128 arithmetic. A Context
/// carries a rounding direction that governs how inexact results are rounded, and a
/// shared Flags sink that accumulates the IEEE 754 exception flags raised by operations
/// performed through it. Operations without a context round ties-to-even and track no
/// flags.
///
/// Reference semantics: passing a context hands over a shared reference; a change to
/// its rounding or its flags sink is visible to every holder. withRounding returns a new
/// context that shares the same Flags sink, so a sequence of operations under different
/// rounding modes accumulates every raised flag into one sink; withRoundingAndNewFlags
/// starts a fresh sink.
///
/// Concurrency: a context and its Flags are for use within a single task. To use
/// contexts from several tasks, construct one per task and aggregate the flags at the
/// end.
///
/// In Rust: the shared mutable sink is a Cell (no_std-clean), and the context is threaded
/// as `&Context` / `Option<&Context>`; `&Context` is Copy, so this reproduces the
/// reference passing without &mut reborrow friction (D-R11).
pub(crate) struct Context {
    pub(crate) round: Round,
    flags: Cell<Flags>,
}

impl Default for Context {
    fn default() -> Context {
        Context::new()
    }
}

impl Context {
    /// IEEE 754 defaults: tiesToEven and an empty flag sink.
    pub(crate) fn new() -> Context {
        Context {
            round: Round::ROUND_TIES_TO_EVEN,
            flags: Cell::new(Flags::new()),
        }
    }

    /// IEEE 754 default context. Equivalent to `Context()`.
    pub(crate) fn ieee754() -> Context {
        Context::new()
    }

    /// Returns a new context with the given rounding direction and a
    /// fresh, empty `Flags` sink.
    pub(crate) fn with_rounding(newRounding: Round) -> Context {
        // Swift's withRoundingAndNewFlags: a Rust Context owns its flags in a Cell,
        // so it cannot share another context's flags (rust-cell-flags).
        Context {
            round: newRounding,
            flags: Cell::new(Flags::new()),
        }
    }

    #[inline(always)]
    pub(crate) fn set_exception(&self, exception: Exception754) {
        let mut f = self.flags.get();
        f.set(exception);
        self.flags.set(f);
    }

    /// Clears one exception flag in this context's sink.
    pub(crate) fn clear_exception(&self, exception: Exception754) {
        let mut f = self.flags.get();
        f.clear(exception);
        self.flags.set(f);
    }

    /// Adds every flag in the raw word `bits` to this context's sink.
    pub(crate) fn merge_raw(&self, bits: i64) {
        let mut f = self.flags.get();
        f.bits |= bits;
        self.flags.set(f);
    }

    /// Whether the given exception flag is currently set.
    pub(crate) fn isSet(&self, exception: Exception754) -> bool {
        self.flags.get().isSet(exception)
    }

    /// Reset the flag sink to empty (the wrapper's `DecimalContext.clear_flags`).
    pub(crate) fn clear(&self) {
        self.flags.set(Flags::new());
    }

    /// Convenience predicate for the `overflow` flag.
    pub(crate) fn isOverflow(&self) -> bool {
        self.isSet(Exception754::OVERFLOW)
    }

    /// Convenience predicate for the `underflow` flag.
    pub(crate) fn isUnderflow(&self) -> bool {
        self.isSet(Exception754::UNDERFLOW)
    }

    /// Canonical letter rendering of the signaled exceptions (see `Flags`).
    #[cfg(feature = "std")]
    pub(crate) fn exceptionLetters(&self) -> String {
        self.flags.get().exceptionLetters()
    }

    /// The raised exception flags as the raw `Int` bit word, bit positions per
    /// `Exception754` (`INVALID_OPERATION=0 ... INEXACT=4`). This is the Int-typed
    /// boundary the wrapper reads to build its public `DecimalFlags` OptionSet
    /// (CrossPlatformArchitecture.md Section 6.4); only the low 5 bits are ever set.
    pub(crate) fn exceptionFlagsInt(&self) -> i64 {
        self.flags.get().raw()
    }

    pub(crate) fn raw(&self) -> i64 {
        self.flags.get().raw()
    }
}

/// Whether this context's rounding direction is `towardNegative`.
pub(crate) fn isRoundTowardNegative(ctx: &Context) -> bool {
    ctx.round == Round::ROUND_TOWARD_NEGATIVE
}

/// The context-free counterpart of isRoundTowardNegative, used where no context
/// is threaded: always false (the default rounding is ties-to-even).
#[inline(always)]
pub(crate) fn isRoundTowardNegative_quiet() -> bool {
    false
}

/// Signals inexact and returns d.
#[inline(always)]
pub(crate) fn ctxSignalInexact_ctxnull(ctx: &Context, d: D128) -> D128 {
    ctx.set_exception(Exception754::INEXACT);
    d
}

/// Signals overflow and inexact, and returns d.
#[inline(always)]
pub(crate) fn ctxSignalInexactOverflow_ctxnull(ctx: &Context, d: D128) -> D128 {
    ctx.set_exception(Exception754::OVERFLOW);
    ctx.set_exception(Exception754::INEXACT);
    d
}

#[inline(always)]
pub(crate) fn ctxSignalInexactUnderflow_ctxnull(ctx: &Context, d: D128) -> D128 {
    ctx.set_exception(Exception754::UNDERFLOW);
    ctx.set_exception(Exception754::INEXACT);
    d
}

/// Signals divisionByZero (when ctxnull is non-nil) and returns the infinity of
/// the given sign.
#[inline(always)]
pub(crate) fn ctxSignalDivByZero_ctxnull(ctxnull: Option<&Context>, sign: bool) -> D128 {
    if let Some(c) = ctxnull {
        c.set_exception(Exception754::DIVISION_BY_ZERO);
    }
    if sign {
        D128_NEG_INFINITY
    } else {
        D128_POS_INFINITY
    }
}

/// Signals invalidOperation (when ctxnull is non-nil) and returns result.
pub(crate) fn ctxSignalInvalidOperation_ctxnull(
    ctxnull: Option<&Context>,
    cause: InvalidCause,
    result: D128,
) -> D128 {
    let _ = cause;
    if let Some(c) = ctxnull {
        c.set_exception(Exception754::INVALID_OPERATION);
    }
    result
}

/// Returns nan quieted and signals invalidOperation (when ctxnull is non-nil).
/// The operand must be a NaN; callers pass one only when an operand was
/// signaling.
#[inline(always)]
pub(crate) fn ctxSignalSNanOperandFound_ctxnull(ctxnull: Option<&Context>, nan: D128) -> D128 {
    verify!("", d128_isNaN(nan));
    let quieted = if d128_isSignaling(nan) {
        d128_quieted(nan)
    } else {
        nan
    };
    if let Some(c) = ctxnull {
        c.set_exception(Exception754::INVALID_OPERATION);
    }
    quieted
}

/// Selects and propagates the NaN of a two-operand operation: x's, unless only
/// y is a NaN or only y is signaling. If either operand is signaling, the
/// result is quieted and invalidOperation is signaled.
#[inline(never)]
pub(crate) fn ctxNanOperand2_ctxnull(ctxnull: Option<&Context>, x: D128, y: D128) -> D128 {
    verify!("", d128_isNaN(x) || d128_isNaN(y));
    let take_y = !d128_isNaN(x) || (d128_isSignaling(y) && !d128_isSignaling(x));
    let the_nan = if take_y { y } else { x };
    verify!("", d128_isNaN(the_nan));
    let is_signaling = d128_isSignaling(x) || d128_isSignaling(y);
    if !is_signaling {
        return the_nan;
    }
    ctxSignalSNanOperandFound_ctxnull(ctxnull, the_nan)
}

/// Propagates a single NaN operand: a quiet NaN unchanged; a signaling NaN
/// quieted, with invalidOperation signaled.
pub(crate) fn ctxNanOperand1_ctxnull(ctxnull: Option<&Context>, x: D128) -> D128 {
    verify!("", d128_isNaN(x));
    if d128_isQuietNaN(x) {
        return x;
    }
    ctxSignalSNanOperandFound_ctxnull(ctxnull, x)
}

// MARK: - Quiet (no-context) signal variants

#[inline(always)]
pub(crate) fn signalDivByZero_quiet(resultSign: bool) -> D128 {
    if resultSign {
        D128_NEG_INFINITY
    } else {
        D128_POS_INFINITY
    }
}

#[inline(always)]
pub(crate) fn signalInexactOverflow_quiet(dec: D128) -> D128 {
    dec
}

#[inline(always)]
pub(crate) fn signalInexactUnderflow_quiet(dec: D128) -> D128 {
    dec
}

#[inline(always)]
pub(crate) fn signalInvalidCmp754_quiet() {}

#[inline(always)]
pub(crate) fn signalSNanOperandFound_quiet(theNaN: D128) -> D128 {
    verify!("", d128_isNaN(theNaN));
    d128_quieted(theNaN)
}
