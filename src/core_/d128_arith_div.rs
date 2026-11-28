// IEEE 754 divide, divideInteger, and remainderTrunc / remainderNear.
// `d128_divide_rnd_ctxnull` is the general divide body; the `_tte`, `_rnd` and `_ctx`
// forms fold in rounding/context. divideInteger and the remainders never round: the
// result is exact or NaN.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

/// d128_divide_tte is the ties-to-even divide without a context, in one frame for a
/// one-word divisor (GoUbdKernelGapWorkOrder.md L2, L3); everything else goes to
/// divideSlow_tte, which takes a two-word divisor in one more frame. Every other case
/// (a special or zero operand, an exponent that leaves the format, a quotient that
/// rounds up to 10^34) goes to d128_divide_rnd_ctxnull, which gives the same value
/// there.
///
///   - A power-of-ten divisor moves the point: the dividend, stripped of up to
///     digits(y) - 1 trailing zeros toward the preferred exponent.
///   - Otherwise the dividend is scaled by 10^k so that the quotient has exactly 34
///     digits (k from the digit counts and one branch-free compare), half of the
///     divisor is added, and the division is two steps of two words by one. The
///     rounded quotient is then the truncated one; a remainder equal to the half
///     means the division was exact (the quotient is stripped back toward the
///     preferred exponent), and a zero remainder with an even divisor is a tie
///     (made even).
///   - The two steps divide by 32-bit halves on the hardware divider for a divisor
///     below 2^32, and otherwise by the Moller-Granlund reciprocal
///     (vReciprocal_64_64_mgNewton, no divide): a 128/64 divide is a software
///     routine on arm64.
pub(crate) fn d128_divide_tte(x: D128, y: D128) -> D128 {
    let (a, xhi, b) = (x.ubdLo64 as u64, d128_hi49(x) as u64, y.ubdLo64 as u64);
    if !bothFinite(x, y) || d128_hi49(y) != 0 || b == 0 || (a | xhi) == 0 {
        return divideSlow_tte(x, y);
    }
    let sign_bit = (x.ubdHi64 ^ y.ubdHi64) & (1 << 49); // the quotient's sign, at bit 49
    let exp = d128_qExp(x) - d128_qExp(y); // the preferred exponent
    let db = digitLen_word(b);

    if b == pow10_128_dw0(db - 1) as u64 {
        // A power of ten.
        let (mut q0, mut q1, mut e) = (a, xhi, exp - (db - 1));
        if db > 1 {
            let ss = strip_s128sc_128(a as i64, xhi as i64, db - 1);
            q0 = ss.strippedDw0 as u64;
            q1 = ss.strippedDw1 as u64;
            e += ss.stripCount;
        }
        if e < -6176 || e > 6111 {
            return d128_divide_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None);
        }
        return D128::new(q0 as i64, (e << 50) | sign_bit | q1 as i64);
    }

    // An exact quotient of one-word operands, without the long division
    // (GoUbdKernelGapWorkOrder.md L3). With b = 2^tb * 5^fb * g, b divides a * 10^j
    // for some j exactly when g divides a; the least such j is then
    // max(tb - twos(a), fb - fives(a), 0), and a * 10^j / b is the result at j places
    // below the preferred exponent, already stripped. An inexact division leaves at
    // the test of g.
    if xhi == 0 {
        let tb = b.trailing_zeros() as i64;
        let (fb, g) = fives_64(b >> tb);
        if a % g == 0 {
            let fa = fivesUpTo_128(a, 0, fb);
            let j = (tb - a.trailing_zeros() as i64).max(fb - fa).max(0);
            if j <= 19 {
                let (hi, lo) = mul64(a, pow10_128_dw0(j) as u64);
                if hi == 0 {
                    let e = exp - j;
                    if e >= -6176 && e <= 6111 {
                        return D128::new((lo / b) as i64, (e << 50) | sign_bit);
                    }
                }
            }
        }
    }

    // The dividend scaled by 10^k, three words, with k such that the quotient has 34
    // digits: lt is 1 when the dividend's leading digits are below the divisor's once
    // both are aligned.
    let (n0, n1, n2, k);
    if xhi == 0 {
        // One-word dividend: whichever coefficient is shorter is scaled by the
        // difference in digits, the other by 10^0.
        let e = db - digitLen_word(a);
        let (ea, eb) = (e.max(0), (-e).max(0));
        let (ah, al) = mul64(a, pow10_128_dw0(ea) as u64);
        let (bh, bl) = mul64(b, pow10_128_dw0(eb) as u64);
        let (_, lt) = sub64(al, bl, 0);
        let (_, lt) = sub64(ah, bh, lt);
        k = 33 + e + lt as i64;
        let (mut m, mut p) = (a, k);
        if k > 38 {
            // Past the last 128-bit power: a has at most digits(b) - 4 digits then,
            // and a * 10^(k - 38) fits one word.
            m = a.wrapping_mul(pow10_128_dw0(k - 38) as u64);
            p = 38;
        }
        let (t0, t1) = (pow10_128_dw0(p) as u64, pow10_128_dw1(p) as u64);
        let (h0, l0) = mul64(m, t0);
        let (h1, l1) = mul64(m, t1);
        let (s1, c) = add64(h0, l1, 0);
        n0 = l0;
        n1 = s1;
        n2 = h1.wrapping_add(c);
    } else {
        // Two-word dividend: it is the longer by e >= 0 digits, and the divisor scaled
        // by 10^e still fits two words.
        let e = digitLen_int_128(a as i64, xhi as i64) - db;
        let (t0, t1) = (pow10_128_dw0(e) as u64, pow10_128_dw1(e) as u64);
        let (bh, bl) = mul64(b, t0);
        let bh = bh.wrapping_add(b.wrapping_mul(t1));
        let (_, lt) = sub64(a, bl, 0);
        let (_, lt) = sub64(xhi, bh, lt);
        k = 33 - e + lt as i64;
        let (t0, t1) = (pow10_128_dw0(k) as u64, pow10_128_dw1(k) as u64);
        let (h00, l00) = mul64(a, t0);
        let (h01, l01) = mul64(a, t1);
        let (h10, l10) = mul64(xhi, t0);
        let (s1, c1) = add64(h00, l01, 0);
        let (s1, c2) = add64(s1, l10, 0);
        n0 = l00;
        n1 = s1;
        n2 = h01
            .wrapping_add(h10)
            .wrapping_add(xhi.wrapping_mul(t1))
            .wrapping_add(c1)
            .wrapping_add(c2);
    }
    let half = b >> 1;
    let (n0, c) = add64(n0, half, 0);
    let (n1, c) = add64(n1, 0, c);
    let n2 = n2.wrapping_add(c);

    // The quotient is below 2^113, so n2 < b: each step's quotient is one word.
    let (mut q1, mut q0, rem);
    if b >> 32 == 0 {
        // 32 bits at a time: each partial dividend is below b * 2^32.
        let mut w = (n2 << 32) | (n1 >> 32);
        let mut qa = w / b;
        w = ((w - qa * b) << 32) | (n1 & 0xFFFF_FFFF);
        let mut qb = w / b;
        w = ((w - qb * b) << 32) | (n0 >> 32);
        q1 = (qa << 32) | qb;
        qa = w / b;
        w = ((w - qa * b) << 32) | (n0 & 0xFFFF_FFFF);
        qb = w / b;
        q0 = (qa << 32) | qb;
        rem = w - qb * b;
    } else {
        let s = b.leading_zeros();
        let d = b << s;
        let v = vReciprocal_64_64_mgNewton(d);
        // Go's shift by 64 gives 0; Rust's does not, so a zero shift keeps the word.
        let u2 = if s == 0 {
            n2
        } else {
            (n2 << s) | (n1 >> (64 - s))
        };
        let u1 = if s == 0 {
            n1
        } else {
            (n1 << s) | (n0 >> (64 - s))
        };
        let st = divRem_q64r64_128x64x64_v_mg(u2 as i64, u1 as i64, d as i64, v as i64);
        q1 = st.quotDw0 as u64;
        let st = divRem_q64r64_128x64x64_v_mg(st.remDw0, (n0 << s) as i64, d as i64, v as i64);
        q0 = st.quotDw0 as u64;
        rem = (st.remDw0 as u64) >> s;
    }

    let mut e = exp - k;
    if rem == half {
        // Exact: the zeros the scale put in go, as far as the preferred exponent.
        // q * b = x * 10^k, so q has k - j trailing zeros to strip, with j the least
        // power for which b divides x * 10^j (see the one-word test above): one exact
        // division by 10^(k - j).
        let tb = b.trailing_zeros() as i64;
        let (fb, _) = fives_64(b >> tb);
        let mut tx = a.trailing_zeros() as i64;
        if a == 0 {
            tx = 64 + xhi.trailing_zeros() as i64;
        }
        let j = (tb - tx).max(fb - fivesUpTo_128(a, xhi, fb)).max(0);
        (q0, q1) = divExactPow10_128(q0, q1, k - j);
        e = exp - j;
    } else if rem == 0 && b & 1 == 0 {
        q0 &= !1; // a tie: the even neighbour
    }
    if (q1 == pow10_128_dw1(34) as u64 && q0 == pow10_128_dw0(34) as u64) || e < -6176 || e > 6111 {
        return d128_divide_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None);
    }
    D128::new(q0 as i64, (e << 50) | sign_bit | q1 as i64)
}

/// divideSlow_tte is what d128_divide_tte's one-word path does not take. A two-word
/// divisor (20 to 34 digits) with finite nonzero operands has the same scale, bias and
/// reading of the remainder as the one-word path, with the division as two
/// Moller-Granlund 3-by-2 steps (Alg. 5). Everything else goes to
/// d128_divide_rnd_ctxnull. It is a function of its own, reached from the one-word
/// path's fallback, as in every port (in Go the other placements slowed the one-word
/// bands).
#[inline(never)]
fn divideSlow_tte(x: D128, y: D128) -> D128 {
    let (a, xhi, b, yhi) = (
        x.ubdLo64 as u64,
        d128_hi49(x) as u64,
        y.ubdLo64 as u64,
        d128_hi49(y) as u64,
    );
    if !bothFinite(x, y) || yhi == 0 || (a | xhi) == 0 {
        return d128_divide_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None);
    }
    let sign_bit = (x.ubdHi64 ^ y.ubdHi64) & (1 << 49);
    let exp = d128_qExp(x) - d128_qExp(y);
    let (dx, dy) = (digitLen_u128(a, xhi), digitLen_u128(b, yhi));
    // lt is 1 when x's leading digits are below y's once aligned: the shorter
    // coefficient is scaled by the difference, the other by 10^0.
    let e = dy - dx;
    let (ex, ey) = (e.max(0), (-e).max(0));
    let (p0, p1) = (pow10_128_dw0(ex) as u64, pow10_128_dw1(ex) as u64);
    let (xh, xl) = mul64(a, p0);
    let xh = xh
        .wrapping_add(a.wrapping_mul(p1))
        .wrapping_add(xhi.wrapping_mul(p0));
    let (p0, p1) = (pow10_128_dw0(ey) as u64, pow10_128_dw1(ey) as u64);
    let (yh, yl) = mul64(b, p0);
    let yh = yh
        .wrapping_add(b.wrapping_mul(p1))
        .wrapping_add(yhi.wrapping_mul(p0));
    let (_, lt) = sub64(xl, yl, 0);
    let (_, lt) = sub64(xh, yh, lt);
    let k = 33 + e + lt as i64;

    // n = x * 10^k, four words. Past the last 128-bit power, x takes the excess first:
    // it has at most dy - 4 digits then, so the product still fits two words.
    let (mut ml, mut mh, mut kt) = (a, xhi, k);
    if k > 38 {
        let (p0, p1) = (pow10_128_dw0(k - 38) as u64, pow10_128_dw1(k - 38) as u64);
        let (h, l) = mul64(a, p0);
        mh = h
            .wrapping_add(a.wrapping_mul(p1))
            .wrapping_add(xhi.wrapping_mul(p0));
        ml = l;
        kt = 38;
    }
    let (t0, t1) = (pow10_128_dw0(kt) as u64, pow10_128_dw1(kt) as u64);
    let (h00, n0) = mul64(ml, t0);
    let (h01, l01) = mul64(ml, t1);
    let (h10, l10) = mul64(mh, t0);
    let (h11, l11) = mul64(mh, t1);
    let (n1, c1) = add64(h00, l01, 0);
    let (n1, c2) = add64(n1, l10, 0);
    let (n2, c1) = add64(h01, h10, c1);
    let (n2, c2) = add64(n2, l11, c2);
    let n3 = h11.wrapping_add(c1).wrapping_add(c2);

    // Biased by half the divisor.
    let (hl, hh) = ((b >> 1) | (yhi << 63), yhi >> 1);
    let (n0, c) = add64(n0, hl, 0);
    let (n1, c) = add64(n1, hh, c);
    let (n2, c) = add64(n2, 0, c);
    let n3 = n3.wrapping_add(c);

    // Normalized: the divisor's top bit set (s >= 15, since yhi < 2^49), the dividend
    // shifted with it. The quotient is below 2^113, so the first step's quotient word
    // is below 2^49 and its precondition (u2:u1) < (v1:v0) holds.
    let s = yhi.leading_zeros();
    let rs = 64 - s;
    let (v1, v0) = ((yhi << s) | (b >> rs), b << s);
    let vv = vReciprocal_64_128_mgNewton(v1, v0);
    let st = divRem_q64r128_192x128x64_v_mg(
        ((n3 << s) | (n2 >> rs)) as i64,
        ((n2 << s) | (n1 >> rs)) as i64,
        ((n1 << s) | (n0 >> rs)) as i64,
        v1 as i64,
        v0 as i64,
        vv as i64,
    );
    let mut q1 = st.quotDw0 as u64;
    let st = divRem_q64r128_192x128x64_v_mg(
        st.remDw1,
        st.remDw0,
        (n0 << s) as i64,
        v1 as i64,
        v0 as i64,
        vv as i64,
    );
    let mut q0 = st.quotDw0 as u64;
    let (r0, r1) = (st.remDw0 as u64, st.remDw1 as u64);
    let (rem_lo, rem_hi) = ((r0 >> s) | (r1 << rs), r1 >> s);
    let mut e2 = exp - k;
    if rem_lo == hl && rem_hi == hh {
        // Exact: q * y = x * 10^k, so q has k - j trailing zeros to strip, j the least
        // power for which y divides x * 10^j.
        let mut ty = b.trailing_zeros() as i64;
        if b == 0 {
            ty = 64 + yhi.trailing_zeros() as i64;
        }
        let mut tx = a.trailing_zeros() as i64;
        if a == 0 {
            tx = 64 + xhi.trailing_zeros() as i64;
        }
        let tyw = (ty & 63) as u32;
        let (mut yol, mut yoh) = ((b >> tyw) | shl64(yhi, 64 - tyw), yhi >> tyw);
        if ty >= 64 {
            yol = yhi >> (ty - 64);
            yoh = 0;
        }
        let fy = fivesUpTo_128(yol, yoh, 64);
        let j = (ty - tx).max(fy - fivesUpTo_128(a, xhi, fy)).max(0);
        (q0, q1) = divExactPow10_128(q0, q1, k - j);
        e2 = exp - j;
    } else if (rem_lo | rem_hi) == 0 && b & 1 == 0 {
        q0 &= !1; // a tie: the even neighbour
    }
    if (q1 == pow10_128_dw1(34) as u64 && q0 == pow10_128_dw0(34) as u64) || e2 < -6176 || e2 > 6111
    {
        return d128_divide_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None);
    }
    D128::new(q0 as i64, (e2 << 50) | sign_bit | q1 as i64)
}

/// digitLen_word is the number of decimal digits of c (0 for 0): the estimate from the
/// bit length is the count or one short, and it is short exactly when c - 10^t does
/// not borrow.
#[inline(always)]
fn digitLen_word(c: u64) -> i64 {
    let t = (bitLen_u64(c) * 1233) >> 12;
    let (_, b) = sub64(c, pow10_128_dw0(t) as u64, 0);
    t + 1 - b as i64
}

/// fives_64 returns how many times 5 divides n (n != 0) and n without those factors. n
/// is a multiple of 5 exactly when n times the inverse of 5 modulo 2^64 is at most
/// floor((2^64 - 1) / 5), and that product is then n / 5.
#[inline(always)]
fn fives_64(mut n: u64) -> (i64, u64) {
    let mut c = 0;
    loop {
        let m = n.wrapping_mul(0xCCCC_CCCC_CCCC_CCCD);
        if m > 0x3333_3333_3333_3333 {
            return (c, n);
        }
        n = m;
        c += 1;
    }
}

/// fivesUpTo_128 returns how many times 5 divides (hi:lo), which is not zero, up to
/// limit: the 128-bit form of fives_64's test.
#[inline(always)]
fn fivesUpTo_128(mut lo: u64, mut hi: u64, limit: i64) -> i64 {
    let mut c = 0;
    while c < limit {
        // m = (hi:lo) * (2^128 inverse of 5), modulo 2^128.
        let (mh, ml) = mul64(lo, 0xCCCC_CCCC_CCCC_CCCD);
        let mh = mh
            .wrapping_add(lo.wrapping_mul(0xCCCC_CCCC_CCCC_CCCC))
            .wrapping_add(hi.wrapping_mul(0xCCCC_CCCC_CCCC_CCCD));
        if mh > 0x3333_3333_3333_3333 || (mh == 0x3333_3333_3333_3333 && ml > 0x3333_3333_3333_3333)
        {
            return c;
        }
        lo = ml;
        hi = mh;
        c += 1;
    }
    c
}

/// INV5POW_128[(s<<1)+0..1] is the inverse of 5^s modulo 2^128, lo/hi dwords, for s in
/// [0, 34]; the rest is padding for the index mask.
static INV5POW_128: [i64; 128] = [
    1,
    0,
    -3689348814741910323,
    -3689348814741910324,
    -8116567392432202711,
    2951479051793528258,
    2066035336255469781,
    7968993439842526298,
    -3276141747490816367,
    5283147502710415582,
    6723469279985657373,
    -2632719314199827207,
    8723391485480952121,
    -4215892677581875765,
    -1944670517645719899,
    -4532527350258285477,
    -4078282918271054303,
    -906505470051657096,
    -8194354213138031507,
    -7559998723494152066,
    5739826786856214345,
    5866697884784990233,
    1147965357371242869,
    8552037206440818693,
    3918941886216158897,
    -5668290188195656908,
    -6594909252240588867,
    2555690777102778941,
    6059715779035702873,
    511138155420555788,
    8590640785290961221,
    -3587121183657799166,
    -1971220657683718079,
    -717424236731559834,
    -4083592946278653939,
    7235212782137508679,
    -4506067403997641111,
    -2242306258314408588,
    2788135333942382101,
    -7827158881146702364,
    -3131721747953433903,
    -8944129405713161120,
    -8005041979074507427,
    5589871748341188422,
    5777689233668919161,
    -2571374465073672639,
    -2533810968008126491,
    -7892972522498555175,
    3182586621140285025,
    -1578594504499711035,
    636517324228057005,
    -315718900899942207,
    127303464845611401,
    7315553849303832205,
    -3663888121772788043,
    -2226238044881143883,
    -8111475253838378255,
    -445247608976228777,
    -1622295050767675651,
    3600299292946664567,
    3364889804588375193,
    -6658637770894487733,
    8051675590401495685,
    -1331727554178897547,
    1610335118080299137,
    7112352118648041137,
    -7056630605867760819,
    5111819238471518550,
    -5100674935915462487,
    -6356333781789516937,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
];

/// divExactPow10_128 returns (hi:lo) / 10^s as (lo, hi) for a quotient known to be
/// exact, s in [0, 34]: the factor 2^s is a shift, and the factor 5^s a multiply by its
/// inverse modulo 2^128.
#[inline(always)]
fn divExactPow10_128(lo: u64, hi: u64, s: i64) -> (u64, u64) {
    let sh = s as u32;
    let lo = (lo >> sh) | shl64(hi, 64 - sh);
    let hi = hi >> sh;
    let i0 = INV5POW_128[((s << 1) & 127) as usize] as u64;
    let i1 = INV5POW_128[(((s << 1) | 1) & 127) as usize] as u64;
    let (qh, ql) = mul64(lo, i0);
    let qh = qh
        .wrapping_add(lo.wrapping_mul(i1))
        .wrapping_add(hi.wrapping_mul(i0));
    (ql, qh)
}
pub(crate) fn d128_divide_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    d128_divide_rnd_ctxnull(x, y, rnd, None)
}
pub(crate) fn d128_divide_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_divide_rnd_ctxnull(x, y, ctx.round, Some(ctx))
}

// MARK: - divideInteger
//
// divideInteger never rounds — `trunc(x/y)` is exact (or NaN/Inf), so there is
// no `_rnd`/`_tte` rung. `_ctxnull` is the general body; `_ctx`/bare forward.

/// divideInteger never rounds -- `trunc(x/y)` is exact (or NaN/Inf), so there
/// is no `_rnd`/`_tte` rung. `_ctxnull` is the general body; `_ctx` forwards
/// with a flag sink, and the bare form forwards with none. Mirrors remainder.
pub(crate) fn d128_divideInteger(x: D128, y: D128) -> D128 {
    d128_divideInteger_ctxnull(x, y, None)
}
pub(crate) fn d128_divideInteger_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_divideInteger_ctxnull(x, y, Some(ctx))
}

pub(crate) fn d128_divide_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_divide_rnd_ctxnull(x, y, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    let result_sign = d128_signFlag(x) != d128_signFlag(y);
    if bothFinite(x, y) {
        if d128_isNotZER(x) && d128_isNotZER(y) {
            return divFnzFnz_rnd_ctx(x, y, result_sign, rounding, ctxnull);
        }
        if d128_isZER(x) && d128_isZER(y) {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::DIV_ZERO_BY_ZERO,
                D128_QNAN0,
            );
        }
        if d128_isZER(x) {
            return d128_zero(result_sign, d128_qExp(x) - d128_qExp(y));
        }
        return ctxSignalDivByZero_ctxnull(ctxnull, result_sign);
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    verify!("", d128_isINF(x) || d128_isINF(y));
    if d128_isINF(x) && d128_isINF(y) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_INF_BY_INF,
            D128_QNAN0,
        );
    }
    if d128_isINF(y) {
        return d128_zero(result_sign, -6176);
    }
    d128_infinity(result_sign)
}

// MARK: - Remainder
//
// Remainder never rounds — its result is exact (|r| < |y|) or NaN. `_ctxnull`
// is the general body; `_ctx`/bare forward. Both forms build on the truncated
// remainder helper, which also reports the trunc-quotient parity for the
// tiesToEven choice in remainderNear.

pub(crate) fn d128_remainderTrunc(x: D128, y: D128) -> D128 {
    d128_remainderTrunc_ctxnull(x, y, None)
}
pub(crate) fn d128_remainderTrunc_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_remainderTrunc_ctxnull(x, y, Some(ctx))
}

pub(crate) fn d128_remainderTrunc_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if bothFinite(x, y) {
        if d128_isNotZER(x) && d128_isNotZER(y) {
            return remainderTruncFnzFnz(x, y);
        }
        if d128_isZER(x) && d128_isNotZER(y) {
            return d128_zero(d128_signFlag(x), d128_qExp(x).min(d128_qExp(y)));
        }
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_BY_ZERO_IN_REMAINDER_OP,
            D128_QNAN0,
        );
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    if d128_isINF(x) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::INF_NUMERATOR_IN_REMAINDER_OP,
            D128_QNAN0,
        );
    }
    // x is FIN, y is INF: remainder is x.
    x
}

pub(crate) fn d128_remainderNear(x: D128, y: D128) -> D128 {
    d128_remainderNear_ctxnull(x, y, None)
}
pub(crate) fn d128_remainderNear_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_remainderNear_ctxnull(x, y, Some(ctx))
}

pub(crate) fn d128_remainderNear_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if bothFinite(x, y) {
        if d128_isNotZER(x) && d128_isNotZER(y) {
            return remainderNearFnzFnz(x, y);
        }
        if d128_isZER(x) && d128_isNotZER(y) {
            return d128_zero(d128_signFlag(x), d128_qExp(x).min(d128_qExp(y)));
        }
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_BY_ZERO_IN_REMAINDER_OP,
            D128_QNAN0,
        );
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    if d128_isINF(x) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::INF_NUMERATOR_IN_REMAINDER_OP,
            D128_QNAN0,
        );
    }
    x
}

pub(crate) fn d128_divideInteger_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if bothFinite(x, y) {
        if d128_isNotZER(x) && d128_isNotZER(y) {
            return divIntFnzFnz_rnd_ctx(x, y, ctxnull);
        }
        let result_sign = d128_signFlag(x) != d128_signFlag(y);
        if d128_isZER(x) && d128_isZER(y) {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::DIV_ZERO_BY_ZERO,
                D128_QNAN0,
            );
        }
        if d128_isZER(x) {
            // 0 / y -> 0 (qExp = 0, the canonical integer form).
            return d128_zero(result_sign, 0);
        }
        // x is FNZ, y is ZER -> signed infinity.
        return ctxSignalDivByZero_ctxnull(ctxnull, result_sign);
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    let result_sign = d128_signFlag(x) != d128_signFlag(y);
    verify!("", d128_isINF(x) || d128_isINF(y));
    if d128_isINF(x) && d128_isINF(y) {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_INF_BY_INF,
            D128_QNAN0,
        );
    }
    if d128_isINF(x) {
        return d128_infinity(result_sign);
    }
    // y is INF, x finite -> 0.
    d128_zero(result_sign, 0)
}

fn divFnzFnz_rnd_ctx(
    x: D128,
    y: D128,
    resultSign: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Power-of-ten divisor fast path (PT). When y is a power of ten,
    // x / y = Cx * 10^(qExp(x) - qExp(y) - m) is exact and coefficient-preserving
    // (m = digitLen(y) - 1), so skip the dividend scale + 256/128 divide and reuse
    // the exact trailing-zero strip + finalize. "Divisor coefficient is a power of ten"
    // is cohort-invariant, so one dword compare detects every representation of y.
    let m = d128_digitLen(y) - 1;
    let y_coeff = d128_u128(y);
    let q_preferred = d128_qExp(x) - d128_qExp(y);
    if y_coeff.dw0() == pow10_128_dw0(m) && y_coeff.dw1() == pow10_128_dw1(m) {
        return divPow10Divisor_rnd_ctx(x, resultSign, q_preferred, m, rounding, ctxnull);
    }

    // CD-width divisor (digitLen(y) <= 4, so m <= 3). Two sub-paths:
    //   (a) integer-exact: x_coeff / y_coeff has remainder 0, so qI already sits at the preferred
    //       exponent as the canonical cohort member -- return it directly, no scale and
    //       no trailing-zero strip. This is the ET band: one 128/64 divide.
    //   (b) inexact: the scaled dividend is exactly 34 + digitLen(y) <= 38 digits, so it
    //       fits 128 bits, and the divisor fits 64 bits -- the whole correctly-rounded
    //       result is a single 128/64 on the scaled numerator. This is the WD/XD
    //       scaled-numerator path (below) narrowed to 128-bit width; it stays 128 bits
    //       throughout rather than widening the dividend to 256 for a full-width divide.
    if m <= 3 {
        let x_coeff = d128_u128(x);
        let qint = divRem_q128r64_128x64(x_coeff.dw0(), x_coeff.dw1(), y_coeff.dw0());
        if qint.remDw0 == 0 && !isZero_bool_128(qint.quotDw0, qint.quotDw1) {
            return finalize_128_ctxnull(
                resultSign,
                q_preferred,
                fromLoHi_128_64x64(qint.quotDw0, qint.quotDw1),
                RESIDUE_EXACT,
                rounding,
                ctxnull,
            );
        }
        let digit_len_delta_cd = d128_digitLen(x) - (m + 1);
        let numerator_scale_cd = 34 - digit_len_delta_cd;
        verify!("", numerator_scale_cd > 0);
        let scaled_num_cd = mulPow10_128_128(x.ubdLo64, d128_hi49(x), numerator_scale_cd);
        let qr = divRem_q128r64_128x64(scaled_num_cd.dw0(), scaled_num_cd.dw1(), y_coeff.dw0());
        let residue_cd = residueFromRemainderDivisor_64(qr.remDw0, y_coeff.dw0());
        let mut q_z_cd = q_preferred - numerator_scale_cd;
        let mut coefficient_cd = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
        if residue_cd == RESIDUE_EXACT && q_z_cd < q_preferred {
            let ss = strip_s128sc_128(
                coefficient_cd.dw0(),
                coefficient_cd.dw1(),
                q_preferred - q_z_cd,
            );
            coefficient_cd = ss.stripped128();
            q_z_cd += ss.stripCount;
        }
        return finalize_128_ctxnull(
            resultSign,
            q_z_cd,
            coefficient_cd,
            residue_cd,
            rounding,
            ctxnull,
        );
    }

    let digit_len_delta = d128_digitLen(x) - (m + 1);
    let numerator_scale = 34 - digit_len_delta;
    verify!("", numerator_scale > 0);

    let scaled_numerator = mulPow10_256_128(x.ubdLo64, d128_hi49(x), numerator_scale);
    let qr = u256DivResidue_128(scaled_numerator, y_coeff);
    let quot = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
    let residue = qr.residue;

    let mut q_z = q_preferred - numerator_scale;
    let mut coefficient = quot;

    if residue == RESIDUE_EXACT && q_z < q_preferred {
        let ss = strip_s128sc_128(coefficient.dw0(), coefficient.dw1(), q_preferred - q_z);
        coefficient = ss.stripped128();
        q_z += ss.stripCount;
    }

    finalize_128_ctxnull(resultSign, q_z, coefficient, residue, rounding, ctxnull)
}

// PT fast path: divide by a power of ten (value 10^(m + qExp(y))).
// The result is exact and keeps the dividend's coefficient: `Cx * 10^(qPreferred - m)`,
// where `qPreferred = qExp(x) - qExp(y)`. As in the general exact case, the natural
// exponent sits `m` below the preferred exponent, so strip up to `m` trailing zeros
// from `Cx` back toward it (no-op when `Cx` has none), then let `finalize` apply the
// usual range/clamp/subnormal handling. Never rounds.
fn divPow10Divisor_rnd_ctx(
    x: D128,
    resultSign: bool,
    qPreferred: i64,
    m: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let mut q_z = qPreferred - m;
    let mut coefficient = d128_u128(x);
    if m > 0 {
        let ss = strip_s128sc_128(coefficient.dw0(), coefficient.dw1(), m);
        coefficient = ss.stripped128();
        q_z += ss.stripCount;
    }
    finalize_128_ctxnull(
        resultSign,
        q_z,
        coefficient,
        RESIDUE_EXACT,
        rounding,
        ctxnull,
    )
}

fn divIntFnzFnz_rnd_ctx(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    let q1 = d128_divide_rnd_ctxnull(x, y, Round::ROUND_TOWARD_ZERO, None); // quiet
    verify!("", d128_isFIN(q1)); // FNZ/FNZ towardZero is never non-finite

    // Round to integral toward zero: drop the fractional part, qExp >= 0.
    let q2 = d128_roundToIntegralTowardZeroSignalInexact_ctxnull(q1, None);
    verify!("", d128_isFIN(q2));
    let q2_q = d128_qExp(q2);
    verify!("", q2_q >= 0);

    // Normalize toward qExp = 0 using precision headroom.
    if q2_q == 0 {
        return q2;
    }
    if d128_isZER(q2) {
        return d128_zero(d128_signFlag(q2), 0);
    }
    let z_q = q2_q;
    let digit_len = d128_digitLen(q2);
    let headroom = 34 - digit_len;
    if headroom < z_q {
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::DIV_INT_OVERFLOWS_COEFFICIENT,
            D128_QNAN0,
        );
    }
    decimalFNZ_128(
        d128_signFlag(q2),
        0,
        mulPow10_128_128(q2.ubdLo64, d128_hi49(q2), z_q),
    )
}

// RemainderExactWorkOrder.md §2. Both remainders are exact for every finite
// non-zero x and y, however large the quotient x/y (IEEE 754-2019 §5.3.1).
// Everything happens on coefficients at the common exponent
// e = min(qExp(x), qExp(y)):
//
//   X = |x|'s coefficient at e,  h = |y|'s coefficient at e,  r2 = X mod 2h
//
// r2 gives both the truncated remainder (r2 or r2 - h) and the parity of the
// truncated quotient (odd iff r2 >= h), which remainderNear needs for ties.
// When qExp(x) > qExp(y), X = x_coeff * 10^k is never formed: r2 = x_coeff * (10^k mod 2h)
// mod 2h. No quotient is ever formed, and the result's coefficient is below h
// (or below x_coeff when qExp(x) < qExp(y)), so it always fits 34 digits at e.
// Signs are applied last: the result takes the sign of x, or its negation
// when remainderNear rounds the quotient away from zero.

/// Whether qExp(x) < qExp(y) and the digit lengths alone show |y| > 2|x|:
/// both quotients are 0 and both remainders are x itself.
fn remQuotientIsZero(x: D128, y: D128) -> bool {
    let d = d128_qExp(y) - d128_qExp(x);
    (d > 0) && (d128_digitLen(y) + d > d128_digitLen(x) + 1)
}

/// h: |y|'s coefficient at e = min(qExp(x), qExp(y)). Below 10^35 once
/// `remQuotientIsZero` has been ruled out.
fn remDivisorAtMinExp(x: D128, y: D128) -> U128 {
    let d = d128_qExp(y) - d128_qExp(x);
    if d <= 0 {
        return d128_u128(y);
    }
    verify!("", d <= 34);
    mulPow10_128_128(y.ubdLo64, d128_hi49(y), d)
}

/// a mod m.
fn remMod(a: U128, m: U128) -> U128 {
    let qr = u256DivRem_128(U256::new(a.dw0(), a.dw1(), 0, 0), m);
    fromLoHi_128_64x64(qr.remDw0, qr.remDw1)
}

/// (a * b) mod m. The caller guarantees a * b / m < 2^128 (the
/// `u256DivRem_128` contract): here always a < 2^128 and b < m, or a, b < m.
fn remMulMod(a: U128, b: U128, m: U128) -> U128 {
    let p = mul_256_128x128(a.dw0(), a.dw1(), b.dw0(), b.dw1());
    let qr = u256DivRem_128(p, m);
    fromLoHi_128_64x64(qr.remDw0, qr.remDw1)
}

/// 10^k mod m, k in 1...12287, m >= 2. k <= 38 reads the table; larger k
/// runs left-to-right over 5-bit windows of k: acc <- acc^32 * 10^w mod m.
/// Each squaring has acc < m, and each window multiply has 10^w < 2^103, so
/// every quotient stays below 2^128.
fn remPow10Mod(k: i64, m: U128) -> U128 {
    if k <= 38 {
        return remMod(pow10U128(k), m);
    }
    let mut shift = 0;
    while (k >> shift) > 31 {
        shift += 5;
    }
    let mut acc = remMod(pow10U128(k >> shift), m);
    while shift > 0 {
        shift -= 5;
        let mut i = 0;
        while i < 5 {
            acc = remMulMod(acc, acc, m);
            i += 1;
        }
        let w = (k >> shift) & 31;
        if w != 0 {
            acc = remMulMod(pow10U128(w), acc, m);
        }
    }
    acc
}

/// r2 = X mod 2h, X = |x|'s coefficient at e = min(qExp(x), qExp(y)).
fn remCoeffMod2H(x: D128, y: D128, h: U128) -> U128 {
    let m = shl_128_128(h.dw0(), h.dw1(), 1);
    let k = d128_qExp(x) - d128_qExp(y);
    if k <= 0 {
        return remMod(d128_u128(x), m);
    }
    remMulMod(d128_u128(x), remPow10Mod(k, m), m)
}

/// The finite result sign * r * 10^e; a zero r gives a zero of that sign.
fn remResult(sign: bool, e: i64, r: U128) -> D128 {
    if isZero_bool_128(r.dw0(), r.dw1()) {
        return d128_zero(sign, e);
    }
    decimalFNZ_128(sign, e, r)
}

/// x - trunc(x/y) * y, exact.
fn remainderTruncFnzFnz(x: D128, y: D128) -> D128 {
    if remQuotientIsZero(x, y) {
        return x;
    }
    let h = remDivisorAtMinExp(x, y);
    let r2 = remCoeffMod2H(x, y, h);
    let e = d128_qExp(x).min(d128_qExp(y));
    if cmp_int_128x128(r2.dw0(), r2.dw1(), h.dw0(), h.dw1()) >= 0 {
        return remResult(
            d128_signFlag(x),
            e,
            sub_128_128x128(r2.dw0(), r2.dw1(), h.dw0(), h.dw1()),
        );
    }
    remResult(d128_signFlag(x), e, r2)
}

/// x - n * y, n = x/y rounded to the nearest integer, ties to even; exact.
fn remainderNearFnzFnz(x: D128, y: D128) -> D128 {
    if remQuotientIsZero(x, y) {
        return x;
    }
    let h = remDivisorAtMinExp(x, y);
    let r2 = remCoeffMod2H(x, y, h);
    let e = d128_qExp(x).min(d128_qExp(y));
    let trunc_is_odd = cmp_int_128x128(r2.dw0(), r2.dw1(), h.dw0(), h.dw1()) >= 0;
    let r = if trunc_is_odd {
        sub_128_128x128(r2.dw0(), r2.dw1(), h.dw0(), h.dw1())
    } else {
        r2
    };
    // Round the quotient away from zero when r > h/2, or r == h/2 and the
    // truncated quotient is odd: the remainder becomes -(h - r), 0 < h - r < h.
    let two_r = shl_128_128(r.dw0(), r.dw1(), 1);
    let cmp = cmp_int_128x128(two_r.dw0(), two_r.dw1(), h.dw0(), h.dw1());
    if (cmp > 0) || ((cmp == 0) && trunc_is_odd) {
        return decimalFNZ_128(
            !d128_signFlag(x),
            e,
            sub_128_128x128(h.dw0(), h.dw1(), r.dw0(), r.dw1()),
        );
    }
    remResult(d128_signFlag(x), e, r)
}
