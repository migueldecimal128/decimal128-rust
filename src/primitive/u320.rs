// U192 and U320: U192 holds a 48-digit coefficient as a value (< 10^48 < 2^160,
// three limbs); U320 holds a product or radicand of two such (< 10^96 < 2^320, five
// limbs). Both mirror U256: signed i64 limb fields in ascending order (D23), with the
// arithmetic on unsigned 64-bit limbs. Nothing in the library uses them now; they are
// kept, with their tests, from the D48 work.
//
// In Rust: the names follow Swift (R-3). Shifts are straight-line: pick the limbs by
// whole-limb shift q (a match, no loop or stack array), then shift by s = n & 63 with
// the double-shift trick (v >> s | (w << 1) << (63 - s)), which needs no s == 0 special
// case and never shifts by 64 or more (R-6: in Rust that would panic in debug).

use core::cmp::Ordering;

use crate::verify::impossible;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct U192 {
    pub(crate) dw0: i64,
    pub(crate) dw1: i64,
    pub(crate) dw2: i64,
}

impl U192 {
    /// Canonical ascending-limb constructor.
    #[inline(always)]
    pub(crate) const fn new(dw0: i64, dw1: i64, dw2: i64) -> U192 {
        U192 { dw0, dw1, dw2 }
    }

    #[inline(always)]
    pub(crate) const fn from_dw0(dw0: i64) -> U192 {
        U192::new(dw0, 0, 0)
    }

    #[inline(always)]
    pub(crate) const fn zero() -> U192 {
        U192::new(0, 0, 0)
    }

    #[inline(always)]
    pub(crate) fn is_zero(self) -> bool {
        (self.dw0 | self.dw1 | self.dw2) == 0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct U320 {
    pub(crate) dw0: i64,
    pub(crate) dw1: i64,
    pub(crate) dw2: i64,
    pub(crate) dw3: i64,
    pub(crate) dw4: i64,
}

impl U320 {
    /// Canonical ascending-limb constructor.
    #[inline(always)]
    pub(crate) const fn new(dw0: i64, dw1: i64, dw2: i64, dw3: i64, dw4: i64) -> U320 {
        U320 {
            dw0,
            dw1,
            dw2,
            dw3,
            dw4,
        }
    }

    #[inline(always)]
    pub(crate) const fn from_dw0(dw0: i64) -> U320 {
        U320::new(dw0, 0, 0, 0, 0)
    }

    /// Widen a U192 (zero-extended).
    #[inline(always)]
    pub(crate) const fn from_u192(x: U192) -> U320 {
        U320::new(x.dw0, x.dw1, x.dw2, 0, 0)
    }

    #[inline(always)]
    pub(crate) const fn zero() -> U320 {
        U320::new(0, 0, 0, 0, 0)
    }

    #[inline(always)]
    pub(crate) fn is_zero(self) -> bool {
        (self.dw0 | self.dw1 | self.dw2 | self.dw3 | self.dw4) == 0
    }

    /// Narrow to a U192; the value must fit (dw3 == dw4 == 0).
    #[inline(always)]
    pub(crate) fn to_u192(self) -> U192 {
        verify!("U320 does not fit 192 bits", (self.dw3 | self.dw4) == 0);
        U192::new(self.dw0, self.dw1, self.dw2)
    }
}

impl PartialOrd for U320 {
    #[inline(always)]
    fn partial_cmp(&self, other: &U320) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for U320 {
    #[inline(always)]
    fn cmp(&self, other: &U320) -> Ordering {
        cmp_int_320x320(*self, *other).cmp(&0)
    }
}

// MARK: - Limb views (primitive-interior)

#[inline(always)]
pub(crate) fn limbs_320(x: U320) -> [u64; 5] {
    [
        x.dw0 as u64,
        x.dw1 as u64,
        x.dw2 as u64,
        x.dw3 as u64,
        x.dw4 as u64,
    ]
}

#[inline(always)]
pub(crate) fn fromLimbs_320(r: [u64; 5]) -> U320 {
    U320::new(
        r[0] as i64,
        r[1] as i64,
        r[2] as i64,
        r[3] as i64,
        r[4] as i64,
    )
}

// MARK: - Compare, bit length

/// -1, 0 or 1 as x <, ==, > y (unsigned).
#[inline(always)]
pub(crate) fn cmp_int_320x320(x: U320, y: U320) -> i64 {
    if x.dw4 != y.dw4 {
        return if (x.dw4 as u64) < (y.dw4 as u64) {
            -1
        } else {
            1
        };
    }
    if x.dw3 != y.dw3 {
        return if (x.dw3 as u64) < (y.dw3 as u64) {
            -1
        } else {
            1
        };
    }
    if x.dw2 != y.dw2 {
        return if (x.dw2 as u64) < (y.dw2 as u64) {
            -1
        } else {
            1
        };
    }
    if x.dw1 != y.dw1 {
        return if (x.dw1 as u64) < (y.dw1 as u64) {
            -1
        } else {
            1
        };
    }
    if x.dw0 != y.dw0 {
        return if (x.dw0 as u64) < (y.dw0 as u64) {
            -1
        } else {
            1
        };
    }
    0
}

/// x < y (unsigned).
#[inline(always)]
pub(crate) fn isLt_bool_320x320(x: U320, y: U320) -> bool {
    cmp_int_320x320(x, y) < 0
}

/// Number of significant bits; 0 for x == 0.
#[inline(always)]
pub(crate) fn bitLen_int_320(x: U320) -> i64 {
    if x.dw4 != 0 {
        return 320 - (x.dw4 as u64).leading_zeros() as i64;
    }
    if x.dw3 != 0 {
        return 256 - (x.dw3 as u64).leading_zeros() as i64;
    }
    if x.dw2 != 0 {
        return 192 - (x.dw2 as u64).leading_zeros() as i64;
    }
    if x.dw1 != 0 {
        return 128 - (x.dw1 as u64).leading_zeros() as i64;
    }
    64 - (x.dw0 as u64).leading_zeros() as i64
}

/// Limb length: 0 for x == 0, else 1 + the index of the top nonzero limb.
#[inline(always)]
pub(crate) fn limbLen_320(x: U320) -> usize {
    if x.dw4 != 0 {
        return 5;
    }
    if x.dw3 != 0 {
        return 4;
    }
    if x.dw2 != 0 {
        return 3;
    }
    if x.dw1 != 0 {
        return 2;
    }
    if x.dw0 != 0 { 1 } else { 0 }
}

// MARK: - Shifts

/// The five limbs of x moved down by q whole limbs (zero-filled).
#[inline(always)]
fn limbsDown_320(x: U320, q: i64) -> [u64; 5] {
    let [x0, x1, x2, x3, x4] = limbs_320(x);
    if q == 0 {
        [x0, x1, x2, x3, x4]
    } else if q == 1 {
        [x1, x2, x3, x4, 0]
    } else if q == 2 {
        [x2, x3, x4, 0, 0]
    } else if q == 3 {
        [x3, x4, 0, 0, 0]
    } else {
        [x4, 0, 0, 0, 0]
    }
}

/// The five limbs of x moved up by q whole limbs (zero-filled).
#[inline(always)]
fn limbsUp_320(x: U320, q: i64) -> [u64; 5] {
    let [x0, x1, x2, x3, x4] = limbs_320(x);
    if q == 0 {
        [x0, x1, x2, x3, x4]
    } else if q == 1 {
        [0, x0, x1, x2, x3]
    } else if q == 2 {
        [0, 0, x0, x1, x2]
    } else if q == 3 {
        [0, 0, 0, x0, x1]
    } else {
        [0, 0, 0, 0, x0]
    }
}

/// x << n, 0 <= n < 320; bits shifted past 2^320 must be zero.
#[inline(always)]
pub(crate) fn shl_320_320(x: U320, n: i64) -> U320 {
    verify!("", (n >= 0) && (n < 320));
    verify!(
        "shl_320_320 overflow",
        (n == 0) || (bitLen_int_320(x) + n <= 320)
    );
    let [a0, a1, a2, a3, a4] = limbsUp_320(x, n >> 6);
    let s = (n & 63) as u32;
    let t = 63 - s;
    U320::new(
        (a0 << s) as i64,
        ((a1 << s) | ((a0 >> 1) >> t)) as i64,
        ((a2 << s) | ((a1 >> 1) >> t)) as i64,
        ((a3 << s) | ((a2 >> 1) >> t)) as i64,
        ((a4 << s) | ((a3 >> 1) >> t)) as i64,
    )
}

/// x >> n, 0 <= n < 320.
#[inline(always)]
pub(crate) fn shr_320_320(x: U320, n: i64) -> U320 {
    verify!("", (n >= 0) && (n < 320));
    let [a0, a1, a2, a3, a4] = limbsDown_320(x, n >> 6);
    let s = (n & 63) as u32;
    let t = 63 - s;
    U320::new(
        ((a0 >> s) | ((a1 << 1) << t)) as i64,
        ((a1 >> s) | ((a2 << 1) << t)) as i64,
        ((a2 >> s) | ((a3 << 1) << t)) as i64,
        ((a3 >> s) | ((a4 << 1) << t)) as i64,
        (a4 >> s) as i64,
    )
}

/// The low-n-bits mask for limb i (bits 64i .. 64i+63): all ones, partial or
/// none, branch-free.
#[inline(always)]
fn lowMaskLimb(n: i64, i: i64) -> u64 {
    let m = n - 64 * i; // bits of this limb below n
    if m >= 64 {
        return u64::MAX;
    }
    if m <= 0 {
        return 0;
    }
    (1u64 << m) - 1
}

/// True iff any of the low n bits (0 <= n <= 320) of x are set.
#[inline(always)]
pub(crate) fn lowBitsNonZero_320(x: U320, n: i64) -> bool {
    verify!("", (n >= 0) && (n <= 320));
    (((x.dw0 as u64) & lowMaskLimb(n, 0))
        | ((x.dw1 as u64) & lowMaskLimb(n, 1))
        | ((x.dw2 as u64) & lowMaskLimb(n, 2))
        | ((x.dw3 as u64) & lowMaskLimb(n, 3))
        | ((x.dw4 as u64) & lowMaskLimb(n, 4)))
        != 0
}

// MARK: - Add / sub

/// x + y, trapping on 320-bit overflow.
#[inline(always)]
pub(crate) fn add_320_320x320(x: U320, y: U320) -> U320 {
    // Overflow panics.
    let (r0, c0) = (x.dw0 as u64).overflowing_add(y.dw0 as u64);
    let (s1, c1a) = (x.dw1 as u64).overflowing_add(y.dw1 as u64);
    let (r1, c1b) = s1.overflowing_add(c0 as u64);
    let (s2, c2a) = (x.dw2 as u64).overflowing_add(y.dw2 as u64);
    let (r2, c2b) = s2.overflowing_add((c1a | c1b) as u64);
    let (s3, c3a) = (x.dw3 as u64).overflowing_add(y.dw3 as u64);
    let (r3, c3b) = s3.overflowing_add((c2a | c2b) as u64);
    let (s4, c4a) = (x.dw4 as u64).overflowing_add(y.dw4 as u64);
    let (r4, c4b) = s4.overflowing_add((c3a | c3b) as u64);
    if c4a | c4b {
        impossible("add_320_320x320 overflow");
    }
    U320::new(r0 as i64, r1 as i64, r2 as i64, r3 as i64, r4 as i64)
}

/// x + y for a one-limb y, trapping on 320-bit overflow.
#[inline(always)]
pub(crate) fn add_320_320x64(x: U320, y: i64) -> U320 {
    add_320_320x320(x, U320::from_dw0(y))
}

/// x - y, trapping on underflow (x < y).
#[inline(always)]
pub(crate) fn sub_320_320x320(x: U320, y: U320) -> U320 {
    // Underflow panics.
    let (r0, b0) = (x.dw0 as u64).overflowing_sub(y.dw0 as u64);
    let (s1, b1a) = (x.dw1 as u64).overflowing_sub(y.dw1 as u64);
    let (r1, b1b) = s1.overflowing_sub(b0 as u64);
    let (s2, b2a) = (x.dw2 as u64).overflowing_sub(y.dw2 as u64);
    let (r2, b2b) = s2.overflowing_sub((b1a | b1b) as u64);
    let (s3, b3a) = (x.dw3 as u64).overflowing_sub(y.dw3 as u64);
    let (r3, b3b) = s3.overflowing_sub((b2a | b2b) as u64);
    let (s4, b4a) = (x.dw4 as u64).overflowing_sub(y.dw4 as u64);
    let (r4, b4b) = s4.overflowing_sub((b3a | b3b) as u64);
    if b4a | b4b {
        impossible("sub_320_320x320 underflow");
    }
    U320::new(r0 as i64, r1 as i64, r2 as i64, r3 as i64, r4 as i64)
}
