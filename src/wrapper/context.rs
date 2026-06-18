//! The arithmetic context (`WrapperLayer.md §2.2`, §4.6) — a rounding direction
//! plus an accumulating flag sink. It wraps the engine's `Context`, whose `Cell`
//! flag sink makes this type `!Sync`: the compiler enforces the "one context per
//! task" contract that Swift can only document (its `DecimalContext` is a
//! non-`Sendable` class).

use super::decimal128::Decimal128;
use super::flags::DecimalFlags;
use super::rounding::Rounding;
use crate::core_::{Context, d128_parse_ctx};

/// A rounding direction and a flag sink that `*_context` operations accumulate
/// into. Construct one, drive context-flavored operations with it, then read
/// `raised_flags()`.
pub struct DecimalContext {
    inner: Context,
}

impl Default for DecimalContext {
    fn default() -> DecimalContext {
        DecimalContext::new()
    }
}

impl DecimalContext {
    /// A fresh context: round-to-nearest-ties-to-even, no flags raised.
    pub fn new() -> DecimalContext {
        DecimalContext {
            inner: Context::new(),
        }
    }

    /// A fresh context with the given rounding direction and no flags raised.
    pub fn with_rounding(rounding: Rounding) -> DecimalContext {
        DecimalContext {
            inner: Context::with_rounding(rounding.to_core()),
        }
    }

    /// The current rounding direction.
    pub fn rounding(&self) -> Rounding {
        Rounding::from_core(self.inner.round)
    }

    /// Set the rounding direction (affects subsequent `*_context` operations).
    pub fn set_rounding(&mut self, rounding: Rounding) {
        self.inner.set_round(rounding.to_core());
    }

    /// A snapshot of the flags raised so far.
    pub fn raised_flags(&self) -> DecimalFlags {
        DecimalFlags::from_raw(self.inner.raw())
    }

    /// Reset the flag sink to empty.
    pub fn clear_flags(&self) {
        self.inner.clear();
    }

    /// IEEE/GDAS parse (§4.5): rounds an over-precision literal by this context's
    /// rounding (raising `inexact`), and yields a quiet NaN with
    /// `invalidOperation` for malformed input — never a failure. Flags accumulate
    /// into this context. (Contrast [`Decimal128::parse`], which is context-free
    /// and returns `None` on malformed input.)
    pub fn parse_or_nan(&self, text: &str) -> Decimal128 {
        match d128_parse_ctx(text, &self.inner) {
            Some(d) => Decimal128::from_core(d),
            // d128_parse_ctx already raised invalidOperation on the context.
            None => Decimal128::NAN,
        }
    }

    /// The wrapped engine context (used by the `Decimal128` `*_context`
    /// operations and `parse_or_nan`, added in later phases).
    pub(crate) fn core(&self) -> &Context {
        &self.inner
    }
}
