// QUAD_TAB[n] is the four ASCII characters of n < 10^4 with leading zeros, the
// thousands in the low byte. Two entries make the eight-digit lane of the print path.
//
// In Rust: the table is padded with zeros to 2^14 entries so that an index masked with
// QUAD_TAB_BCE is provably in bounds (the crate forbids unchecked indexing); for every
// in-contract n < 10^4 the mask is a no-op. Built once, at compile time.

const QUAD_TAB_LEN: usize = 1 << 14;
const QUAD_TAB_BCE: u64 = (QUAD_TAB_LEN - 1) as u64;

const fn buildQuadTab() -> [u32; QUAD_TAB_LEN] {
    let mut t = [0u32; QUAD_TAB_LEN];
    let mut n = 0;
    while n < 10000 {
        let a = (n / 1000) as u32;
        let b = (n / 100 % 10) as u32;
        let c = (n / 10 % 10) as u32;
        let d = (n % 10) as u32;
        t[n] = (0x30 + a) | ((0x30 + b) << 8) | ((0x30 + c) << 16) | ((0x30 + d) << 24);
        n += 1;
    }
    t
}

static QUAD_TAB: [u32; QUAD_TAB_LEN] = buildQuadTab();

/// The four ASCII digits of n < 10^4, the first in the low byte.
#[inline(always)]
pub(crate) fn quadTab(n: u64) -> u32 {
    verify!("", n < 10000);
    QUAD_TAB[(n & QUAD_TAB_BCE) as usize]
}
