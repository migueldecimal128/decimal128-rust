// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// A small multiple-precision binary floating-point arithmetic, and the correctly
// rounded evaluation built on it: a port of decimal128-c's MultiPrecisionElementary.c,
// itself a port of Go's math/decimal (internal/decimal mp.go and elementary.go), so
// that exp, log, log10, rootn, pow, pown and compound give Go's results bit for bit.
// exp10, ln(1 + x), log2(1 + x), log10(1 + x), e^x - 1 and 10^x - 1, which Go does not
// have, use the same evaluation.
//
// Every operation takes its precision n, in 64-bit words, and truncates its result
// toward zero to n words. An evaluation computes its value at 3 words, takes 37 digits
// (the format's 34 and 3 more), and redoes it at twice the precision if an error of the
// evaluation could change those digits (Ziv's strategy).
//
// Function by function it follows the C (and decimal128-swift 18248ba, which ports the
// same), so that its results are the C's; each function's comment gives the Go name it
// ports.
//
// In Rust: the crate forbids unsafe code, so there are no pointers. The words of an
// evaluation are one store (WordArena), and a MultiWordFloat (Go's mpf, a slice in Go,
// a pointer and a length in C) names its words by their index in the store. The
// constant tables (elementary_tables.rs), which the C passes as operands in place, are
// copied into the store when an operand needs them; small temporary buffers are local
// arrays. An evaluation starts in a 128-word store on the stack, which every pass in
// the test inputs fits; a request beyond it moves the store's words into a 4096-word
// heap store (a spill) and the pass goes on there, so that no word is ever handed out
// twice. Without the std feature there is no allocator: the evaluation runs in a
// 4096-word stack store from the start. Shifts by an amount the C guarantees to be
// below 64 are plain shifts; Go's shift by 64, which gives 0, is shl64/shr64.

use super::*;
use crate::primitive::*;
use crate::verify::{demand, impossible};

use super::elementary_tables::{MP_LN2_WORDS, MP_LN10_WORDS, MP_POWER_OF_TEN_RECIPROCALS};

// MARK: - Words

/// leadingZeros64 is Go's lz64.
#[inline(always)]
fn leadingZeros64(x: u64) -> u32 {
    x.leading_zeros()
}
/// bitLength64 is Go's len64.
#[inline(always)]
fn bitLength64(x: u64) -> i64 {
    64 - x.leading_zeros() as i64
}

/// x >> n, 0 for n == 64 (Go's shift).
#[inline(always)]
fn shr64(x: u64, n: u32) -> u64 {
    x.checked_shr(n).unwrap_or(0)
}

/// divide128By64 is Go's bits.Div64, for hi < d: the quotient and the remainder.
#[inline(always)]
fn divide128By64(hi: u64, lo: u64, d: u64) -> (u64, u64) {
    let n = ((hi as u128) << 64) | lo as u128;
    let d = d as u128;
    ((n / d) as u64, (n % d) as u64)
}

// MARK: - Multi-word floats (Go's mpf) and the arena

/// A MultiWordFloat (Go's mpf) is the number (-1)^negative * words * 2^binaryExponent,
/// where words is the integer whose wordCount words, least significant first, start at
/// index words of the evaluation's store. A nonzero MultiWordFloat returned by a
/// function here is normalized: the top bit of its last word is set. wordCount 0 is
/// zero (Go's nil slice), and its words are never read.
#[derive(Clone, Copy)]
struct MultiWordFloat {
    words: usize,
    wordCount: usize,
    binaryExponent: i64,
    negative: bool,
}

#[inline(always)]
fn zeroFloat() -> MultiWordFloat {
    MultiWordFloat {
        words: 0,
        wordCount: 0,
        binaryExponent: 0,
        negative: false,
    }
}

/// binaryExponentAbove (Go's top) returns the exponent of the power of two just above |x|.
#[inline(always)]
fn binaryExponentAbove(x: MultiWordFloat) -> i64 {
    x.binaryExponent + 64 * x.wordCount as i64
}

/// The full store: what decimal128-c puts on the stack for every evaluation.
const EVALUATION_STORE_WORDS: usize = 4096;

/// The store an evaluation starts in (with the std feature). The passes at 3 and 6
/// words, which nearly every evaluation ends with, need at most 78 words in the test
/// corpora and random cases (decimal128-swift's measure); the constants this port
/// copies in add a few. A pass that needs more spills into the full store.
#[cfg(feature = "std")]
const SMALL_STORE_WORDS: usize = 128;

/// Where the words of an evaluation are: the stack store it starts in, or the heap
/// store it spilled into.
enum EvaluationStore<'s> {
    Stack(&'s mut [u64]),
    #[cfg(feature = "std")]
    Heap(std::vec::Vec<u64>),
}

/// The words of one evaluation (Go's arena). overflowed is set when a request does not
/// fit in the full store, and the pass's value is not used (evaluateWithRisingPrecision
/// sizes its precisions so that this does not happen; it is the backstop).
struct WordArena<'s> {
    store: EvaluationStore<'s>,
    used: usize,
    overflowed: bool,
}

impl<'s> WordArena<'s> {
    #[inline(always)]
    fn new(store: &'s mut [u64]) -> WordArena<'s> {
        WordArena {
            store: EvaluationStore::Stack(store),
            used: 0,
            overflowed: false,
        }
    }

    /// The store's words.
    #[inline(always)]
    fn w(&mut self) -> &mut [u64] {
        match &mut self.store {
            EvaluationStore::Stack(s) => s,
            #[cfg(feature = "std")]
            EvaluationStore::Heap(v) => v.as_mut_slice(),
        }
    }

    #[inline(always)]
    fn capacity(&self) -> usize {
        match &self.store {
            EvaluationStore::Stack(s) => s.len(),
            #[cfg(feature = "std")]
            EvaluationStore::Heap(v) => v.len(),
        }
    }
}

/// arenaTakeWords is Go's arenaWords: the index of k words of the store.
#[inline(always)]
fn arenaTakeWords(a: &mut WordArena, k: usize) -> usize {
    if a.used + k > a.capacity() {
        arenaTakeWordsBeyond(a, k);
    }
    let w = a.used;
    a.used += k;
    w
}

/// arenaTakeWordsBeyond makes room for a request the store has none for. From the
/// stack store it spills: the words in use move to a full store on the heap, at the
/// same indices, and the pass goes on there. Past the full store (never in practice)
/// the pass is marked overflowed, and its value is not used; the store grows, so that
/// the pass still runs on words of its own.
#[cold]
#[inline(never)]
fn arenaTakeWordsBeyond(a: &mut WordArena, k: usize) {
    let need = a.used + k;
    #[cfg(feature = "std")]
    {
        if a.capacity() >= EVALUATION_STORE_WORDS {
            a.overflowed = true;
        }
        let used = a.used;
        match &mut a.store {
            EvaluationStore::Stack(s) => {
                let mut v = std::vec![0u64; need.max(EVALUATION_STORE_WORDS)];
                v[..used].copy_from_slice(&s[..used]);
                a.store = EvaluationStore::Heap(v);
            }
            EvaluationStore::Heap(v) => v.resize(need, 0),
        }
    }
    #[cfg(not(feature = "std"))]
    {
        let _ = need;
        impossible("multiple-precision evaluation: the full store is too small");
    }
}

/// copyWords copies k words from s to d in the store, ascending, so d may overlap s from
/// below. Up to six words are stored one by one: a library memmove costs more than the
/// copy at the sizes these evaluations use (3 to 6 words at the first precision).
#[inline(always)]
fn copyWords(w: &mut [u64], d: usize, s: usize, k: usize) {
    if k > 6 {
        w.copy_within(s..s + k, d);
        return;
    }
    if k > 0 {
        w[d] = w[s];
    }
    if k > 1 {
        w[d + 1] = w[s + 1];
    }
    if k > 2 {
        w[d + 2] = w[s + 2];
    }
    if k > 3 {
        w[d + 3] = w[s + 3];
    }
    if k > 4 {
        w[d + 4] = w[s + 4];
    }
    if k > 5 {
        w[d + 5] = w[s + 5];
    }
}

/// zeroWords sets k words at d to 0, storing up to six one by one, as copyWords does.
#[inline(always)]
fn zeroWords(w: &mut [u64], d: usize, k: usize) {
    if k > 6 {
        w[d..d + k].fill(0);
        return;
    }
    if k > 0 {
        w[d] = 0;
    }
    if k > 1 {
        w[d + 1] = 0;
    }
    if k > 2 {
        w[d + 2] = 0;
    }
    if k > 3 {
        w[d + 3] = 0;
    }
    if k > 4 {
        w[d + 4] = 0;
    }
    if k > 5 {
        w[d + 5] = 0;
    }
}

/// arenaTakeZeroedWords is Go's arenaZeros.
#[inline(always)]
fn arenaTakeZeroedWords(a: &mut WordArena, k: usize) -> usize {
    let w = arenaTakeWords(a, k);
    zeroWords(a.w(), w, k);
    w
}

/// arenaCurrentMark is Go's arenaMark.
#[inline(always)]
fn arenaCurrentMark(a: &WordArena) -> usize {
    a.used
}
/// arenaReleaseToMark is Go's arenaRelease.
#[inline(always)]
fn arenaReleaseToMark(a: &mut WordArena, m: usize) {
    a.used = m;
}

/// arenaReleaseKeeping (Go's ret) gives back the words handed out since m, and returns x
/// in words of its own (x may be among those given back).
fn arenaReleaseKeeping(a: &mut WordArena, m: usize, x: MultiWordFloat) -> MultiWordFloat {
    arenaReleaseToMark(a, m);
    if x.wordCount == 0 {
        return x;
    }
    let w = arenaTakeWords(a, x.wordCount);
    let st = a.w();
    if w <= x.words || w >= x.words + x.wordCount {
        copyWords(st, w, x.words, x.wordCount); // w is at or below x.words: an ascending copy
    } else {
        st.copy_within(x.words..x.words + x.wordCount, w);
    }
    let mut r = x;
    r.words = w;
    r
}

/// copyIntoSlot (Go's mpKeep) copies x, of at most the slot's words, into slot.
#[inline(always)]
fn copyIntoSlot(st: &mut [u64], slot: usize, x: MultiWordFloat) -> MultiWordFloat {
    if x.wordCount == 0 {
        return x;
    }
    if slot != x.words {
        if slot < x.words || slot >= x.words + x.wordCount {
            copyWords(st, slot, x.words, x.wordCount);
        } else {
            st.copy_within(x.words..x.words + x.wordCount, slot);
        }
    }
    let mut r = x;
    r.words = slot;
    r
}

/// constantFloat copies the words of a constant table row into the store: the C passes
/// the row itself as an operand.
#[inline(always)]
fn constantFloat(a: &mut WordArena, row: &[u64], binaryExponent: i64) -> MultiWordFloat {
    let k = row.len();
    let w = arenaTakeWords(a, k);
    a.w()[w..w + k].copy_from_slice(row);
    MultiWordFloat {
        words: w,
        wordCount: k,
        binaryExponent,
        negative: false,
    }
}

/// normalizeIntoWords (Go's mpNormTo) sets m (n words), which must not overlap the
/// words at wi, to the first n words of the integer at wi (l words), and returns
/// (-1)^neg * that integer * 2^exp truncated to them.
fn normalizeIntoWords(
    st: &mut [u64],
    m: usize,
    n: usize,
    wi: usize,
    lIn: usize,
    exp: i64,
    neg: bool,
) -> MultiWordFloat {
    let mut l = lIn;
    while l > 0 && st[wi + l - 1] == 0 {
        l -= 1;
    }
    if l == 0 {
        return zeroFloat();
    }
    let lz = leadingZeros64(st[wi + l - 1]);
    if l >= n {
        let d = l - n;
        let s = wi + d;
        if lz == 0 {
            copyWords(st, m, s, n);
        } else {
            let mut lo: u64 = if d > 0 { st[wi + d - 1] } else { 0 };
            for i in 0..n {
                let hi = st[s + i];
                st[m + i] = (hi << lz) | (lo >> (64 - lz));
                lo = hi;
            }
        }
        return MultiWordFloat {
            words: m,
            wordCount: n,
            binaryExponent: exp + 64 * d as i64 - lz as i64,
            negative: neg,
        };
    }
    // Fewer words than n: the integer's words at the top, zeros below.
    let off = n - l; // j = i - off
    for i in (0..n).rev() {
        let mut hi: u64 = 0;
        let mut lo: u64 = 0;
        if i >= off {
            hi = st[wi + i - off];
        }
        if i > off {
            lo = st[wi + i - off - 1];
        }
        st[m + i] = hi << lz;
        if lz != 0 {
            st[m + i] |= lo >> (64 - lz);
        }
    }
    MultiWordFloat {
        words: m,
        wordCount: n,
        binaryExponent: exp - 64 * off as i64 - lz as i64,
        negative: neg,
    }
}

/// oneIntoWords sets m (n words) to 1 and returns it: normalizeIntoWords(m, n, {1}, 1,
/// 0, false), the C's way of making 1 in a slot.
#[inline(always)]
fn oneIntoWords(st: &mut [u64], m: usize, n: usize) -> MultiWordFloat {
    zeroWords(st, m, n - 1);
    st[m + n - 1] = 1 << 63;
    MultiWordFloat {
        words: m,
        wordCount: n,
        binaryExponent: 64 * (1 - n as i64) - 63,
        negative: false,
    }
}

/// normalizeInArena is Go's mpNorm.
#[inline(always)]
fn normalizeInArena(a: &mut WordArena, n: usize, x: MultiWordFloat) -> MultiWordFloat {
    let m = arenaTakeWords(a, n);
    normalizeIntoWords(
        a.w(),
        m,
        n,
        x.words,
        x.wordCount,
        x.binaryExponent,
        x.negative,
    )
}

/// floatFromWord is Go's mpWord.
fn floatFromWord(a: &mut WordArena, n: usize, w: u64) -> MultiWordFloat {
    if w == 0 {
        return zeroFloat();
    }
    let m = arenaTakeZeroedWords(a, n);
    let lz = leadingZeros64(w);
    a.w()[m + n - 1] = w << lz;
    MultiWordFloat {
        words: m,
        wordCount: n,
        binaryExponent: 64 * (1 - n as i64) - lz as i64,
        negative: false,
    }
}

/// floatFromUnsigned128 is Go's mpInt.
fn floatFromUnsigned128(a: &mut WordArena, n: usize, c: u128) -> MultiWordFloat {
    let mut hi = (c >> 64) as u64;
    let mut lo = c as u64;
    if hi == 0 {
        return floatFromWord(a, n, lo);
    }
    let m = arenaTakeZeroedWords(a, n);
    let lz = leadingZeros64(hi);
    if lz != 0 {
        hi = (hi << lz) | (lo >> (64 - lz));
        lo <<= lz;
    }
    let st = a.w();
    st[m + n - 1] = hi;
    if n >= 2 {
        st[m + n - 2] = lo;
    }
    MultiWordFloat {
        words: m,
        wordCount: n,
        binaryExponent: 64 * (2 - n as i64) - lz as i64,
        negative: false,
    }
}

/// negateFloat is Go's mpNeg.
#[inline(always)]
fn negateFloat(x: MultiWordFloat) -> MultiWordFloat {
    let mut r = x;
    r.negative = !x.negative;
    r
}

/// scaleByPowerOfTwo is Go's mpShift.
#[inline(always)]
fn scaleByPowerOfTwo(x: MultiWordFloat, k: i64) -> MultiWordFloat {
    let mut r = x;
    if x.wordCount != 0 {
        r.binaryExponent += k;
    }
    r
}

// MARK: - Three words

/// topThreeWordsOfProduct (Go's top3) sets z to the first 192 bits of w, the product of
/// two three-word numbers whose top bits are set, and returns how far it shifted them up.
#[inline(always)]
fn topThreeWordsOfProduct(z: &mut [u64; 3], w: &[u64; 6]) -> i64 {
    let s = (!w[5] >> 63) as u32;
    z[0] = (w[3] << s) | shr64(w[2], 64 - s); // Go's shift: 0 for 64
    z[1] = (w[4] << s) | shr64(w[3], 64 - s);
    z[2] = (w[5] << s) | shr64(w[4], 64 - s);
    s as i64
}

/// multiplyThreeWords is Go's mulWords3.
#[inline(always)]
fn multiplyThreeWords(w: &mut [u64; 6], x: &[u64; 3], y: &[u64; 3]) {
    let (mut h0, mut l0) = mul64(x[0], y[0]);
    let (mut h1, mut l1) = mul64(x[0], y[1]);
    let (mut h2, mut l2) = mul64(x[0], y[2]);
    let w0 = l0;
    let (mut w1, c) = add64(l1, h0, 0);
    let (mut w2, c) = add64(l2, h1, c);
    let mut w3 = h2.wrapping_add(c);

    (h0, l0) = mul64(x[1], y[0]);
    (h1, l1) = mul64(x[1], y[1]);
    (h2, l2) = mul64(x[1], y[2]);
    let mut c;
    (w1, c) = add64(w1, l0, 0);
    (w2, c) = add64(w2, l1, c);
    (w3, c) = add64(w3, l2, c);
    let mut w4 = c;
    (w2, c) = add64(w2, h0, 0);
    (w3, c) = add64(w3, h1, c);
    w4 = w4.wrapping_add(h2.wrapping_add(c));

    (h0, l0) = mul64(x[2], y[0]);
    (h1, l1) = mul64(x[2], y[1]);
    (h2, l2) = mul64(x[2], y[2]);
    (w2, c) = add64(w2, l0, 0);
    (w3, c) = add64(w3, l1, c);
    (w4, c) = add64(w4, l2, c);
    let mut w5 = c;
    (w3, c) = add64(w3, h0, 0);
    (w4, c) = add64(w4, h1, c);
    w5 = w5.wrapping_add(h2.wrapping_add(c));

    *w = [w0, w1, w2, w3, w4, w5];
}

/// squareThreeWords is Go's sqrWords3.
#[inline(always)]
fn squareThreeWords(w: &mut [u64; 6], x: &[u64; 3]) {
    let (h01, c1) = mul64(x[0], x[1]);
    let (h02, l02) = mul64(x[0], x[2]);
    let (h12, l12) = mul64(x[1], x[2]);
    let (c2, t) = add64(h01, l02, 0);
    let (c3, t) = add64(h02, l12, t);
    let c4 = h12.wrapping_add(t);

    let (h0, w0) = mul64(x[0], x[0]);
    let (h1, l1) = mul64(x[1], x[1]);
    let (h2, l2) = mul64(x[2], x[2]);
    let (w1, t) = add64(c1 << 1, h0, 0);
    let (w2, t) = add64((c2 << 1) | (c1 >> 63), l1, t);
    let (w3, t) = add64((c3 << 1) | (c2 >> 63), h1, t);
    let (w4, t) = add64((c4 << 1) | (c3 >> 63), l2, t);
    let w5 = (c4 >> 63).wrapping_add(h2).wrapping_add(t);

    *w = [w0, w1, w2, w3, w4, w5];
}

/// powerOfThreeWords (Go's powWords3) sets r to b^u for u >= 1, b the three-word number
/// b * 2^bexp with its top bit set, and returns r's exponent.
fn powerOfThreeWords(r: &mut [u64; 3], b: &[u64; 3], bexp: i64, u: u64) -> i64 {
    *r = *b;
    let mut exp = bexp;
    let mut w = [0u64; 6];
    let mut i = bitLength64(u) - 2;
    while i >= 0 {
        squareThreeWords(&mut w, r);
        exp = exp
            .wrapping_mul(2)
            .wrapping_add(3 * 64 - topThreeWordsOfProduct(r, &w));
        if ((u >> i) & 1) != 0 {
            multiplyThreeWords(&mut w, r, b);
            exp = exp.wrapping_add(bexp + 3 * 64 - topThreeWordsOfProduct(r, &w));
        }
        i -= 1;
    }
    exp
}

/// The three words of x (at most three) at the top of a three-word array, zeros below.
#[inline(always)]
fn threeWordsOf(st: &[u64], x: MultiWordFloat) -> [u64; 3] {
    let mut t = [0u64; 3];
    let o = 3 - x.wordCount;
    for i in 0..x.wordCount {
        t[o + i] = st[x.words + i];
    }
    t
}

// MARK: - Arithmetic

/// multiplyFloats is Go's mpMul.
fn multiplyFloats(
    a: &mut WordArena,
    n: usize,
    x: MultiWordFloat,
    y: MultiWordFloat,
) -> MultiWordFloat {
    if x.wordCount == 0 || y.wordCount == 0 {
        return zeroFloat();
    }
    let r = arenaTakeWords(a, n);
    if n == 3 && x.wordCount <= 3 && y.wordCount <= 3 {
        let st = a.w();
        let xs = threeWordsOf(st, x);
        let ys = threeWordsOf(st, y);
        let mut w = [0u64; 6];
        multiplyThreeWords(&mut w, &xs, &ys);
        let exp = x.binaryExponent
            + y.binaryExponent
            + 64 * (x.wordCount as i64 + y.wordCount as i64 - 3);
        let mut z = [0u64; 3];
        let s = topThreeWordsOfProduct(&mut z, &w);
        st[r] = z[0];
        st[r + 1] = z[1];
        st[r + 2] = z[2];
        return MultiWordFloat {
            words: r,
            wordCount: 3,
            binaryExponent: exp - s,
            negative: x.negative != y.negative,
        };
    }
    let m = arenaCurrentMark(a);
    let lw = x.wordCount + y.wordCount;
    let w = arenaTakeZeroedWords(a, lw);
    let st = a.w();
    for i in 0..x.wordCount {
        let xi = st[x.words + i];
        let mut c: u64 = 0;
        for j in 0..y.wordCount {
            let (hi, lo0) = mul64(xi, st[y.words + j]);
            let (s1, c1) = add64(lo0, st[w + i + j], 0);
            let (s2, c2) = add64(s1, c, 0);
            st[w + i + j] = s2;
            c = hi.wrapping_add(c1).wrapping_add(c2);
        }
        st[w + i + y.wordCount] = c;
    }
    let z = normalizeIntoWords(
        st,
        r,
        n,
        w,
        lw,
        x.binaryExponent + y.binaryExponent,
        x.negative != y.negative,
    );
    arenaReleaseToMark(a, m);
    z
}

/// multiplyFloatByWord is Go's mpMulWord.
fn multiplyFloatByWord(a: &mut WordArena, n: usize, x: MultiWordFloat, w: u64) -> MultiWordFloat {
    if x.wordCount == 0 || w == 0 {
        return zeroFloat();
    }
    let r = arenaTakeWords(a, n);
    let m = arenaCurrentMark(a);
    let p = arenaTakeWords(a, x.wordCount + 1);
    let st = a.w();
    let mut c: u64 = 0;
    for i in 0..x.wordCount {
        let (hi, lo) = mul64(st[x.words + i], w);
        let (s, sc) = add64(lo, c, 0);
        st[p + i] = s;
        c = hi.wrapping_add(sc);
    }
    st[p + x.wordCount] = c;
    let z = normalizeIntoWords(st, r, n, p, x.wordCount + 1, x.binaryExponent, x.negative);
    arenaReleaseToMark(a, m);
    z
}

/// divideBySmallWord (Go's divSmall) returns the quotient and remainder of hi*2^64 + lo
/// by d, for hi < d < 2^32.
#[inline(always)]
fn divideBySmallWord(hi: u64, lo: u64, d: u64) -> (u64, u64) {
    let mut t = (hi << 32) | (lo >> 32);
    let qh = t / d;
    let r = t % d;
    t = (r << 32) | (lo & 0xffff_ffff);
    ((qh << 32) | (t / d), t % d)
}

/// divideFloatByPowerOfTen is divideFloatByWord(a, n, x, 10^k), k from 0 to 19, with
/// reciprocal multiplies in place of the divides: the same quotient words.
fn divideFloatByPowerOfTen(
    a: &mut WordArena,
    n: usize,
    x: MultiWordFloat,
    k: i64,
) -> MultiWordFloat {
    if x.wordCount == 0 {
        return zeroFloat();
    }
    let r = arenaTakeWords(a, n);
    let m = arenaCurrentMark(a);
    let kw = n.saturating_sub(x.wordCount) + 1;
    let lq = x.wordCount + kw;
    let q = arenaTakeWords(a, lq);
    let st = a.w();
    let mut rem: u64 = 0;
    for i in (0..x.wordCount).rev() {
        (st[q + i + kw], rem) = udiv128_pow10(rem, st[x.words + i], k);
    }
    for i in (0..kw).rev() {
        (st[q + i], rem) = udiv128_pow10(rem, 0, k);
    }
    let z = normalizeIntoWords(
        st,
        r,
        n,
        q,
        lq,
        x.binaryExponent - 64 * kw as i64,
        x.negative,
    );
    arenaReleaseToMark(a, m);
    z
}

/// divideFloatByWord is Go's mpDivWord.
fn divideFloatByWord(a: &mut WordArena, n: usize, x: MultiWordFloat, w: u64) -> MultiWordFloat {
    if x.wordCount == 0 {
        return zeroFloat();
    }
    let r = arenaTakeWords(a, n);
    let m = arenaCurrentMark(a);
    let k = n.saturating_sub(x.wordCount) + 1;
    let lq = x.wordCount + k;
    let q = arenaTakeWords(a, lq);
    let st = a.w();
    let mut rem: u64 = 0;
    if w >> 32 == 0 {
        for i in (0..x.wordCount).rev() {
            (st[q + i + k], rem) = divideBySmallWord(rem, st[x.words + i], w);
        }
        for i in (0..k).rev() {
            (st[q + i], rem) = divideBySmallWord(rem, 0, w);
        }
    } else {
        for i in (0..x.wordCount).rev() {
            (st[q + i + k], rem) = divide128By64(rem, st[x.words + i], w);
        }
        for i in (0..k).rev() {
            (st[q + i], rem) = divide128By64(rem, 0, w);
        }
    }
    let z = normalizeIntoWords(
        st,
        r,
        n,
        q,
        lq,
        x.binaryExponent - 64 * k as i64,
        x.negative,
    );
    arenaReleaseToMark(a, m);
    z
}

/// shiftWordsLeft (Go's shlWords) sets r, which is zero and long enough, to w (l words) * 2^s.
fn shiftWordsLeft(st: &mut [u64], r: usize, w: usize, l: usize, s: i64) {
    let ws = (s / 64) as usize;
    let bs = (s % 64) as u32;
    for i in 0..l {
        let wi = st[w + i];
        st[r + i + ws] |= wi << bs;
        if bs != 0 {
            st[r + i + ws + 1] = wi >> (64 - bs);
        }
    }
}

/// cmpMagnitudes is Go's mpCmpAbs.
fn cmpMagnitudes(st: &[u64], x: MultiWordFloat, y: MultiWordFloat) -> i64 {
    if x.wordCount == 0 && y.wordCount == 0 {
        return 0;
    }
    if x.wordCount == 0 {
        return -1;
    }
    if y.wordCount == 0 {
        return 1;
    }
    if binaryExponentAbove(x) != binaryExponentAbove(y) {
        return if binaryExponentAbove(x) < binaryExponentAbove(y) {
            -1
        } else {
            1
        };
    }
    let mut i = x.wordCount;
    let mut j = y.wordCount;
    while i > 0 && j > 0 {
        let xw = st[x.words + i - 1];
        let yw = st[y.words + j - 1];
        if xw != yw {
            return if xw < yw { -1 } else { 1 };
        }
        i -= 1;
        j -= 1;
    }
    while i > 0 {
        if st[x.words + i - 1] != 0 {
            return 1;
        }
        i -= 1;
    }
    while j > 0 {
        if st[y.words + j - 1] != 0 {
            return -1;
        }
        j -= 1;
    }
    0
}

/// addFloats is Go's mpAdd.
fn addFloats(
    a: &mut WordArena,
    n: usize,
    xIn: MultiWordFloat,
    yIn: MultiWordFloat,
) -> MultiWordFloat {
    let mut x = xIn;
    let mut y = yIn;
    if x.wordCount == 0 {
        return normalizeInArena(a, n, y);
    }
    if y.wordCount == 0 {
        return normalizeInArena(a, n, x);
    }
    if binaryExponentAbove(x) < binaryExponentAbove(y) {
        core::mem::swap(&mut x, &mut y);
    }
    if binaryExponentAbove(x) - binaryExponentAbove(y) > 64 * n as i64 + 64 {
        return normalizeInArena(a, n, x);
    }
    let sub = x.negative != y.negative;
    if sub && cmpMagnitudes(a.w(), x, y) < 0 {
        core::mem::swap(&mut x, &mut y);
    }
    let r = arenaTakeWords(a, n);
    let m = arenaCurrentMark(a);
    let e = x.binaryExponent.min(y.binaryExponent);
    let sx = x.binaryExponent - e;
    let sy = y.binaryExponent - e;
    let l = (x.wordCount + (sx / 64) as usize).max(y.wordCount + (sy / 64) as usize) + 2;
    let p = arenaTakeZeroedWords(a, l);
    let st = a.w();
    shiftWordsLeft(st, p, x.words, x.wordCount, sx);
    let ws = (sy / 64) as usize;
    let bs = (sy % 64) as u32;
    let mut c: u64 = 0;
    let mut low: u64 = 0;
    let t = p + ws;
    for i in 0..y.wordCount {
        let w = st[y.words + i];
        let v = (w << bs) | low;
        low = 0;
        if bs != 0 {
            low = w >> (64 - bs);
        }
        let (s, sc) = if sub {
            sub64(st[t + i], v, c)
        } else {
            add64(st[t + i], v, c)
        };
        st[t + i] = s;
        c = sc;
    }
    let mut i = y.wordCount;
    while (c | low) != 0 {
        let (s, sc) = if sub {
            sub64(st[t + i], low, c)
        } else {
            add64(st[t + i], low, c)
        };
        st[t + i] = s;
        c = sc;
        low = 0;
        i += 1;
    }
    let z = normalizeIntoWords(st, r, n, p, l, e, x.negative);
    arenaReleaseToMark(a, m);
    z
}

/// subtractFloats is Go's mpSub.
#[inline(always)]
fn subtractFloats(
    a: &mut WordArena,
    n: usize,
    x: MultiWordFloat,
    y: MultiWordFloat,
) -> MultiWordFloat {
    addFloats(a, n, x, negateFloat(y))
}

/// wordReciprocal (Go's reciprocal) returns floor((2^128-1)/d) - 2^64 for d with its top bit set.
#[inline(always)]
fn wordReciprocal(d: u64) -> u64 {
    // As C: without the 128/64 divide, by Moller and Granlund's table seed and Newton steps.
    vReciprocal_64_64_mgNewton(d)
}

/// divideByReciprocal (Go's divRecip) returns the quotient and remainder of hi*2^64 + lo
/// by d, whose top bit is set and whose reciprocal is inv, for hi < d.
#[inline(always)]
fn divideByReciprocal(hi: u64, lo: u64, d: u64, inv: u64) -> (u64, u64) {
    let (mut q, q0) = mul64(inv, hi);
    let (q0, c) = add64(q0, lo, 0);
    q = add64(q, hi, c).0;
    q = q.wrapping_add(1);
    let mut r = lo.wrapping_sub(q.wrapping_mul(d));
    if r > q0 {
        q = q.wrapping_sub(1);
        r = r.wrapping_add(d);
    }
    if r >= d {
        q = q.wrapping_add(1);
        r = r.wrapping_sub(d);
    }
    (q, r)
}

/// divideWords (Go's divWords) sets q (lq words) to the quotient of the integer u (lu
/// words) by v (nv words), whose top bit is set. The top word of u is zero, lq = lu -
/// nv, and u is overwritten. q, u and v are slices of their own (store or local).
fn divideWords(q: &mut [u64], lq: usize, u: &mut [u64], v: &[u64], nv: usize) {
    let inv = wordReciprocal(v[nv - 1]);
    if nv == 1 {
        let mut r: u64 = 0;
        for i in (0..lq).rev() {
            (q[i], r) = divideByReciprocal(r, u[i], v[0], inv);
        }
        return;
    }
    let vn1 = v[nv - 1];
    let vn2 = v[nv - 2];
    for j in (0..lq).rev() {
        let mut qhat = !0u64;
        let ujn = u[j + nv];
        if ujn < vn1 {
            let mut rhat: u64;
            (qhat, rhat) = divideByReciprocal(ujn, u[j + nv - 1], vn1, inv);
            loop {
                let (hi, lo) = mul64(qhat, vn2);
                if hi < rhat || (hi == rhat && lo <= u[j + nv - 2]) {
                    break;
                }
                qhat = qhat.wrapping_sub(1);
                rhat = rhat.wrapping_add(vn1);
                if rhat < vn1 {
                    break;
                }
            }
        }
        let mut borrow: u64 = 0;
        let mut carry: u64 = 0;
        for i in 0..nv {
            let (hi, lo0) = mul64(qhat, v[i]);
            let (s, sc) = add64(lo0, carry, 0);
            carry = hi.wrapping_add(sc);
            let (d, dc) = sub64(u[j + i], s, borrow);
            u[j + i] = d;
            borrow = dc;
        }
        let (d, dc) = sub64(u[j + nv], carry, borrow);
        u[j + nv] = d;
        borrow = dc;
        if borrow != 0 {
            qhat = qhat.wrapping_sub(1);
            let mut c: u64 = 0;
            for i in 0..nv {
                let (s, sc) = add64(u[j + i], v[i], c);
                u[j + i] = s;
                c = sc;
            }
            u[j + nv] = u[j + nv].wrapping_add(c);
        }
        q[j] = qhat;
    }
}

/// divideFloats is Go's mpDiv.
fn divideFloats(
    a: &mut WordArena,
    n: usize,
    x: MultiWordFloat,
    y: MultiWordFloat,
) -> MultiWordFloat {
    if x.wordCount == 0 {
        return zeroFloat();
    }
    let r = arenaTakeWords(a, n);
    let m = arenaCurrentMark(a);
    let k = (n + 1 + y.wordCount).saturating_sub(x.wordCount);
    let lu = k + x.wordCount + 1;
    let u = arenaTakeZeroedWords(a, lu);
    let lq = lu - y.wordCount;
    let q = arenaTakeWords(a, lq);
    let st = a.w();
    copyWords(st, u + k, x.words, x.wordCount);
    // y's words were handed out before u's, and q's follow u's: split the store there.
    demand("", y.words + y.wordCount <= u && q == u + lu);
    let (below, above) = st.split_at_mut(u);
    let (uWords, qWords) = above.split_at_mut(lu);
    divideWords(
        &mut qWords[..lq],
        lq,
        uWords,
        &below[y.words..y.words + y.wordCount],
        y.wordCount,
    );
    let z = normalizeIntoWords(
        st,
        r,
        n,
        q,
        lq,
        x.binaryExponent - 64 * k as i64 - y.binaryExponent,
        x.negative != y.negative,
    );
    arenaReleaseToMark(a, m);
    z
}

/// shiftWordStringLeft sets shifted to words shifted left by shift bits (shift < 64), both of
/// the same length, and returns the bits shifted out of the top word. The bits from the
/// word below come from a shift by 64 - shift done in two steps, which gives 0 for shift
/// 0; the slices keep the loop free of bounds checks.
#[inline(always)]
fn shiftWordStringLeft(shifted: &mut [u64], words: &[u64], shift: u32) -> u64 {
    let mut below: u64 = 0;
    for (s, &w) in shifted.iter_mut().zip(words) {
        *s = (w << shift) | ((below >> 1) >> (63 - shift));
        below = w;
    }
    (below >> 1) >> (63 - shift)
}

/// The most words divideWordStrings takes in its dividend or its divisor.
pub(crate) const WORD_STRING_MAX_WORDS: usize = 24;

/// divideWordStrings sets quotient to floor(dividend / divisor), where both are
/// unsigned integers stored as words, least significant first, and returns whether the
/// remainder is nonzero. divisor's top word is not zero, divisorCount <= dividendCount
/// <= WORD_STRING_MAX_WORDS, and quotient has room for dividendCount - divisorCount + 2
/// words, the top ones zero.
pub(crate) fn divideWordStrings(
    quotient: &mut [u64],
    dividend: &[u64],
    dividendCount: usize,
    divisor: &[u64],
    divisorCount: usize,
) -> bool {
    if divisorCount == 1 {
        // One word: the reciprocal division (divideByReciprocal) on the divisor shifted
        // up to set its top bit, and the dividend shifted with it.
        let shift = leadingZeros64(divisor[0]);
        let normalized = divisor[0] << shift;
        let inverse = wordReciprocal(normalized);
        let mut remainder: u64 = if shift == 0 {
            0
        } else {
            dividend[dividendCount - 1] >> (64 - shift)
        };
        for i in (0..dividendCount).rev() {
            let below: u64 = if i > 0 { dividend[i - 1] } else { 0 };
            let word = if shift == 0 {
                dividend[i]
            } else {
                (dividend[i] << shift) | (below >> (64 - shift))
            };
            (quotient[i], remainder) = divideByReciprocal(remainder, word, normalized, inverse);
        }
        quotient[dividendCount] = 0;
        return remainder != 0;
    }
    // Knuth's algorithm D (divideWords) on the operands shifted so that the divisor's top
    // bit is set, with a zero word on top of the dividend.
    let mut shiftedDivisor = [0u64; WORD_STRING_MAX_WORDS];
    let mut shiftedDividend = [0u64; WORD_STRING_MAX_WORDS + 2];
    let shift = leadingZeros64(divisor[divisorCount - 1]);
    shiftWordStringLeft(
        &mut shiftedDivisor[..divisorCount],
        &divisor[..divisorCount],
        shift,
    );
    shiftedDividend[dividendCount] = shiftWordStringLeft(
        &mut shiftedDividend[..dividendCount],
        &dividend[..dividendCount],
        shift,
    );
    let dividendWords = dividendCount + 2;
    divideWords(
        quotient,
        dividendWords - divisorCount,
        &mut shiftedDividend,
        &shiftedDivisor,
        divisorCount,
    );
    shiftedDividend[..divisorCount].iter().any(|&w| w != 0)
}

// MARK: - 128-bit integers

/// powerOfTen128 (Go's pow10U) returns 10^k, for k in [0, 38].
#[inline(always)]
pub(crate) fn powerOfTen128(k: i64) -> u128 {
    ((p10hi(k) as u128) << 64) | p10lo(k) as u128
}

/// isOneUnsigned128 is Go's isOneU.
#[inline(always)]
fn isOneUnsigned128(a: u128) -> bool {
    a == 1
}

/// multiplyUnsigned128 (Go's mulU) returns a * b and whether it fits in 128 bits (when
/// it does not, the product is not used).
#[inline(always)]
fn multiplyUnsigned128(a: u128, b: u128) -> (u128, bool) {
    let (p, overflow) = a.overflowing_mul(b);
    (p, !overflow)
}

/// divideUnsigned128ByWord (Go's divWordU) returns the quotient and remainder of a by d.
#[inline(always)]
fn divideUnsigned128ByWord(a: u128, d: u64) -> (u128, u64) {
    let ahi = (a >> 64) as u64;
    let hi = ahi / d;
    let (lo, r) = divide128By64(ahi % d, a as u64, d);
    (((hi as u128) << 64) | lo as u128, r)
}

/// bitLengthUnsigned128 is Go's lenU.
#[inline(always)]
fn bitLengthUnsigned128(a: u128) -> i64 {
    128 - a.leading_zeros() as i64
}

/// decimalDigitCount128 (Go's digitsU) returns the number of decimal digits of a, and 0 for zero.
fn decimalDigitCount128(a: u128) -> i64 {
    let mut d = (bitLengthUnsigned128(a) * 1233) >> 12;
    if d < 39 && a >= powerOfTen128(d) {
        d += 1;
    }
    d
}

/// stripTrailingZeros128 (Go's stripU) returns a nonzero a without its trailing decimal
/// zeros, and how many there were.
fn stripTrailingZeros128(aIn: u128) -> (u128, i64) {
    let mut a = aIn;
    let mut n = 0;
    while (a as u64 & 1) == 0 {
        let (q, r) = divideUnsigned128ByWord(a, 10);
        if r != 0 {
            break;
        }
        a = q;
        n += 1;
    }
    (a, n)
}

/// powerUnsigned128 (Go's powU) returns a^n and whether it fits in 128 bits.
fn powerUnsigned128(a: u128, n: u64) -> (u128, bool) {
    let l = bitLengthUnsigned128(a) as u64;
    if l > 1 && (n >= 128 || (l - 1).wrapping_mul(n) >= 128) {
        return (0, false);
    }
    let mut r: u128 = 1;
    let mut i = bitLength64(n) - 1;
    while i >= 0 {
        let mut fits: bool;
        (r, fits) = multiplyUnsigned128(r, r);
        if !fits {
            return (r, false);
        }
        if ((n >> i) & 1) != 0 {
            (r, fits) = multiplyUnsigned128(r, a);
            if !fits {
                return (r, false);
            }
        }
        i -= 1;
    }
    (r, true)
}

// MARK: - Decimals

/// The kind of an UnpackedDecimal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum UnpackedKind {
    Finite,
    Infinity,
    NaN,
}

/// An unpacked decimal (Go's dec): a finite one is (-1)^negative * coefficient * 10^exponent.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UnpackedDecimal {
    pub(crate) kind: UnpackedKind,
    pub(crate) negative: bool,
    pub(crate) coefficient: u128,
    pub(crate) exponent: i64,
}

#[inline(always)]
const fn unpacked(
    kind: UnpackedKind,
    negative: bool,
    coefficient: u128,
    exponent: i64,
) -> UnpackedDecimal {
    UnpackedDecimal {
        kind,
        negative,
        coefficient,
        exponent,
    }
}

/// A value to be rounded (Go's result): for a finite one, (-1)^negative * (coefficient +
/// f) * 10^exponent, with f zero unless sticky is set, and then strictly between 0 and 1.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UnroundedResult {
    pub(crate) value: UnpackedDecimal,
    pub(crate) sticky: bool,
}

/// farExp is an exponent beyond every format's range in either direction.
const FAR_EXPONENT: i64 = 1 << 24;

/// clampExponent is Go's clampExp.
#[inline(always)]
fn clampExponent(e: i64) -> i64 {
    e.clamp(-FAR_EXPONENT, FAR_EXPONENT)
}

/// multiplyExponent (Go's mulExp) returns e * n, limited to +-2*farExp.
fn multiplyExponent(e: i64, n: i64) -> i64 {
    if e == 0 || n == 0 {
        return 0;
    }
    if n > FAR_EXPONENT || n < -FAR_EXPONENT {
        if (e < 0) != (n < 0) {
            return -2 * FAR_EXPONENT;
        }
        return 2 * FAR_EXPONENT;
    }
    e.wrapping_mul(n)
}

const DECIMAL128_DIGITS: i64 = 34; // decimal128's digits

/// nanResult is Go's resNaN.
fn nanResult() -> UnroundedResult {
    UnroundedResult {
        value: unpacked(UnpackedKind::NaN, false, 0, 0),
        sticky: false,
    }
}
/// infinityResult is Go's resInf.
fn infinityResult(neg: bool) -> UnroundedResult {
    UnroundedResult {
        value: unpacked(UnpackedKind::Infinity, neg, 0, 0),
        sticky: false,
    }
}
/// zeroResult is Go's resZero.
fn zeroResult(neg: bool, e: i64) -> UnroundedResult {
    UnroundedResult {
        value: unpacked(UnpackedKind::Finite, neg, 0, clampExponent(e)),
        sticky: false,
    }
}
/// oneResult is Go's resOne.
fn oneResult() -> UnroundedResult {
    UnroundedResult {
        value: unpacked(UnpackedKind::Finite, false, 1, 0),
        sticky: false,
    }
}

/// exactResult (Go's exact) returns the result for the exact value (-1)^neg * c * 10^e,
/// written with the exponent nearest to pref that the precision allows.
fn exactResult(neg: bool, cIn: u128, eIn: i64, pref: i64) -> UnroundedResult {
    let mut c = cIn;
    let mut e = eIn;
    if c == 0 {
        return zeroResult(neg, pref);
    }
    let k = (e - pref).min(DECIMAL128_DIGITS - decimalDigitCount128(c));
    if k > 0 {
        c = multiplyUnsigned128(c, powerOfTen128(k)).0;
        e -= k;
    }
    UnroundedResult {
        value: unpacked(UnpackedKind::Finite, neg, c, clampExponent(e)),
        sticky: false,
    }
}

/// stripOperandTrailingZeros (Go's strip) returns x, finite and not zero, with no
/// trailing zeros: its coefficient and exponent.
fn stripOperandTrailingZeros(x: UnpackedDecimal) -> (u128, i64) {
    let (c, n) = stripTrailingZeros128(x.coefficient);
    (c, x.exponent + n)
}

/// isExactlyOne is Go's isOne.
#[inline(always)]
fn isExactlyOne(c: u128, e: i64) -> bool {
    isOneUnsigned128(c) && e == 0
}
/// isBelowOne is Go's belowOne.
#[inline(always)]
fn isBelowOne(c: u128, e: i64) -> bool {
    decimalDigitCount128(c) + e <= 0
}
/// isZeroOperand is Go's decIsZero.
#[inline(always)]
fn isZeroOperand(x: UnpackedDecimal) -> bool {
    x.kind == UnpackedKind::Finite && x.coefficient == 0
}

/// exactPower (Go's powExact) returns (c * 10^e)^n as N * 10^exp when that is a decimal
/// of at most 38 digits; c has no trailing zeros and n is not 0. None otherwise.
fn exactPower(cIn: u128, e: i64, n: i64) -> Option<(u128, i64)> {
    let mut c = cIn;
    let mut exp = multiplyExponent(e, n);
    if isOneUnsigned128(c) {
        return Some((c, exp));
    }
    if !(-127..=127).contains(&n) {
        return None;
    }
    if n > 0 {
        let (bigN, ok) = powerUnsigned128(c, n as u64);
        return if ok { Some((bigN, exp)) } else { None };
    }
    let m = -n;
    if (c & c.wrapping_sub(1)) == 0 {
        // 1/2^a = 5^a / 10^a
        let a = (bitLengthUnsigned128(c) - 1) * m;
        if a > 55 {
            return None;
        }
        let (bigN, ok) = powerUnsigned128(5, a as u64);
        exp -= a;
        return if ok { Some((bigN, exp)) } else { None };
    }
    // 1/5^b = 2^b / 10^b
    let mut b: i64 = 0;
    loop {
        let (q, r) = divideUnsigned128ByWord(c, 5);
        if r != 0 {
            break;
        }
        c = q;
        b += 1;
    }
    if !isOneUnsigned128(c) || b * m > 127 {
        return None;
    }
    b *= m;
    exp -= b;
    Some((1u128 << b, exp))
}

/// onePlusOperand (Go's onePlus) returns 1 + x as c * 10^e with c below 10^38 and no
/// trailing zeros, if it can be written so (ok); it returns x stripped when it cannot.
/// x is finite, not zero and above -1.
fn onePlusOperand(x: UnpackedDecimal) -> (u128, i64, bool) {
    let (c, e) = stripOperandTrailingZeros(x);
    if e >= 0 {
        if x.negative || e > 37 {
            return (c, e, false);
        }
        let (v0, fits) = multiplyUnsigned128(c, powerOfTen128(e));
        if !fits || v0 >= powerOfTen128(38) {
            return (c, e, false);
        }
        let (v, n) = stripTrailingZeros128(v0 + 1);
        return (v, n, v < powerOfTen128(38));
    }
    if -e > 37 {
        return (c, e, false);
    }
    let one = powerOfTen128(-e);
    let (s, n) = stripTrailingZeros128(if x.negative { one - c } else { one + c });
    (s, e + n, true)
}

// MARK: - Constants

const LN2_BINARY_EXPONENT: i64 = -576;
const LN10_BINARY_EXPONENT: i64 = -574;
const LOG_CONSTANT_WORDS: usize = 9;
const MAX_POWER_OF_TEN_RECIPROCAL: i64 = 38;

/// powerOfTenReciprocal returns the first 192 bits of 10^-k, for k in [1, 38].
#[inline(always)]
fn powerOfTenReciprocal(a: &mut WordArena, k: i64) -> MultiWordFloat {
    constantFloat(
        a,
        &MP_POWER_OF_TEN_RECIPROCALS[(k - 1) as usize],
        -(bitLengthUnsigned128(powerOfTen128(k)) + 191),
    )
}

// MARK: - Powers of ten

/// powerOfTenFloat is Go's mpPow10.
fn powerOfTenFloat(a: &mut WordArena, n: usize, e: i64) -> MultiWordFloat {
    let u = e.unsigned_abs();
    let m0 = arenaCurrentMark(a);
    if u < 20 {
        if e < 0 {
            let one = floatFromWord(a, n, 1);
            let q = divideFloatByPowerOfTen(a, n, one, u as i64);
            return arenaReleaseKeeping(a, m0, q);
        }
        return floatFromWord(a, n, p10lo(u as i64));
    }
    let slot = arenaTakeWords(a, n + 1);
    let mut r = oneIntoWords(a.w(), slot, n + 1);
    let p = floatFromWord(a, n + 1, 10);
    let mut i = bitLength64(u) - 1;
    while i >= 0 {
        let m = arenaCurrentMark(a);
        let mut t = multiplyFloats(a, n + 1, r, r);
        if ((u >> i) & 1) != 0 {
            t = multiplyFloats(a, n + 1, t, p);
        }
        r = copyIntoSlot(a.w(), slot, t);
        arenaReleaseToMark(a, m);
        i -= 1;
    }
    if e < 0 {
        let one = floatFromWord(a, n + 1, 1);
        let q = divideFloats(a, n, one, r);
        return arenaReleaseKeeping(a, m0, q);
    }
    let mut normalized = r;
    normalized.negative = false;
    let z = normalizeInArena(a, n, normalized);
    arenaReleaseKeeping(a, m0, z)
}

const MAX_EXACT_POWER_OF_TEN: i64 = 76;

/// exactPowerOfTenFloat is Go's mpPow10Exact.
fn exactPowerOfTenFloat(a: &mut WordArena, k: i64) -> MultiWordFloat {
    if k <= 38 {
        let p = powerOfTen128(k);
        if (p >> 64) == 0 {
            return floatFromWord(a, 1, p as u64);
        }
        return floatFromUnsigned128(a, 2, p);
    }
    let x = powerOfTen128(38);
    let y = powerOfTen128(k - 38);
    let (xlo, xhi, ylo, yhi) = (x as u64, (x >> 64) as u64, y as u64, (y >> 64) as u64);
    let (p0hi, w0) = mul64(xlo, ylo);
    let mut w1 = p0hi;
    let (mut hi, mut lo) = mul64(xhi, ylo);
    let mut c;
    (w1, c) = add64(w1, lo, 0);
    let mut w2 = hi.wrapping_add(c);
    (hi, lo) = mul64(xlo, yhi);
    (w1, c) = add64(w1, lo, 0);
    (w2, c) = add64(w2, hi, c);
    let mut w3 = c;
    (hi, lo) = mul64(xhi, yhi);
    (w2, c) = add64(w2, lo, 0);
    w3 = w3.wrapping_add(hi.wrapping_add(c));
    let w = [w0, w1, w2, w3];
    let mut l = 4;
    while w[l - 1] == 0 {
        l -= 1;
    }
    // The words in the store, then normalized in place (normalizeIntoWords reads each
    // word before it writes it when l = n and the words are the same).
    let t = arenaTakeWords(a, l);
    let st = a.w();
    st[t..t + l].copy_from_slice(&w[..l]);
    let lz = leadingZeros64(w[l - 1]);
    if lz != 0 {
        for i in (0..l).rev() {
            let below = if i > 0 { w[i - 1] } else { 0 };
            st[t + i] = (w[i] << lz) | (below >> (64 - lz));
        }
    }
    MultiWordFloat {
        words: t,
        wordCount: l,
        binaryExponent: -(lz as i64),
        negative: false,
    }
}

/// floatFromDecimal (Go's mpDec) returns (-1)^neg * c * 10^e to within four units in
/// the last of n words.
fn floatFromDecimal(a: &mut WordArena, n: usize, neg: bool, c: u128, e: i64) -> MultiWordFloat {
    if e < 0 && -e <= MAX_POWER_OF_TEN_RECIPROCAL && n == 3 {
        // The C puts c in a store of its own; here it takes three words of the arena,
        // which the caller's release gives back.
        let cf = floatFromUnsigned128(a, n, c);
        let rp = powerOfTenReciprocal(a, -e);
        let mut v = multiplyFloats(a, n, cf, rp);
        v.negative = neg;
        return v;
    }
    let m = arenaCurrentMark(a);
    let mut v = floatFromUnsigned128(a, n, c);
    if e > 0 && e < 20 {
        v = multiplyFloatByWord(a, n, v, p10lo(e));
    } else if e < 0 && -e < 20 {
        v = divideFloatByPowerOfTen(a, n, v, -e);
    } else if e > 0 && e <= MAX_EXACT_POWER_OF_TEN {
        let p = exactPowerOfTenFloat(a, e);
        v = multiplyFloats(a, n, v, p);
    } else if e < 0 && -e <= MAX_EXACT_POWER_OF_TEN {
        let p = exactPowerOfTenFloat(a, -e);
        v = divideFloats(a, n, v, p);
    } else if e != 0 {
        let p = powerOfTenFloat(a, n, e);
        v = multiplyFloats(a, n, v, p);
    }
    v.negative = neg;
    arenaReleaseKeeping(a, m, v)
}

/// scaleByPowerOfTen (Go's mpScale10) returns v * 10^-q to within four units in the
/// last of n words.
fn scaleByPowerOfTen(a: &mut WordArena, n: usize, v: MultiWordFloat, q: i64) -> MultiWordFloat {
    if q == 0 {
        return normalizeInArena(a, n, v);
    }
    if q > 0 && q <= MAX_POWER_OF_TEN_RECIPROCAL && n == 3 {
        let rp = powerOfTenReciprocal(a, q);
        return multiplyFloats(a, n, v, rp);
    }
    if (-MAX_EXACT_POWER_OF_TEN..=MAX_EXACT_POWER_OF_TEN).contains(&q) {
        // The C puts the exact power in a store of its own; here it takes words of the
        // arena, which the caller's release gives back.
        if q < 0 {
            let p = exactPowerOfTenFloat(a, -q);
            return multiplyFloats(a, n, v, p);
        }
        let p = exactPowerOfTenFloat(a, q);
        return divideFloats(a, n, v, p);
    }
    let m = arenaCurrentMark(a);
    let p = powerOfTenFloat(a, n, -q);
    let z = multiplyFloats(a, n, v, p);
    arenaReleaseKeeping(a, m, z)
}

// MARK: - Powers, logarithms, the exponential

/// The outcomes of an evaluation (Go's ev* constants).
#[derive(Clone, Copy, PartialEq, Eq)]
enum EvaluationOutcome {
    Value,
    JustAbove,
    JustBelow,
    Overflow,
    Underflow,
}

const MAX_POWER_BY_SQUARING: i64 = 1 << 20;

/// integerPower (Go's mpPowInt) returns b^k for a positive b and |k| <= 2^20, by
/// repeated squaring.
fn integerPower(
    a: &mut WordArena,
    n: usize,
    b: MultiWordFloat,
    k: i64,
    ev: &mut EvaluationOutcome,
) -> MultiWordFloat {
    let u = k.unsigned_abs();
    let mut huge = false;
    let mut tiny = false;
    let t = binaryExponentAbove(b);
    if t > 1 {
        huge = u.wrapping_mul((t - 1) as u64) > (1 << 24);
    } else if t < 0 {
        tiny = u.wrapping_mul((-t) as u64) > (1 << 24);
    }
    if (huge && k > 0) || (tiny && k < 0) {
        *ev = EvaluationOutcome::Overflow;
        return zeroFloat();
    }
    if huge || tiny {
        *ev = EvaluationOutcome::Underflow;
        return zeroFloat();
    }
    *ev = EvaluationOutcome::Value;
    let m0 = arenaCurrentMark(a);
    let slot = arenaTakeWords(a, n);
    if u == 0 {
        return oneIntoWords(a.w(), slot, n);
    }
    let mut r: MultiWordFloat;
    if n == 3 && b.wordCount == 3 {
        let st = a.w();
        let bw = [st[b.words], st[b.words + 1], st[b.words + 2]];
        let mut rw = [0u64; 3];
        let exp = powerOfThreeWords(&mut rw, &bw, b.binaryExponent, u);
        st[slot..slot + 3].copy_from_slice(&rw);
        r = MultiWordFloat {
            words: slot,
            wordCount: 3,
            binaryExponent: exp,
            negative: false,
        };
    } else {
        r = normalizeIntoWords(
            a.w(),
            slot,
            n,
            b.words,
            b.wordCount,
            b.binaryExponent,
            b.negative,
        );
        let mut i = bitLength64(u) - 2;
        while i >= 0 && !a.overflowed {
            let m = arenaCurrentMark(a);
            let mut tt = multiplyFloats(a, n, r, r);
            if ((u >> i) & 1) != 0 {
                tt = multiplyFloats(a, n, tt, b);
            }
            r = copyIntoSlot(a.w(), slot, tt);
            arenaReleaseToMark(a, m);
            i -= 1;
        }
    }
    if k < 0 {
        let one = floatFromWord(a, n, 1);
        r = divideFloats(a, n, one, r);
    }
    arenaReleaseKeeping(a, m0, r)
}

/// seriesTermWords is Go's termWords.
#[inline(always)]
fn seriesTermWords(n: usize, top: i64) -> usize {
    ((64 * n as i64 + top + 8 + bitLength64(n as u64) + 63) / 64).clamp(1, n as i64) as usize
}

/// truncateToTopWords (Go's mpTop) returns x truncated to its first k words, if it has more.
#[inline(always)]
fn truncateToTopWords(x: MultiWordFloat, k: usize) -> MultiWordFloat {
    let mut r = x;
    if x.wordCount > k {
        let d = x.wordCount - k;
        r.words = x.words + d;
        r.wordCount = k;
        r.binaryExponent += 64 * d as i64;
    }
    r
}

/// multiplyFloatByInteger is Go's mpMulInt.
#[inline(always)]
fn multiplyFloatByInteger(
    a: &mut WordArena,
    n: usize,
    x: MultiWordFloat,
    k: i64,
) -> MultiWordFloat {
    if k < 0 {
        return negateFloat(multiplyFloatByWord(a, n, x, k.unsigned_abs()));
    }
    multiplyFloatByWord(a, n, x, k as u64)
}

/// twiceAtanh (Go's mpAtanh2) returns 2 atanh(z) = ln((1+z)/(1-z)), for |z| <= 1/2.
fn twiceAtanh(a: &mut WordArena, n: usize, z: MultiWordFloat) -> MultiWordFloat {
    if z.wordCount == 0 {
        return zeroFloat();
    }
    let m0 = arenaCurrentMark(a);
    let w = multiplyFloats(a, n, z, z);
    let sumSlot = arenaTakeWords(a, n);
    let pSlot = arenaTakeWords(a, n);
    let mut sum = oneIntoWords(a.w(), sumSlot, n);
    let mut p = copyIntoSlot(a.w(), pSlot, sum);
    let mut k: u64 = 3;
    while !a.overflowed {
        let m = arenaCurrentMark(a);
        let nk = seriesTermWords(n, binaryExponentAbove(p) + binaryExponentAbove(w));
        let pw = multiplyFloats(a, nk, truncateToTopWords(p, nk), truncateToTopWords(w, nk));
        p = copyIntoSlot(a.w(), pSlot, pw);
        if p.wordCount == 0 || binaryExponentAbove(p) < -(64 * n as i64 + 2) {
            break;
        }
        let term = divideFloatByWord(a, nk, p, k);
        let s = addFloats(a, n, sum, term);
        sum = copyIntoSlot(a.w(), sumSlot, s);
        arenaReleaseToMark(a, m);
        k += 2;
    }
    let zs = multiplyFloats(a, n, z, sum);
    arenaReleaseKeeping(a, m0, scaleByPowerOfTwo(zs, 1))
}

/// ln2BySeries is Go's mpLn2Series.
fn ln2BySeries(a: &mut WordArena, n: usize) -> MultiWordFloat {
    let m = arenaCurrentMark(a);
    let one = floatFromWord(a, n, 1);
    let third = divideFloatByWord(a, n, one, 3);
    let r = twiceAtanh(a, n, third);
    arenaReleaseKeeping(a, m, r)
}

/// ln2Float is Go's mpLn2.
fn ln2Float(a: &mut WordArena, n: usize) -> MultiWordFloat {
    if n <= LOG_CONSTANT_WORDS {
        let d = LOG_CONSTANT_WORDS - n;
        return constantFloat(a, &MP_LN2_WORDS[d..], LN2_BINARY_EXPONENT + 64 * d as i64);
    }
    ln2BySeries(a, n)
}

/// ln10Float is Go's mpLn10.
fn ln10Float(a: &mut WordArena, n: usize) -> MultiWordFloat {
    if n <= LOG_CONSTANT_WORDS {
        let d = LOG_CONSTANT_WORDS - n;
        return constantFloat(a, &MP_LN10_WORDS[d..], LN10_BINARY_EXPONENT + 64 * d as i64);
    }
    let m = arenaCurrentMark(a);
    let ln2 = ln2BySeries(a, n);
    let threeLn2 = multiplyFloatByWord(a, n, ln2, 3);
    let one = floatFromWord(a, n, 1);
    let ninth = divideFloatByWord(a, n, one, 9);
    let atanh = twiceAtanh(a, n, ninth);
    let r = addFloats(a, n, threeLn2, atanh);
    arenaReleaseKeeping(a, m, r)
}

/// multiplyWordsTo128 is Go's mulWordU.
#[inline(always)]
fn multiplyWordsTo128(a: u64, b: u64) -> u128 {
    (a as u128) * (b as u128)
}

/// The top word of c normalized (its top bit set): floatFromUnsigned128(1, c)'s word.
#[inline(always)]
fn topWordOf(c: u128) -> u64 {
    if c == 0 {
        return 0;
    }
    let lz = c.leading_zeros();
    ((c << lz) >> 64) as u64
}

/// naturalLog (Go's mpLn) returns ln(c * 10^e), for 0 < c < 10^38. The value must not be 1.
fn naturalLog(a: &mut WordArena, n: usize, c: u128, e: i64) -> MultiWordFloat {
    let mut d = decimalDigitCount128(c) - 1;
    let mut p = powerOfTen128(d);
    if c >= p.wrapping_add(p).wrapping_add(p) {
        d += 1;
    }
    p = powerOfTen128(d);
    let mut b = bitLengthUnsigned128(c) - bitLengthUnsigned128(p);
    let m0 = arenaCurrentMark(a);
    // The C takes these words from one-word floats in the arena.
    let tc = topWordOf(c);
    let tp = topWordOf(p);
    if multiplyWordsTo128(tc, 70) >= multiplyWordsTo128(tp, 99) {
        b += 1;
    } else if multiplyWordsTo128(tc, 99) < multiplyWordsTo128(tp, 70) {
        b -= 1;
    }
    let mut num = floatFromUnsigned128(a, n, c);
    let mut den = floatFromUnsigned128(a, n, p);
    if b < 0 {
        num = scaleByPowerOfTwo(num, -b);
    } else {
        den = scaleByPowerOfTwo(den, b);
    }
    let difference = subtractFloats(a, n, num, den);
    let total = addFloats(a, n, num, den);
    let z = divideFloats(a, n, difference, total);
    let mut v = twiceAtanh(a, n, z);
    if b != 0 {
        let ln2 = ln2Float(a, n);
        let term = multiplyFloatByInteger(a, n, ln2, b);
        v = addFloats(a, n, v, term);
    }
    if e + d != 0 {
        let ln10 = ln10Float(a, n);
        let term = multiplyFloatByInteger(a, n, ln10, e + d);
        v = addFloats(a, n, v, term);
    }
    arenaReleaseKeeping(a, m0, v)
}

/// naturalLogOnePlus (Go's mpLn1p) returns ln(1+x) for a finite x above -1 and not zero.
fn naturalLogOnePlus(a: &mut WordArena, n: usize, x: UnpackedDecimal) -> MultiWordFloat {
    let (bc, be, bok) = onePlusOperand(x);
    if bok {
        return naturalLog(a, n, bc, be);
    }
    let m = arenaCurrentMark(a);
    let (c, e) = stripOperandTrailingZeros(x);
    let xf = floatFromDecimal(a, n, x.negative, c, e);
    let two = floatFromWord(a, n, 2);
    if e < 0 {
        let denominator = addFloats(a, n, two, xf);
        let z = divideFloats(a, n, xf, denominator);
        let r = twiceAtanh(a, n, z);
        return arenaReleaseKeeping(a, m, r);
    }
    let one = floatFromWord(a, n, 1);
    let inv = divideFloats(a, n, one, xf);
    let lnx = naturalLog(a, n, c, e);
    let denominator = addFloats(a, n, two, inv);
    let z = divideFloats(a, n, inv, denominator);
    let atanh = twiceAtanh(a, n, z);
    let r = addFloats(a, n, lnx, atanh);
    arenaReleaseKeeping(a, m, r)
}

/// wordAtBit returns the 64 bits of x's words from bit p up.
#[inline(always)]
fn wordAtBit(st: &[u64], x: MultiWordFloat, p: i64) -> u64 {
    let i = p >> 6;
    let s = (p & 63) as u32;
    let mut w: u64 = 0;
    if i >= 0 && (i as usize) < x.wordCount {
        w = st[x.words + i as usize] >> s;
    }
    if s != 0 && i + 1 >= 0 && ((i + 1) as usize) < x.wordCount {
        w |= st[x.words + i as usize + 1] << (64 - s);
    }
    w
}

/// integerPartAndNearness (Go's mpFloor) returns the integer part of |x| as a 128-bit
/// integer; near reports that the fraction is within 2^guard units of x's last bit of 0
/// or of 1. None if the integer part does not fit or x has too few fraction bits.
fn integerPartAndNearness(st: &[u64], x: MultiWordFloat, guardBits: i64) -> Option<(u128, bool)> {
    let fracBits = -x.binaryExponent;
    if x.wordCount == 0 || fracBits < guardBits + 2 || binaryExponentAbove(x) > 128 {
        return None;
    }
    let mut zeros = true;
    let mut ones = true;
    let mut p = guardBits;
    while p < fracBits {
        let mut w = wordAtBit(st, x, p);
        let k = fracBits - p;
        if k < 64 {
            w |= !0u64 << k;
            if w != !0u64 {
                ones = false;
            }
            w &= !(!0u64 << k);
            if w != 0 {
                zeros = false;
            }
            break;
        }
        if w != 0 {
            zeros = false;
        }
        if w != !0u64 {
            ones = false;
        }
        p += 64;
    }
    let part =
        ((wordAtBit(st, x, fracBits + 64) as u128) << 64) | wordAtBit(st, x, fracBits) as u128;
    Some((part, zeros || ones))
}

/// exponentialOfSmall is Go's mpExpSmall.
fn exponentialOfSmall(a: &mut WordArena, n: usize, rIn: MultiWordFloat) -> MultiWordFloat {
    let j: i64 = 12;
    let m0 = arenaCurrentMark(a);
    let sumSlot = arenaTakeWords(a, n);
    let termSlot = arenaTakeWords(a, n);
    let mut sum = oneIntoWords(a.w(), sumSlot, n);
    if rIn.wordCount != 0 {
        let r = scaleByPowerOfTwo(rIn, -j);
        let mut m = arenaCurrentMark(a);
        let s = addFloats(a, n, sum, r);
        sum = copyIntoSlot(a.w(), sumSlot, s);
        arenaReleaseToMark(a, m);
        let mut term = r;
        let mut i: u64 = 2;
        while !a.overflowed {
            m = arenaCurrentMark(a);
            let ni = seriesTermWords(n, binaryExponentAbove(term) + binaryExponentAbove(r));
            let product = multiplyFloats(
                a,
                ni,
                truncateToTopWords(term, ni),
                truncateToTopWords(r, ni),
            );
            let q = divideFloatByWord(a, ni, product, i);
            term = copyIntoSlot(a.w(), termSlot, q);
            if term.wordCount == 0 || binaryExponentAbove(term) < -(64 * n as i64 + 2) {
                break;
            }
            let s = addFloats(a, n, sum, term);
            sum = copyIntoSlot(a.w(), sumSlot, s);
            arenaReleaseToMark(a, m);
            i += 1;
        }
    }
    for _ in 0..j {
        let m = arenaCurrentMark(a);
        let s = multiplyFloats(a, n, sum, sum);
        sum = copyIntoSlot(a.w(), sumSlot, s);
        arenaReleaseToMark(a, m);
    }
    arenaReleaseKeeping(a, m0, sum)
}

/// exponential (Go's mpExp) returns e^t, t not zero.
fn exponential(
    a: &mut WordArena,
    n: usize,
    t: MultiWordFloat,
    ev: &mut EvaluationOutcome,
) -> MultiWordFloat {
    *ev = EvaluationOutcome::Value;
    if binaryExponentAbove(t) > 15 {
        *ev = if t.negative {
            EvaluationOutcome::Underflow
        } else {
            EvaluationOutcome::Overflow
        };
        return zeroFloat();
    }
    if binaryExponentAbove(t) < -(64 * n as i64 - 50) {
        *ev = if t.negative {
            EvaluationOutcome::JustBelow
        } else {
            EvaluationOutcome::JustAbove
        };
        return zeroFloat();
    }
    if binaryExponentAbove(t) < -1 {
        return exponentialOfSmall(a, n, t);
    }
    let m = arenaCurrentMark(a);
    let ln2 = ln2Float(a, n + 1);
    let quotient = divideFloats(a, 2, t, ln2);
    let half = constantFloat(a, &[1u64 << 63], -64);
    let rounded = addFloats(
        a,
        2,
        quotient,
        MultiWordFloat {
            negative: t.negative,
            ..half
        },
    );
    let part = integerPartAndNearness(a.w(), rounded, 0).map_or(0, |(p, _)| p);
    let mut k = part as u64 as i64;
    if t.negative {
        k = k.wrapping_neg();
    }
    let kLn2 = multiplyFloatByInteger(a, n + 1, ln2, k);
    let r = subtractFloats(a, n + 1, t, kLn2);
    let rn = normalizeInArena(a, n, r);
    let e = exponentialOfSmall(a, n, rn);
    arenaReleaseKeeping(a, m, scaleByPowerOfTwo(e, k))
}

// MARK: - The digits

const GUARD_BITS: i64 = 44;
const LOG10_TWO: i64 = 330_985_980_541; // log10(2) * 2^40, truncated

/// leadingDecimalDigits (Go's mpDigits) returns the first k digits of v, which is
/// positive: c with 10^(k-1) <= c < 10^k and c <= v/10^q < c+1. ok is false if an error
/// of up to 2^GUARD_BITS units in the last place of v could change c.
fn leadingDecimalDigits(
    a: &mut WordArena,
    n: usize,
    v: MultiWordFloat,
    k: i64,
) -> (u128, i64, bool) {
    let mut q = (((binaryExponentAbove(v) - 1) * LOG10_TWO) >> 40) - (k - 1);
    let mut c: u128 = 0;
    for _ in 0..4 {
        let m = arenaCurrentMark(a);
        let s = scaleByPowerOfTen(a, n, v, q);
        let floor = integerPartAndNearness(a.w(), s, GUARD_BITS);
        arenaReleaseToMark(a, m);
        c = floor.map_or(0, |(p, _)| p);
        let qTried = q;
        match floor {
            Some((_, near)) if c < powerOfTen128(k) && c >= powerOfTen128(k - 1) => {
                return (c, qTried, !near);
            }
            Some(_) if c < powerOfTen128(k) => q -= 1,
            _ => q += 1,
        }
    }
    (c, q, false)
}

// MARK: - Evaluation

#[derive(Clone, Copy, PartialEq, Eq)]
enum EvaluationKind {
    PowerBySquaring,
    CompoundOfHuge,
    PowerByLog,
    CompoundByLog,
    Exp,         // Go's evalExp: e^(+-c * 10^e)
    Log,         // Go's evalLog: |ln(c * 10^e)|
    Log10,       // Go's evalLog10: |log10(c * 10^e)|
    Rootn,       // Go's evalRootn: the nth root of c * 10^e
    Pow,         // Go's evalPow: (c * 10^e)^(+-c2 * 10^e2)
    Exp10,       // not in Go: 10^(+-c * 10^e), as e^(x ln 10)
    LogOnePlus,  // not in Go: |ln(1 + x)|, |log2(1 + x)| or |log10(1 + x)|
    ExpMinusOne, // not in Go: |e^x - 1|, |2^x - 1| or |10^x - 1|
    Exp2,        // Go's evalExp with base 2: 2^(+-c * 10^e), as e^(x ln 2)
    Log2,        // Go's evalLog2: |log2(c * 10^e)|
}

const NO_NEAR: UnpackedDecimal = unpacked(UnpackedKind::Finite, false, 0, 0);

/// A value for evaluateWithRisingPrecision to compute (Go's eval).
#[derive(Clone, Copy)]
struct Evaluation {
    kind: EvaluationKind,
    baseCoefficient: u128, // the base of a power, the operand of exp, log or rootn:
    baseExponent: i64,     // baseCoefficient * 10^baseExponent, without trailing zeros
    power: i64,            // the count of a power or a root
    compoundOperand: UnpackedDecimal, // the operand of a compound or of ln(1 + x)
    farBit: i64,           // CompoundOfHuge (Go's evalCompoundFar): 2|n|/x is below 2^farBit
    farExact: bool,        // CompoundOfHuge: x^n is a short decimal
    negative: bool,        // the sign of exp's argument or of pow's y
    exponentCoefficient: u128, // pow's |y| = exponentCoefficient * 10^exponentExponent
    exponentExponent: i64,
    logBase: i64,          // LogOnePlus and ExpMinusOne: 0 (e), 2 or 10
    operandBitsAbove: i64, // LogOnePlus, ExpMinusOne: |x| < 2^operandBitsAbove
    tenPower: i64,         // LogOnePlus, base 10: k > 0 when x = 10^k, else 0
}

impl Evaluation {
    fn new(kind: EvaluationKind) -> Evaluation {
        Evaluation {
            kind,
            baseCoefficient: 0,
            baseExponent: 0,
            power: 0,
            compoundOperand: NO_NEAR,
            farBit: 0,
            farExact: false,
            negative: false,
            exponentCoefficient: 0,
            exponentExponent: 0,
            logBase: 0,
            operandBitsAbove: 0,
            tenPower: 0,
        }
    }
}

/// x * 2^e, as C's ldexp for the values here (a normal result; out of range it is 0 or
/// infinite). The crate is no_std, without libm.
fn scaleDoubleByPowerOfTwo(x: f64, e: i64) -> f64 {
    let mut v = x;
    let mut k = e;
    while k > 1000 {
        v *= f64::from_bits((1000 + 1023) << 52);
        k -= 1000;
    }
    while k < -1000 {
        v *= f64::from_bits((1023 - 1000) << 52);
        k += 1000;
    }
    v * f64::from_bits(((k + 1023) as u64) << 52)
}

/// approximateFloat returns x as a double, from its top word: within a part in 2^52.
fn approximateFloat(st: &[u64], x: MultiWordFloat) -> f64 {
    if x.wordCount == 0 {
        return 0.0;
    }
    let v = scaleDoubleByPowerOfTwo(
        st[x.words + x.wordCount - 1] as f64,
        x.binaryExponent + 64 * (x.wordCount as i64 - 1),
    );
    if x.negative { -v } else { v }
}

/// expMinusOneValue returns |b^x - 1| (b is e, 2 or 10, by logBase) for the decimal
/// x = (-1)^neg * c * 10^e, to within a relative 2^-(64n-30), or reports the outcomes
/// that are not a value. The subtraction loses as many bits as |b^x - 1| is below b^x,
/// and |x| is at least 2^-(64n-50) here, so the exponential runs at up to n + 1 more words.
fn expMinusOneValue(
    a: &mut WordArena,
    n: usize,
    v: &Evaluation,
    ev: &mut EvaluationOutcome,
) -> MultiWordFloat {
    let mut t = floatFromDecimal(a, n, v.negative, v.baseCoefficient, v.baseExponent);
    if v.logBase == 10 {
        let ln10 = ln10Float(a, n);
        t = multiplyFloats(a, n, t, ln10);
    } else if v.logBase == 2 {
        let ln2 = ln2Float(a, n);
        t = multiplyFloats(a, n, t, ln2);
    }
    let top = binaryExponentAbove(t);
    if top > 15 {
        if t.negative {
            // b^x < 2^-40000: 1 less a little
            *ev = EvaluationOutcome::JustBelow;
            return zeroFloat();
        }
        *ev = EvaluationOutcome::Overflow;
        return zeroFloat();
    }
    if t.negative && -approximateFloat(a.w(), t) > 0.6932 * (64 * n as i64 - 50) as f64 + 1.0 {
        // b^x = e^t is below 2^-(64n-50): |b^x - 1| is 1 less a little.
        *ev = EvaluationOutcome::JustBelow;
        return zeroFloat();
    }
    if top < -(64 * n as i64 - 31) {
        // e^t - 1 = t (1 + t/2 + ...): t is within a relative 2^-(64n-31) of it (only
        // 2^x - 1 and 10^x - 1 come here; a tiny e^x - 1 is reported as x and a bit).
        t.negative = false;
        return t;
    }
    let m = n + if top < 0 {
        ((-top + 2 + 63) / 64) as usize
    } else {
        0
    };
    if m != n {
        t = floatFromDecimal(a, m, v.negative, v.baseCoefficient, v.baseExponent);
        if v.logBase == 10 {
            let ln10 = ln10Float(a, m);
            t = multiplyFloats(a, m, t, ln10);
        } else if v.logBase == 2 {
            let ln2 = ln2Float(a, m);
            t = multiplyFloats(a, m, t, ln2);
        }
    }
    let bx = exponential(a, m, t, ev);
    if *ev == EvaluationOutcome::Underflow {
        *ev = EvaluationOutcome::JustBelow;
    }
    if *ev != EvaluationOutcome::Value {
        return zeroFloat();
    }
    let one = floatFromWord(a, m, 1);
    let mut r = subtractFloats(a, m, bx, one);
    r.negative = false;
    normalizeInArena(a, n, r)
}

/// runEvaluation is Go's evalRun.
fn runEvaluation(
    v: &Evaluation,
    a: &mut WordArena,
    n: usize,
    ev: &mut EvaluationOutcome,
) -> MultiWordFloat {
    let t: MultiWordFloat;
    match v.kind {
        EvaluationKind::PowerBySquaring => {
            let b = floatFromDecimal(a, n, false, v.baseCoefficient, v.baseExponent);
            return integerPower(a, n, b, v.power, ev);
        }
        EvaluationKind::CompoundOfHuge => {
            if v.farBit >= -(64 * n as i64 - 50) {
                let l = naturalLogOnePlus(a, n, v.compoundOperand);
                t = multiplyFloatByInteger(a, n, l, v.power);
            } else if !v.farExact {
                let l = naturalLog(a, n, v.baseCoefficient, v.baseExponent);
                t = multiplyFloatByInteger(a, n, l, v.power);
            } else {
                *ev = if v.power < 0 {
                    EvaluationOutcome::JustBelow
                } else {
                    EvaluationOutcome::JustAbove
                };
                return zeroFloat();
            }
        }
        EvaluationKind::PowerByLog => {
            let l = naturalLog(a, n, v.baseCoefficient, v.baseExponent);
            t = multiplyFloatByInteger(a, n, l, v.power);
        }
        EvaluationKind::CompoundByLog => {
            let l = naturalLogOnePlus(a, n, v.compoundOperand);
            t = multiplyFloatByInteger(a, n, l, v.power);
        }
        EvaluationKind::Exp => {
            t = floatFromDecimal(a, n, v.negative, v.baseCoefficient, v.baseExponent);
        }
        EvaluationKind::Exp10 => {
            let x = floatFromDecimal(a, n, v.negative, v.baseCoefficient, v.baseExponent);
            let ln10 = ln10Float(a, n);
            t = multiplyFloats(a, n, x, ln10);
        }
        EvaluationKind::Exp2 => {
            let x = floatFromDecimal(a, n, v.negative, v.baseCoefficient, v.baseExponent);
            let ln2 = ln2Float(a, n);
            t = multiplyFloats(a, n, x, ln2);
        }
        EvaluationKind::Log | EvaluationKind::Log2 | EvaluationKind::Log10 => {
            let mut r = naturalLog(a, n, v.baseCoefficient, v.baseExponent);
            if v.kind == EvaluationKind::Log10 {
                let ln10 = ln10Float(a, n);
                r = divideFloats(a, n, r, ln10);
            } else if v.kind == EvaluationKind::Log2 {
                let ln2 = ln2Float(a, n);
                r = divideFloats(a, n, r, ln2);
            }
            r.negative = false;
            return r;
        }
        EvaluationKind::Rootn => {
            let u = v.power.unsigned_abs();
            let l = naturalLog(a, n, v.baseCoefficient, v.baseExponent);
            let mut q = divideFloatByWord(a, n, l, u);
            q.negative = q.negative != (v.power < 0);
            t = q;
        }
        EvaluationKind::Pow => {
            let y = floatFromDecimal(a, n, v.negative, v.exponentCoefficient, v.exponentExponent);
            let l = naturalLog(a, n, v.baseCoefficient, v.baseExponent);
            t = multiplyFloats(a, n, y, l);
        }
        EvaluationKind::LogOnePlus => {
            if v.logBase == 0 && v.operandBitsAbove < -(64 * n as i64 - 50) {
                // ln(1 + x) = x - x^2/2 + ...: |x| and a little less for x > 0, a little
                // more for x < 0.
                *ev = if v.compoundOperand.negative {
                    EvaluationOutcome::JustAbove
                } else {
                    EvaluationOutcome::JustBelow
                };
                return zeroFloat();
            }
            if v.tenPower * 3321 / 1000 > 64 * n as i64 - 50 {
                // log10(1 + 10^k) = k + log10(1 + 10^-k): k and a little more, the little
                // being below what n words show.
                *ev = EvaluationOutcome::JustAbove;
                return zeroFloat();
            }
            let mut r = naturalLogOnePlus(a, n, v.compoundOperand);
            if v.logBase == 2 {
                let ln2 = ln2Float(a, n);
                r = divideFloats(a, n, r, ln2);
            } else if v.logBase == 10 {
                let ln10 = ln10Float(a, n);
                r = divideFloats(a, n, r, ln10);
            }
            r.negative = false;
            return r;
        }
        EvaluationKind::ExpMinusOne => {
            if v.logBase == 0 && v.operandBitsAbove < -(64 * n as i64 - 50) {
                // e^x - 1 = x + x^2/2 + ...: |x| and a little more for x > 0, a little
                // less for x < 0.
                *ev = if v.negative {
                    EvaluationOutcome::JustBelow
                } else {
                    EvaluationOutcome::JustAbove
                };
                return zeroFloat();
            }
            return expMinusOneValue(a, n, v, ev);
        }
    }
    exponential(a, n, t, ev)
}

const FAR_BINARY_EXPONENT: i64 = 1 << 17;

// The store of an evaluation. Go's first evaluation, at 3 words, uses up to 53 words of
// it and a second, at 6, up to 101; each doubling about doubles that. An evaluation
// runs at n words only if STORE_WORDS_PER_PRECISION_WORD * n + STORE_SLACK_WORDS fit,
// which allows 3, 6, ..., 96 words: beyond Go's first two attempts (one value in 2^24
// needs a second) by four doublings.
const STORE_WORDS_PER_PRECISION_WORD: usize = 24;
const STORE_SLACK_WORDS: usize = 128;

/// evaluateWithRisingPrecision (Go's ziv) returns the result for the positive, inexact
/// value that v computes, with the sign neg (with scale 0): the first 37 digits of the
/// value and sticky, once an evaluation is close enough to be sure of them.
fn evaluateWithRisingPrecision(
    neg: bool,
    nearIn: UnpackedDecimal,
    v: &Evaluation,
) -> UnroundedResult {
    let mut near = nearIn;
    if near.coefficient == 0 {
        near.coefficient = 1;
    }
    #[cfg(feature = "std")]
    let mut store = [0u64; SMALL_STORE_WORDS];
    #[cfg(not(feature = "std"))]
    let mut store = [0u64; EVALUATION_STORE_WORDS];
    let mut a = WordArena::new(&mut store);
    evaluationPasses(neg, near, v, &mut a)
}

/// evaluationPasses runs evaluateWithRisingPrecision's passes, from 3 words, in the arena.
fn evaluationPasses(
    neg: bool,
    near: UnpackedDecimal,
    v: &Evaluation,
    a: &mut WordArena,
) -> UnroundedResult {
    let k = DECIMAL128_DIGITS + 3;
    let mut last = UnroundedResult {
        value: unpacked(UnpackedKind::Finite, neg, 1, 0),
        sticky: true,
    };
    let mut n: usize = 3;
    loop {
        if STORE_WORDS_PER_PRECISION_WORD * n + STORE_SLACK_WORDS > EVALUATION_STORE_WORDS {
            // Go doubles on to 4096 words. A value that 96 words (6144 bits) cannot
            // separate from a number of 37 digits is one in about 2^6000; the last
            // digits found are used.
            return last;
        }
        arenaReleaseToMark(a, 0);
        a.overflowed = false;
        let mut ev = EvaluationOutcome::Value;
        let x = runEvaluation(v, a, n, &mut ev);
        if a.overflowed {
            n *= 2;
            continue; // the value is not used: try a precision that fits
        }
        if ev == EvaluationOutcome::Value {
            let t = binaryExponentAbove(x);
            if t > FAR_BINARY_EXPONENT {
                ev = EvaluationOutcome::Overflow;
            } else if t < -FAR_BINARY_EXPONENT {
                ev = EvaluationOutcome::Underflow;
            }
        }
        let mut r = UnroundedResult {
            value: unpacked(UnpackedKind::Finite, neg, 0, 0),
            sticky: true,
        };
        match ev {
            EvaluationOutcome::JustAbove | EvaluationOutcome::JustBelow => {
                r.value.coefficient = near.coefficient;
                r.value.exponent = near.exponent;
                let j = k - decimalDigitCount128(r.value.coefficient);
                if j > 0 {
                    r.value.coefficient =
                        multiplyUnsigned128(r.value.coefficient, powerOfTen128(j)).0;
                    r.value.exponent -= j;
                }
                if ev == EvaluationOutcome::JustBelow {
                    r.value.coefficient -= 1;
                }
            }
            EvaluationOutcome::Overflow => {
                r.value.coefficient = 1;
                r.value.exponent = FAR_EXPONENT;
            }
            EvaluationOutcome::Underflow => {
                r.value.coefficient = 1;
                r.value.exponent = -FAR_EXPONENT;
            }
            EvaluationOutcome::Value => {
                let (c, q, ok) = leadingDecimalDigits(a, n, x, k);
                if a.overflowed {
                    n *= 2;
                    continue;
                }
                last.value.coefficient = c;
                last.value.exponent = clampExponent(q);
                if !ok {
                    n *= 2;
                    continue;
                }
                r.value.coefficient = c;
                r.value.exponent = q;
            }
        }
        r.value.exponent = clampExponent(r.value.exponent);
        return r;
    }
}

// MARK: - pown and compound

/// multiPrecisionPown128 is Go's mp_pown128: pown(x, n) = x^n for decimal128, x the
/// unpacked operand, not a NaN unless n is 0.
pub(crate) fn multiPrecisionPown128(x: UnpackedDecimal, n: i64) -> UnroundedResult {
    let neg = x.negative && (n & 1) != 0;
    if n == 0 {
        return oneResult();
    }
    if isZeroOperand(x) {
        if n < 0 {
            return infinityResult(neg);
        }
        return zeroResult(neg, multiplyExponent(x.exponent, n));
    }
    if x.kind == UnpackedKind::Infinity {
        if n < 0 {
            return zeroResult(neg, 0);
        }
        return infinityResult(neg);
    }
    let (c, e) = stripOperandTrailingZeros(x);
    if let Some((bigN, exp)) = exactPower(c, e, n) {
        return exactResult(neg, bigN, exp, multiplyExponent(x.exponent, n));
    }
    let mut v = Evaluation::new(
        if (-MAX_POWER_BY_SQUARING..=MAX_POWER_BY_SQUARING).contains(&n) {
            EvaluationKind::PowerBySquaring
        } else {
            EvaluationKind::PowerByLog
        },
    );
    v.baseCoefficient = c;
    v.baseExponent = e;
    v.power = n;
    evaluateWithRisingPrecision(neg, NO_NEAR, &v)
}

/// multiPrecisionCompound128 is Go's mp_compound128: compound(x, n) = (1+x)^n for
/// decimal128, x the unpacked operand, not a NaN unless n is 0.
pub(crate) fn multiPrecisionCompound128(x: UnpackedDecimal, n: i64) -> UnroundedResult {
    if x.kind == UnpackedKind::NaN {
        return oneResult(); // n is 0
    }
    if x.kind == UnpackedKind::Infinity {
        if x.negative {
            return nanResult();
        }
        if n == 0 {
            return oneResult();
        }
        if n < 0 {
            return zeroResult(false, 0);
        }
        return infinityResult(false);
    }
    if isZeroOperand(x) || n == 0 {
        if x.negative && !isZeroOperand(x) {
            let (c, e) = stripOperandTrailingZeros(x);
            if !isBelowOne(c, e) && !isExactlyOne(c, e) {
                return nanResult(); // x < -1, even for n = 0
            }
        }
        return oneResult();
    }
    let (c, e) = stripOperandTrailingZeros(x);
    if x.negative && !isBelowOne(c, e) {
        if !isExactlyOne(c, e) {
            return nanResult(); // x < -1
        }
        if n < 0 {
            return infinityResult(false); // 0^n, a division by zero
        }
        // An exact zero: the preferred exponent floor(n * min(0, Q(x))) (IEEE 754-2019
        // 9.2.2). Go returns +0E+0 here; fixed there too.
        return zeroResult(false, multiplyExponent(x.exponent.min(0), n));
    }
    let (bc, be, bok) = onePlusOperand(x);
    if bok {
        if let Some((bigN, exp)) = exactPower(bc, be, n) {
            return exactResult(false, bigN, exp, multiplyExponent(x.exponent.min(0), n));
        }
    }
    if bok && (-MAX_POWER_BY_SQUARING..=MAX_POWER_BY_SQUARING).contains(&n) {
        let mut v = Evaluation::new(EvaluationKind::PowerBySquaring);
        v.baseCoefficient = bc;
        v.baseExponent = be;
        v.power = n;
        return evaluateWithRisingPrecision(false, NO_NEAR, &v);
    }
    if bok || e < 0 {
        let mut v = Evaluation::new(EvaluationKind::CompoundByLog);
        v.power = n;
        v.compoundOperand = x;
        return evaluateWithRisingPrecision(false, NO_NEAR, &v);
    }
    // x is 10^37 or more: the result is x^n, a little more or less of it.
    let p = exactPower(c, e, n);
    let an = n.unsigned_abs();
    let bit = bitLength64(an) + 1 - 3 * (decimalDigitCount128(c) - 1 + e);
    let near = unpacked(
        UnpackedKind::Finite,
        false,
        p.map_or(0, |(bigN, _)| bigN),
        clampExponent(p.map_or(0, |(_, exp)| exp)),
    );
    let mut v = Evaluation::new(EvaluationKind::CompoundOfHuge);
    v.baseCoefficient = c;
    v.baseExponent = e;
    v.power = n;
    v.compoundOperand = x;
    v.farBit = bit;
    v.farExact = p.is_some();
    evaluateWithRisingPrecision(false, near, &v)
}

// MARK: - exp, exp10, log, log10, rootn and pow

/// rootUnsigned128 (Go's rootU) returns the integer u with u^n == a, if there is one,
/// for n >= 1.
fn rootUnsigned128(a: u128, n: u64) -> Option<u128> {
    if n == 1 || isOneUnsigned128(a) {
        return Some(a);
    }
    if n >= 128 {
        return None; // 2^128 is too large already
    }
    // The root has at most ceil(128/n) bits; find it a bit at a time.
    let mut u: u128 = 0;
    let mut b = (127 / n as i64 + 1) - 1;
    while b >= 0 {
        let t = u | (1u128 << b);
        let (p, ok) = powerUnsigned128(t, n);
        if ok && p <= a {
            u = t;
        }
        b -= 1;
    }
    let (p, ok) = powerUnsigned128(u, n);
    if ok && p == a { Some(u) } else { None }
}

/// divideUnsigned128ByPowerOfTen (Go's divPow10U) returns a / 10^k truncated, for k in
/// [0, 38], and whether the division is exact.
fn divideUnsigned128ByPowerOfTen(aIn: u128, kIn: i64) -> (u128, bool) {
    let mut a = aIn;
    let mut k = kIn;
    let mut exact = true;
    while k > 0 {
        let j = k.min(19);
        let (hi, lo, r) = udiv128by64_pow10((a >> 64) as u64, a as u64, j);
        a = ((hi as u128) << 64) | lo as u128;
        exact = exact && r == 0;
        k -= j;
    }
    (a, exact)
}

/// floorDivide (Go's floorDiv) returns the floor of a/b.
fn floorDivide(a: i64, b: i64) -> i64 {
    let mut q = a.wrapping_div(b);
    if a.wrapping_rem(b) != 0 && (a < 0) != (b < 0) {
        q -= 1;
    }
    q
}

/// operandBitsAbove returns a b with |c * 10^e| < 2^b for c not zero: for |x| below 1 it
/// is at most a few bits above log2|x|.
fn operandBitsAbove(c: u128, e: i64) -> i64 {
    let s = decimalDigitCount128(c) + e; // |x| < 10^s
    if s > 0 {
        return (s * 4).min(FAR_EXPONENT);
    }
    (s * 332 / 100).max(-4 * FAR_EXPONENT) + 1 // 332/100 < log2(10)
}

/// multiPrecisionExp128 is Go's expDec: exp(x) = e^x, for a finite x other than zero.
pub(crate) fn multiPrecisionExp128(x: UnpackedDecimal) -> UnroundedResult {
    let (c, e) = stripOperandTrailingZeros(x);
    let mut v = Evaluation::new(EvaluationKind::Exp);
    v.baseCoefficient = c;
    v.baseExponent = e;
    v.negative = x.negative;
    evaluateWithRisingPrecision(false, NO_NEAR, &v)
}

/// multiPrecisionExp10_128 returns 10^x, for a finite x other than zero with |x| < 10^6.
/// Not in Go: an integer x gives 1 * 10^x exactly; any other x an irrational value.
pub(crate) fn multiPrecisionExp10_128(x: UnpackedDecimal) -> UnroundedResult {
    let (c, e) = stripOperandTrailingZeros(x);
    if e >= 0 {
        let k = (c as u64 as i64).wrapping_mul(p10lo(e) as i64); // below 10^6
        let sk = if x.negative { -k } else { k };
        return exactResult(false, 1, sk, sk);
    }
    let mut v = Evaluation::new(EvaluationKind::Exp10);
    v.baseCoefficient = c;
    v.baseExponent = e;
    v.negative = x.negative;
    evaluateWithRisingPrecision(false, NO_NEAR, &v)
}

/// multiPrecisionLog128 is Go's logDec: ln(x), or log10(x) when base10, for a finite x
/// above zero.
pub(crate) fn multiPrecisionLog128(x: UnpackedDecimal, base10: bool) -> UnroundedResult {
    let (c, e) = stripOperandTrailingZeros(x);
    if isOneUnsigned128(c) && (base10 || e == 0) {
        // The logarithm of 1 is 0, and log10 of 10^e is e. No other logarithm is rational.
        return exactResult(e < 0, e.unsigned_abs() as u128, 0, 0);
    }
    let mut v = Evaluation::new(if base10 {
        EvaluationKind::Log10
    } else {
        EvaluationKind::Log
    });
    v.baseCoefficient = c;
    v.baseExponent = e;
    evaluateWithRisingPrecision(isBelowOne(c, e), NO_NEAR, &v)
}

/// multiPrecisionExp2_128 returns 2^x, for a finite x that is not a whole number, with
/// |x| < 10^6 (Go's expBaseDec with base 2, whose whole numbers are pown). 2^(p/q) for
/// q > 1 is irrational.
pub(crate) fn multiPrecisionExp2_128(x: UnpackedDecimal) -> UnroundedResult {
    let (c, e) = stripOperandTrailingZeros(x);
    let mut v = Evaluation::new(EvaluationKind::Exp2);
    v.baseCoefficient = c;
    v.baseExponent = e;
    v.negative = x.negative;
    evaluateWithRisingPrecision(false, NO_NEAR, &v)
}

/// powerOfTwoExponent reports whether c * 10^e, c without trailing zeros, is 2^k:
/// Some(k) when it is.
fn powerOfTwoExponent(c: u128, e: i64) -> Option<i64> {
    if e == 0 && (c & c.wrapping_sub(1)) == 0 {
        return Some(bitLengthUnsigned128(c) - 1);
    }
    if e < 0 && -e <= 55 {
        // 2^e = 5^-e * 10^e
        let (p, ok) = powerUnsigned128(5, (-e) as u64);
        if ok && p == c {
            return Some(e);
        }
    }
    None
}

/// multiPrecisionLog2_128 is Go's log2Dec, for a finite x above zero. Only a power of
/// two, 2^k, has a rational log2, k.
pub(crate) fn multiPrecisionLog2_128(x: UnpackedDecimal) -> UnroundedResult {
    let (c, e) = stripOperandTrailingZeros(x);
    if let Some(k) = powerOfTwoExponent(c, e) {
        return exactResult(k < 0, k.unsigned_abs() as u128, 0, 0);
    }
    let mut v = Evaluation::new(EvaluationKind::Log2);
    v.baseCoefficient = c;
    v.baseExponent = e;
    evaluateWithRisingPrecision(isBelowOne(c, e), NO_NEAR, &v)
}

/// multiPrecisionLogOnePlus128 returns ln(1 + x), log2(1 + x) or log10(1 + x) (base 0, 2
/// or 10), for a finite x above -1 and not zero. Not in Go. Only 1 + x = 2^k or 10^k
/// gives a rational result, k; and 1 + x is then a short decimal.
pub(crate) fn multiPrecisionLogOnePlus128(x: UnpackedDecimal, base: i64) -> UnroundedResult {
    if base != 0 {
        let (bc, be, bok) = onePlusOperand(x);
        if bok {
            let mut k: i64 = 0;
            let mut exact = false;
            if base == 10 {
                exact = isOneUnsigned128(bc); // 10^eb, eb not 0 as x is not 0
                k = be;
            } else if be == 0 && !isOneUnsigned128(bc) && (bc & bc.wrapping_sub(1)) == 0 {
                exact = true; // 2^k, k > 0
                k = bitLengthUnsigned128(bc) - 1;
            } else if be < 0 && -be <= 55 {
                let (p, ok) = powerUnsigned128(5, (-be) as u64);
                exact = ok && p == bc; // 5^-eb * 10^eb = 2^eb
                k = be;
            }
            if exact {
                return exactResult(k < 0, k.unsigned_abs() as u128, 0, 0);
            }
        }
    }
    let (c, e) = stripOperandTrailingZeros(x);
    // The number a result just above or below is: x for a tiny x (base e), k for x = 10^k
    // (base 10).
    let mut near = unpacked(UnpackedKind::Finite, false, c, e);
    let mut tenPower = 0;
    if base == 10 && !x.negative && isOneUnsigned128(c) && e > 0 {
        tenPower = e;
        near = unpacked(UnpackedKind::Finite, false, e as u128, 0);
    }
    let mut v = Evaluation::new(EvaluationKind::LogOnePlus);
    v.compoundOperand = x;
    v.logBase = base;
    v.operandBitsAbove = operandBitsAbove(c, e);
    v.tenPower = tenPower;
    evaluateWithRisingPrecision(x.negative, near, &v)
}

/// multiPrecisionExpMinusOne128 returns e^x - 1, 2^x - 1 or 10^x - 1 (base 0, 2 or 10),
/// for a finite x other than zero with |x| < 10^6 (Go's expm1Dec). Only 2^k - 1 and
/// 10^k - 1 for an integer k are rational.
pub(crate) fn multiPrecisionExpMinusOne128(x: UnpackedDecimal, base: i64) -> UnroundedResult {
    let base10 = base == 10;
    let (c, e) = stripOperandTrailingZeros(x);
    if base == 2 && e >= 0 {
        // 2^k - 1, k = +-c * 10^e below 10^6 in size: exact when short enough. For k > 0
        // it is 2^k - 1, odd; for k < 0 it is -(1 - 2^k) = -(10^-k - 5^-k) * 10^k, ending
        // in a 5.
        let k = (c as u64 as i64).wrapping_mul(powerOfTen128(e) as u64 as i64);
        if !x.negative && k <= 127 {
            let p: u128 = 1u128 << k;
            return exactResult(false, p - 1, 0, 0);
        }
        if x.negative && k <= 38 {
            let (five, _) = powerUnsigned128(5, k as u64);
            return exactResult(true, powerOfTen128(k) - five, -k, 0);
        }
    }
    if base10 && e >= 0 {
        let k = (c as u64 as i64).wrapping_mul(p10lo(e) as i64); // 0 < |k| < 10^6
        let mut nines = powerOfTen128(k.min(37)) - 1;
        if x.negative {
            // 10^-|k| - 1 = -(0.99...9, |k| nines)
            if k <= 37 {
                return exactResult(true, nines, -k, -k);
            }
            nines = powerOfTen128(37) - 1;
            return UnroundedResult {
                value: unpacked(UnpackedKind::Finite, true, nines, -37),
                sticky: true,
            };
        }
        if k <= 37 {
            return exactResult(false, nines, 0, 0); // 99...9, k nines
        }
        return UnroundedResult {
            value: unpacked(UnpackedKind::Finite, false, nines, clampExponent(k - 37)),
            sticky: true,
        };
    }
    // The number a result just above or below is: x for a tiny x (base e), else 1 (b^x - 1
    // for a large negative x is -1 and a little).
    let mut near = NO_NEAR;
    if base == 0 && isBelowOne(c, e) {
        near = unpacked(UnpackedKind::Finite, false, c, e);
    }
    let mut v = Evaluation::new(EvaluationKind::ExpMinusOne);
    v.baseCoefficient = c;
    v.baseExponent = e;
    v.negative = x.negative;
    v.logBase = base;
    v.operandBitsAbove = operandBitsAbove(c, e);
    evaluateWithRisingPrecision(x.negative, near, &v)
}

/// multiPrecisionRootn128 is Go's rootnDec: rootn(x, n), the nth root, for a finite x
/// other than zero, n not zero, and x above zero unless n is odd.
pub(crate) fn multiPrecisionRootn128(x: UnpackedDecimal, n: i64) -> UnroundedResult {
    let neg = x.negative && (n & 1) != 0;
    let (c, e) = stripOperandTrailingZeros(x);
    let a = n.unsigned_abs();
    if e == 0 || (a <= FAR_EXPONENT as u64 && e % a as i64 == 0) {
        // The root is rational only if c is an nth power and the exponent a multiple of n:
        // c has no trailing zeros, so neither has an nth power it might be.
        if let Some(u) = rootUnsigned128(c, if a > 128 { 128 } else { a }) {
            let sgn = if n < 0 { -1 } else { 1 };
            let q = if e != 0 { e / a as i64 } else { 0 };
            if let Some((bigN, exp)) = exactPower(u, q, sgn) {
                return exactResult(neg, bigN, exp, floorDivide(x.exponent, n));
            }
        }
    }
    let mut v = Evaluation::new(EvaluationKind::Rootn);
    v.baseCoefficient = c;
    v.baseExponent = e;
    v.power = n;
    evaluateWithRisingPrecision(neg, NO_NEAR, &v)
}

/// preferredPowerExponent (Go's prefPow) returns floor(y * q), the preferred exponent of
/// an exact x^y where q is the exponent of x, limited to +-farExp.
fn preferredPowerExponent(y: UnpackedDecimal, q: i64) -> i64 {
    let neg = y.negative != (q < 0);
    let (mut m, ok) = multiplyUnsigned128(y.coefficient, q.unsigned_abs() as u128);
    let mut exact = true;
    if ok && m == 0 {
        // 0
    } else if !ok || (y.exponent > 0 && m != 0 && (y.exponent > 7 || m >= FAR_EXPONENT as u128)) {
        m = FAR_EXPONENT as u128;
    } else if y.exponent > 0 {
        m = multiplyUnsigned128(m, powerOfTen128(y.exponent)).0;
    } else if y.exponent < -38 {
        exact = m == 0;
        m = 0;
    } else if y.exponent < 0 {
        (m, exact) = divideUnsigned128ByPowerOfTen(m, -y.exponent);
    }
    let mut v = FAR_EXPONENT;
    if m < FAR_EXPONENT as u128 {
        v = m as i64;
    }
    if neg {
        v = -v;
        if !exact {
            v -= 1;
        }
    }
    v
}

/// multiPrecisionPreferredPowerExponent returns floor(y * q), the preferred exponent of an
/// exact pow(x, y) or powr(x, y) for q = Q(x) (IEEE 754-2019 9.2.2), for a finite y; beyond
/// +-2^24 it is +-2^24 or so, past every exponent.
pub(crate) fn multiPrecisionPreferredPowerExponent(y: UnpackedDecimal, q: i64) -> i64 {
    preferredPowerExponent(y, q)
}

/// multiPrecisionPow128 is Go's powDec, from the point where x is finite and not zero,
/// positive unless y is an integer, and y is finite, not zero, and not an integer within
/// +-2^62 (those go to pown, as in Go).
pub(crate) fn multiPrecisionPow128(x: UnpackedDecimal, y: UnpackedDecimal) -> UnroundedResult {
    let (cx, ex) = stripOperandTrailingZeros(x);
    let (cy, ey) = stripOperandTrailingZeros(y);
    let yInt = ey >= 0;
    let yOdd = ey == 0 && (cy as u64 & 1) != 0;
    if yInt && ey <= 18 {
        let (v, fits) = multiplyUnsigned128(cy, powerOfTen128(ey));
        if fits && v < (1u128 << 62) {
            let yn = v as i64;
            return multiPrecisionPown128(x, if y.negative { -yn } else { yn });
        }
    }
    let neg = x.negative && yOdd;
    let pref = preferredPowerExponent(y, x.exponent);
    if isOneUnsigned128(cx) {
        // x is 10^ex, and x^y is 10^(ex * y): exact if that exponent is an integer, and
        // irrational if not.
        let a = ex.unsigned_abs();
        if a == 0 {
            return exactResult(neg, 1, 0, pref); // |x| is 1
        }
        let (mut m, mut ok) = multiplyUnsigned128(cy, a as u128);
        if ey > 0 {
            m = FAR_EXPONENT as u128;
            ok = true;
        } else if ey < 0 {
            ok = ok && -ey <= 38;
            if ok {
                (m, ok) = divideUnsigned128ByPowerOfTen(m, -ey);
            }
        }
        if ok {
            let mut exp = FAR_EXPONENT;
            if m < FAR_EXPONENT as u128 {
                exp = m as i64;
            }
            if (ex < 0) != y.negative {
                exp = -exp;
            }
            return exactResult(neg, 1, exp, pref);
        }
    } else if !yInt {
        // y is p/q in lowest terms with q > 1 a divisor of 10^-ey, and x^y is rational
        // only if x is the qth power of a rational: cx = u^q and q divides ex. Then x^y =
        // (u * 10^(ex/q))^p.
        let mut v5: i64 = 0;
        let mut t = cy;
        loop {
            let (q, r) = divideUnsigned128ByWord(t, 5);
            if r != 0 {
                break;
            }
            t = q;
            v5 += 1;
        }
        let v2 = cy.trailing_zeros() as i64;
        let a = (-ey - v2).max(0);
        let b = (-ey - v5).max(0);
        if a <= 6 && b <= 2 {
            let mut q: i64 = 1 << a;
            for _ in 0..b {
                q *= 5;
            }
            if q <= 127 && ex % q == 0 {
                if let Some(u) = rootUnsigned128(cx, q as u64) {
                    // p = cy / (2^(-ey-a) * 5^(-ey-b)), an exact division.
                    let sh = -ey - a;
                    let mut p = if sh >= 128 { 0 } else { cy >> sh }; // Go's shift, as the C's two cases
                    let mut i = -ey - b;
                    while i > 0 {
                        p = divideUnsigned128ByWord(p, 5).0;
                        i -= 1;
                    }
                    if p <= (1u128 << 31) {
                        let mut pn = p as i64;
                        if y.negative {
                            pn = -pn;
                        }
                        if let Some((bigN, exp)) = exactPower(u, ex / q, pn) {
                            return exactResult(false, bigN, exp, pref);
                        }
                    }
                }
            }
        }
    }
    let mut v = Evaluation::new(EvaluationKind::Pow);
    v.baseCoefficient = cx;
    v.baseExponent = ex;
    v.negative = y.negative;
    v.exponentCoefficient = cy;
    v.exponentExponent = ey;
    evaluateWithRisingPrecision(neg, NO_NEAR, &v)
}

// MARK: - To and from decimal128

/// unpackedFromD128 returns the finite or infinite x unpacked.
pub(crate) fn unpackedFromD128(x: D128) -> UnpackedDecimal {
    if d128_isInfinite(x) {
        return unpacked(UnpackedKind::Infinity, d128_signFlag(x), 0, 0);
    }
    unpacked(
        UnpackedKind::Finite,
        d128_signFlag(x),
        d128_u128(x).0,
        d128_qExp(x),
    )
}

/// roundUnroundedResult_ctxnull rounds a finite r into decimal128 with the rounding
/// direction, raising inexact, overflow and underflow as they apply. r carries 37 digits
/// and sticky when inexact, so the rounding drops at least three digits and the fraction
/// below the last only breaks a tie among them.
pub(crate) fn roundUnroundedResult_ctxnull(
    r: UnroundedResult,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    finalize_128_ctxnull(
        r.value.negative,
        r.value.exponent,
        U128(r.value.coefficient),
        if r.sticky {
            RESIDUE_LT_HALF
        } else {
            RESIDUE_EXACT
        },
        rounding,
        ctxnull,
    )
}
