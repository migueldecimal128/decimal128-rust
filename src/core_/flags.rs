// Accumulating set of IEEE 754 exception flags (a packed i64 bit word, bit
// positions per Exception754). In the Swift reference this is a shared reference
// type so derived contexts accumulate into one sink; the Rust sharing model is
// settled when Context lands (D-R11). For now it is a plain value.

use super::exception754::Exception754;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Flags {
    pub(crate) bits: i64,
}

impl Flags {
    #[inline(always)]
    pub(crate) fn new() -> Flags {
        return Flags { bits: 0 };
    }

    #[inline(always)]
    pub(crate) fn set(&mut self, exception: Exception754) {
        self.bits |= exception.mask();
    }

    #[inline(always)]
    pub(crate) fn clear(&mut self, exception: Exception754) {
        self.bits &= !exception.mask();
    }

    #[inline(always)]
    pub(crate) fn clearAll(&mut self) {
        self.bits = 0;
    }

    #[inline(always)]
    pub(crate) fn isSet(self, exception: Exception754) -> bool {
        return (self.bits & exception.mask()) != 0;
    }

    /// Raw flag word; provided for fast "any flags set?" checks and for
    /// serialization in test harnesses.
    #[inline(always)]
    pub(crate) fn raw(self) -> i64 {
        return self.bits;
    }

    /// Canonical `xuozi`-ordered letter rendering of the signaled exceptions —
    /// the lingua franca across the fptest/Intel/dectest suites.
    #[cfg(feature = "std")]
    pub(crate) fn exceptionLetters(self) -> String {
        let mut s = String::new();
        if (self.isSet(Exception754::INEXACT)) {
            s.push('x');
        }
        if (self.isSet(Exception754::UNDERFLOW)) {
            s.push('u');
        }
        if (self.isSet(Exception754::OVERFLOW)) {
            s.push('o');
        }
        if (self.isSet(Exception754::DIVISION_BY_ZERO)) {
            s.push('z');
        }
        if (self.isSet(Exception754::INVALID_OPERATION)) {
            s.push('i');
        }
        return s;
    }
}
