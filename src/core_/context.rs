// Configuration + flag-accumulation context for decimal128 arithmetic. Carries
// a rounding direction and a flag sink. The Swift reference makes Context a
// shared reference type; Rust models the shared mutable sink with `Cell<Flags>`
// (no_std-clean) and threads the context by `&Context` / `Option<&Context>` —
// `&Context` is Copy, so this reproduces the reference-passing without `&mut`
// reborrow friction (D-R11). Derived-context flag sharing is a wrapper concern.

use core::cell::Cell;

use super::d128::{
    D128, D128_NEG_INFINITY, D128_POS_INFINITY, D128_QNAN0, d128_isNAN, d128_isQNAN, d128_isSNAN,
    d128_quieted,
};
use super::exception754::Exception754;
use super::flags::Flags;
use super::invalid_cause::InvalidCause;
use super::round::Round;

pub(crate) struct Context {
    pub(crate) round: Round,
    flags: Cell<Flags>,
}

impl Default for Context {
    fn default() -> Context {
        return Context::new();
    }
}

impl Context {
    /// IEEE 754 defaults: tiesToEven and an empty flag sink.
    pub(crate) fn new() -> Context {
        return Context {
            round: Round::TIES_TO_EVEN,
            flags: Cell::new(Flags::new()),
        };
    }

    pub(crate) fn with_rounding(rounding: Round) -> Context {
        return Context {
            round: rounding,
            flags: Cell::new(Flags::new()),
        };
    }

    pub(crate) fn ieee754() -> Context {
        return Context::new();
    }

    #[inline(always)]
    pub(crate) fn set_exception(&self, exception: Exception754) {
        let mut f = self.flags.get();
        f.set(exception);
        self.flags.set(f);
    }

    pub(crate) fn isSet(&self, exception: Exception754) -> bool {
        return self.flags.get().isSet(exception);
    }

    /// Reset the flag sink to empty (the wrapper's `DecimalContext.clear_flags`).
    pub(crate) fn clear(&self) {
        self.flags.set(Flags::new());
    }

    /// Replace the rounding direction (the wrapper's `DecimalContext.set_rounding`).
    pub(crate) fn set_round(&mut self, round: Round) {
        self.round = round;
    }

    pub(crate) fn isOverflow(&self) -> bool {
        return self.isSet(Exception754::OVERFLOW);
    }

    pub(crate) fn isUnderflow(&self) -> bool {
        return self.isSet(Exception754::UNDERFLOW);
    }

    /// Raw flag word (low 5 bits), bit positions per Exception754.
    pub(crate) fn exceptionFlagsInt(&self) -> i64 {
        return self.flags.get().raw();
    }

    pub(crate) fn raw(&self) -> i64 {
        return self.flags.get().raw();
    }

    #[cfg(feature = "std")]
    pub(crate) fn exceptionLetters(&self) -> String {
        return self.flags.get().exceptionLetters();
    }
}

pub(crate) fn isRoundTowardNegative(ctx: &Context) -> bool {
    return ctx.round == Round::TOWARD_NEGATIVE;
}

#[inline(always)]
pub(crate) fn isRoundTowardNegative_quiet() -> bool {
    return false;
}

#[inline(always)]
pub(crate) fn ctxSignalInexact_ctxnull(ctx: &Context, d: D128) -> D128 {
    ctx.set_exception(Exception754::INEXACT);
    return d;
}

#[inline(always)]
pub(crate) fn ctxSignalInexactOverflow_ctxnull(ctx: &Context, d: D128) -> D128 {
    ctx.set_exception(Exception754::OVERFLOW);
    ctx.set_exception(Exception754::INEXACT);
    return d;
}

#[inline(always)]
pub(crate) fn ctxSignalInexactUnderflow_ctxnull(ctx: &Context, d: D128) -> D128 {
    ctx.set_exception(Exception754::UNDERFLOW);
    ctx.set_exception(Exception754::INEXACT);
    return d;
}

#[inline(always)]
pub(crate) fn ctxSignalDivByZero_ctxnull(ctxnull: Option<&Context>, sign: bool) -> D128 {
    if let Some(c) = ctxnull {
        c.set_exception(Exception754::DIVISION_BY_ZERO);
    }
    return if (sign) {
        D128_NEG_INFINITY
    } else {
        D128_POS_INFINITY
    };
}

pub(crate) fn ctxSignalInvalidOperation_ctxnull(
    ctxnull: Option<&Context>,
    cause: InvalidCause,
) -> D128 {
    return ctxSignalInvalidOperationWithResult(ctxnull, cause, D128_QNAN0);
}

pub(crate) fn ctxSignalInvalidOperationWithResult(
    ctxnull: Option<&Context>,
    _cause: InvalidCause,
    result: D128,
) -> D128 {
    if let Some(c) = ctxnull {
        c.set_exception(Exception754::INVALID_OPERATION);
    }
    return result;
}

#[inline(always)]
pub(crate) fn ctxSignalSNanOperandFound_ctxnull(ctxnull: Option<&Context>, nan: D128) -> D128 {
    verify!("", d128_isNAN(nan));
    let quieted = if (d128_isSNAN(nan)) {
        d128_quieted(nan)
    } else {
        nan
    };
    if let Some(c) = ctxnull {
        c.set_exception(Exception754::INVALID_OPERATION);
    }
    return quieted;
}

#[inline(never)]
pub(crate) fn ctxNanOperand2_ctxnull(ctxnull: Option<&Context>, x: D128, y: D128) -> D128 {
    verify!("", d128_isNAN(x) || d128_isNAN(y));
    let take_y = !d128_isNAN(x) || (d128_isSNAN(y) && !d128_isSNAN(x));
    let the_nan = if (take_y) { y } else { x };
    verify!("", d128_isNAN(the_nan));
    let is_signaling = d128_isSNAN(x) || d128_isSNAN(y);
    if (!is_signaling) {
        return the_nan;
    }
    return ctxSignalSNanOperandFound_ctxnull(ctxnull, the_nan);
}

pub(crate) fn ctxNanOperand1_ctxnull(ctxnull: Option<&Context>, x: D128) -> D128 {
    verify!("", d128_isNAN(x));
    if (d128_isQNAN(x)) {
        return x;
    }
    return ctxSignalSNanOperandFound_ctxnull(ctxnull, x);
}

// MARK: - Quiet (no-context) signal variants

#[inline(always)]
pub(crate) fn signalInvalidOperation_quiet(_invalidCause: InvalidCause) -> D128 {
    return D128_QNAN0;
}

#[inline(always)]
pub(crate) fn signalDivByZero_quiet(resultSign: bool) -> D128 {
    return if (resultSign) {
        D128_NEG_INFINITY
    } else {
        D128_POS_INFINITY
    };
}

#[inline(always)]
pub(crate) fn signalInexactOverflow_quiet(dec: D128) -> D128 {
    return dec;
}

#[inline(always)]
pub(crate) fn signalInexactUnderflow_quiet(dec: D128) -> D128 {
    return dec;
}

#[inline(always)]
pub(crate) fn signalInvalidOperationWithResult_quiet(
    _invalidCause: InvalidCause,
    theNaN: D128,
) -> D128 {
    return theNaN;
}

#[inline(always)]
pub(crate) fn signalInvalidCompare_quiet() {}

#[inline(always)]
pub(crate) fn signalSNanOperandFound_quiet(theNaN: D128) -> D128 {
    verify!("", d128_isNAN(theNaN));
    return d128_quieted(theNaN);
}
