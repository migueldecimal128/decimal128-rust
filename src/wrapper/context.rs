//! The arithmetic context (`WrapperLayer.md §2.2`, §4.6) — a rounding direction
//! plus an accumulating flag sink. It wraps the engine's `Context`, whose `Cell`
//! flag sink makes this type `!Sync`: the compiler enforces the "one context per
//! task" contract that Swift can only document (its `DecimalContext` is a
//! non-`Sendable` class).

use super::flags::DecimalFlags;
use super::rounding::Rounding;
use crate::core_::Context;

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

    /// The wrapped engine context (used by the `Decimal128` `*_context`
    /// operations and `parse_ieee`, added in later phases).
    pub(crate) fn core(&self) -> &Context {
        &self.inner
    }
}
