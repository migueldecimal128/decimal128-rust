// The internal Comparison754 enum — the Core's compare currency. Its raw values
// ARE the tri-state boundary codes (LT/EQ/GT/UNORDERED), so cores cross the
// wrapper/core boundary via the raw value with no mapping table.

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i64)]
pub(crate) enum Comparison754 {
    LT = 0,
    EQ = 1,
    GT = 2,
    UNORDERED = 3,
}

impl Comparison754 {
    #[inline(always)]
    pub(crate) fn rawValue(self) -> i64 {
        return self as i64;
    }

    /// Maps a signum (-1/0/1) to LT/EQ/GT via `signum + 1`. Never UNORDERED.
    #[inline(always)]
    pub(crate) fn fromSignum(signum: i64) -> Comparison754 {
        verify!("", signum >= -1 && signum <= 1);
        let v = signum + 1;
        return if (v == 0) {
            Comparison754::LT
        } else if (v == 1) {
            Comparison754::EQ
        } else {
            Comparison754::GT
        };
    }
}

pub(crate) const CMP754_LT: i64 = Comparison754::LT as i64;
pub(crate) const CMP754_EQ: i64 = Comparison754::EQ as i64;
pub(crate) const CMP754_GT: i64 = Comparison754::GT as i64;
pub(crate) const CMP754_UNORDERED: i64 = Comparison754::UNORDERED as i64;
