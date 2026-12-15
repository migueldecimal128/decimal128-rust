// The U320 primitives, written for the D48 work (D48RustWorkOrder.md Phase 1) and
// kept, against the num-bigint oracle
// (R-11): U192/U320 arithmetic, the width-aware power-of-ten helpers for every
// k = 0..96 (including each width-class boundary 19/20, 38/39, 57/58, 77/78),
// the recipmul divPow10-320 kernel and its fixed-k entries, the 320/160 MG
// divide (with the crafted add-back / all-ones-limb cases) and isqrt_320.
//
// A port of Swift's TestU320: the same ten tests, SplitMix seeds and draw order,
// so the bite-check failure counts compare with Swift's and C's. Each check
// counts its failures (as Swift's #expect does) and the test fails at the end
// with the count.

use num_bigint::BigUint;

use crate::primitive::*;

type BI = BigUint;

/// Deterministic test RNG (SplitMix64), so a failure reproduces.
struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Failure counter: Swift's #expect semantics (record and continue).
#[derive(Default)]
struct Check {
    failures: u64,
    shown: Vec<String>,
}

impl Check {
    fn expect(&mut self, ok: bool, what: impl FnOnce() -> String) {
        if !ok {
            self.failures += 1;
            if self.shown.len() < 10 {
                self.shown.push(what());
            }
        }
    }

    fn done(self, name: &str) {
        println!("{name}: {} failures", self.failures);
        assert!(
            self.failures == 0,
            "{name}: {} failures, first: {:#?}",
            self.failures,
            self.shown
        );
    }
}

// MARK: - BI <-> U320 helpers

fn ten(k: i64) -> BI {
    BI::from(10u32).pow(k as u32)
}

fn one() -> BI {
    BI::from(1u32)
}

fn zero() -> BI {
    BI::from(0u32)
}

fn two320() -> BI {
    one() << 320usize
}

fn bi(x: U320) -> BI {
    let limbs = [
        x.dw0 as u64,
        x.dw1 as u64,
        x.dw2 as u64,
        x.dw3 as u64,
        x.dw4 as u64,
    ];
    BI::from_slice(
        &limbs
            .iter()
            .flat_map(|l| [*l as u32, (*l >> 32) as u32])
            .collect::<Vec<u32>>(),
    )
}

fn bi192(x: U192) -> BI {
    bi(U320::from_u192(x))
}

fn u320(x: &BI) -> U320 {
    assert!(x.bits() <= 320, "u320: out of range");
    let d = x.to_u64_digits();
    let limb = |i: usize| if i < d.len() { d[i] as i64 } else { 0 };
    U320::new(limb(0), limb(1), limb(2), limb(3), limb(4))
}

fn u192(x: &BI) -> U192 {
    u320(x).to_u192()
}

fn bit_len(x: &BI) -> i64 {
    x.bits() as i64
}

/// A uniformly random value of exactly `bits` bits (bits >= 1), or 0 for bits 0.
fn random_bits(rng: &mut SplitMix, bits: i64) -> BI {
    if bits == 0 {
        return zero();
    }
    let mut r = zero();
    let mut have = 0;
    while have < bits {
        r = (r << 64usize) + BI::from(rng.next());
        have += 64;
    }
    r >>= (have - bits) as usize;
    let top = one() << ((bits - 1) as usize);
    if r < top { r + top } else { r }
}

/// A random value below `max` (max > 0).
fn random_below(rng: &mut SplitMix, max: &BI) -> BI {
    let r = random_bits(rng, bit_len(max) + 64);
    r % max
}

fn expected_residue(r: &BI, d: &BI) -> Residue {
    if *r == zero() {
        return RESIDUE_EXACT;
    }
    let r2 = r << 1usize;
    if r2 < *d {
        RESIDUE_LT_HALF
    } else if r2 == *d {
        RESIDUE_HALF
    } else {
        RESIDUE_GT_HALF
    }
}

fn signum(o: core::cmp::Ordering) -> i64 {
    o as i64
}

// MARK: - arithmetic

#[test]
fn add_sub_shifts_compare() {
    let mut rng = SplitMix(1);
    let mut c = Check::default();
    for _ in 0..5000 {
        let ab = (rng.next() % 320) as i64;
        let a = random_bits(&mut rng, ab);
        let bb = (rng.next() % 320) as i64;
        let b = random_bits(&mut rng, bb);
        let (hi, lo) = if a >= b { (&a, &b) } else { (&b, &a) };
        if (hi + lo) < two320() {
            c.expect(bi(add_320_320x320(u320(hi), u320(lo))) == hi + lo, || {
                format!("add {hi} {lo}")
            });
        }
        c.expect(bi(sub_320_320x320(u320(hi), u320(lo))) == hi - lo, || {
            format!("sub {hi} {lo}")
        });
        c.expect(
            cmp_int_320x320(u320(&a), u320(&b)) == signum(a.cmp(&b)),
            || format!("cmp {a} {b}"),
        );
        c.expect(bitLen_int_320(u320(&a)) == bit_len(&a), || {
            format!("bitLen {a}")
        });
        let n = (rng.next() % 320) as i64;
        c.expect(bi(shr_320_320(u320(&a), n)) == (&a >> n as usize), || {
            format!("shr {a} {n}")
        });
        if bit_len(&a) + n <= 320 {
            c.expect(bi(shl_320_320(u320(&a), n)) == (&a << n as usize), || {
                format!("shl {a} {n}")
            });
        }
        let low = (rng.next() % 321) as i64;
        let want = (low > 0) && ((&a % (one() << low as usize)) != zero());
        c.expect(lowBitsNonZero_320(u320(&a), low) == want, || {
            format!("lowBitsNonZero {a} n={low}")
        });
    }
    c.done("add_sub_shifts_compare");
}

#[test]
fn multiplies() {
    let mut rng = SplitMix(2);
    let mut c = Check::default();
    let all1 = (one() << 160usize) - one();
    let all1w = two320() - one();
    let mut pairs: Vec<(BI, BI)> = vec![
        (all1.clone(), all1.clone()),
        (zero(), all1.clone()),
        (one(), all1.clone()),
    ];
    for _ in 0..4000 {
        let ab = (rng.next() % 161) as i64;
        let a = random_bits(&mut rng, ab);
        let bb = (rng.next() % 161) as i64;
        let b = random_bits(&mut rng, bb);
        pairs.push((a, b));
    }
    for (a, b) in &pairs {
        c.expect(bi(mul_320_192x192(u192(a), u192(b))) == a * b, || {
            format!("mul192 {a} {b}")
        });
    }
    let mut wide: Vec<(BI, BI)> = vec![
        (all1w.clone(), all1w.clone()),
        (all1w.clone(), one()),
        (zero(), all1w.clone()),
    ];
    for _ in 0..4000 {
        let ab = (rng.next() % 321) as i64;
        let a = random_bits(&mut rng, ab);
        let bb = (rng.next() % 321) as i64;
        let b = random_bits(&mut rng, bb);
        wide.push((a, b));
    }
    for (a, b) in &wide {
        let (lo, hi) = mulWide_640_320x320(u320(a), u320(b));
        c.expect((bi(hi) << 320usize) + bi(lo) == a * b, || {
            format!("mulWide {a} {b}")
        });
    }
    // mul_320_320x64 (exp's n * ln10): random 320-bit x, one-limb y, fitting.
    for _ in 0..4000 {
        let y = rng.next() >> (rng.next() % 64);
        let xb = (rng.next() % 321) as i64;
        let x = random_bits(&mut rng, xb);
        if (&x * y) < two320() {
            c.expect(bi(mul_320_320x64(u320(&x), y as i64)) == &x * y, || {
                format!("mul64 {x} {y}")
            });
        }
    }
    c.done("multiplies");
}

// MARK: - powers of ten (D-4), every k

#[test]
fn mul_pow10_every_k_and_width_class() {
    let mut rng = SplitMix(3);
    let mut c = Check::default();
    for k in 0..=96 {
        let p = ten(k);
        c.expect(bi(mulPow10_320(U320::from_dw0(1), k)) == p, || {
            format!("10^{k}")
        });
        // The largest x whose product still fits, and random x below it, of
        // every limb length that fits.
        let max_x = (two320() - one()) / &p;
        let mut xs: Vec<BI> = vec![zero(), one(), max_x.clone(), &max_x / ten(1)];
        for _ in 0..60 {
            xs.push(random_below(&mut rng, &(&max_x + one())));
        }
        for bits in [
            1, 63, 64, 65, 127, 128, 129, 160, 191, 192, 193, 255, 256, 257,
        ] {
            if bits <= bit_len(&max_x) {
                let x = random_bits(&mut rng, bits);
                if x <= max_x {
                    xs.push(x);
                }
            }
        }
        for x in &xs {
            c.expect(bi(mulPow10_320(u320(x), k)) == x * &p, || {
                format!("x={x} k={k}")
            });
        }
    }
    c.done("mul_pow10_every_k_and_width_class");
}

#[test]
fn digit_len_and_compares_every_k() {
    let mut rng = SplitMix(4);
    let mut c = Check::default();
    c.expect(digitLen_320(U320::zero()) == 0, || "digitLen 0".into());
    for k in 0..=96 {
        let p = ten(k);
        c.expect(digitLen_320(u320(&p)) == k + 1, || format!("10^{k}"));
        if k > 0 {
            c.expect(digitLen_320(u320(&(&p - one()))) == k, || {
                format!("10^{k}-1")
            });
        }
        c.expect(cmp_int_320_pow10(u320(&p), k) == 0, || {
            format!("cmp 10^{k}")
        });
        c.expect(cmp_int_320_pow10(u320(&(&p + one())), k) == 1, || {
            format!("cmp 10^{k}+1")
        });
        if k > 0 {
            c.expect(cmp_int_320_pow10(u320(&(&p - one())), k) == -1, || {
                format!("cmp 10^{k}-1")
            });
        }
        // A value above 10^k whose extra width sits in limbs 10^k doesn't use.
        for bits in [65, 129, 193, 257, 320] {
            if bits > bit_len(&p) {
                let x = random_bits(&mut rng, bits);
                c.expect(cmp_int_320_pow10(u320(&x), k) == 1, || {
                    format!("cmp wide {x} k={k}")
                });
            }
        }
    }
    for _ in 0..5000 {
        let xb = (rng.next() % 321) as i64;
        let x = random_bits(&mut rng, xb);
        let want = if x == zero() {
            0
        } else {
            x.to_string().len() as i64
        };
        c.expect(digitLen_320(u320(&x)) == want, || format!("digitLen {x}"));
    }
    c.expect(digitLen_320(u320(&(two320() - one()))) == 97, || {
        "digitLen 2^320-1".into()
    });
    c.done("digit_len_and_compares_every_k");
}

#[test]
fn residues_against_pow10_and_divisor() {
    let mut rng = SplitMix(5);
    let mut c = Check::default();
    for p in 0..=48 {
        let d = ten(p);
        let mut rems: Vec<BI> = vec![zero(), &d - one()];
        if p > 0 {
            let half = &d / BI::from(2u32);
            rems.extend([one(), &half - one(), half.clone(), &half + one()]);
        }
        for _ in 0..50 {
            rems.push(random_below(&mut rng, &d));
        }
        for r in rems.iter().filter(|r| **r < d) {
            c.expect(
                residueFromRemainderPow10_320(u320(r), p) == expected_residue(r, &d),
                || format!("p={p} r={r}"),
            );
        }
    }
    for _ in 0..5000 {
        let db = (rng.next() % 318) as i64 + 1;
        let d = random_bits(&mut rng, db);
        let mut r = random_below(&mut rng, &d);
        if rng.next() % 4 == 0 {
            r = &d / BI::from(2u32);
        }
        c.expect(
            residueFromRemainderDivisor_320(u320(&r), u320(&d)) == expected_residue(&r, &d),
            || format!("d={d} r={r}"),
        );
    }
    c.done("residues_against_pow10_and_divisor");
}

// MARK: - recipmul divPow10-320

fn check_div_pow10(c: &mut Check, x: &BI, k: i64) {
    let g = divPow10_q320res_320_recipmul(u320(x), k);
    let d = ten(k);
    c.expect(bi(g.quot()) == x / &d, || format!("quot x={x} k={k}"));
    c.expect(g.residue == expected_residue(&(x % &d), &d), || {
        format!("residue x={x} k={k}")
    });
    // The fixed-k entries equal the general kernel.
    let fixed = match k {
        48 => Some(divPow10_q320res_320_recipmul_48(u320(x))),
        47 => Some(divPow10_q320res_320_recipmul_47(u320(x))),
        1 => Some(divPow10_q320res_320_recipmul_1(u320(x))),
        _ => None,
    };
    if let Some(f) = fixed {
        c.expect((f.quot() == g.quot()) && (f.residue == g.residue), || {
            format!("fixed-k {k} x={x}")
        });
    }
}

#[test]
fn recipmul_boundary_and_random_every_k() {
    let mut rng = SplitMix(6);
    let mut c = Check::default();
    let x_hi = ten(96) - one();
    for k in 1..=96 {
        let d = ten(k);
        let half = &d / BI::from(2u32);
        let mut xs: Vec<BI> = vec![
            zero(),
            one(),
            &d - one(),
            d.clone(),
            &d + one(),
            half.clone(),
            &half + one(),
            x_hi.clone(),
            &x_hi - one(),
            &x_hi - &half,
        ];
        for _ in 0..40 {
            let b = random_below(&mut rng, &ten(96 - k));
            let bd = &b * &d;
            xs.extend([
                bd.clone(),
                &bd + &half,
                &bd + &half - one(),
                &bd + &half + one(),
                &bd + &d - one(),
            ]);
        }
        for _ in 0..200 {
            xs.push(random_below(&mut rng, &ten(96)));
        }
        for x in xs.iter().filter(|x| **x <= x_hi) {
            check_div_pow10(&mut c, x, k);
        }
    }
    c.done("recipmul_boundary_and_random_every_k");
}

#[test]
fn recipmul_stripped_bits_sticky() {
    // A remainder of 2^j, j < k - 1, lies wholly in the bits the kernel strips,
    // so only the sticky bit distinguishes it from an exact quotient.
    let mut c = Check::default();
    let pow10_96 = ten(96);
    for k in 2..=96 {
        let d = ten(k);
        for cf in [0i64, 1, 7, 12345] {
            let base = BI::from(cf as u64) * &d;
            for j in 0..(k - 1) {
                let x = &base + (one() << j);
                if x >= pow10_96 {
                    continue;
                }
                check_div_pow10(&mut c, &x, k);
            }
        }
    }
    c.done("recipmul_stripped_bits_sticky");
}

#[test]
fn div_pow10_wrappers() {
    let mut c = Check::default();
    let x = u320(&(ten(96) - one()));
    c.expect(divPow10_q320res(x, 0).quot() == x, || "k=0 quot".into());
    c.expect(divPow10_q320res(x, 0).residue == RESIDUE_EXACT, || {
        "k=0 residue".into()
    });
    let far = divPow10_checked_q320res(x, 200);
    c.expect(
        far.quot().is_zero() && (far.residue == RESIDUE_LT_HALF),
        || "far".into(),
    );
    c.expect(
        divPow10_checked_q320res(U320::zero(), 200).residue == RESIDUE_EXACT,
        || "far zero".into(),
    );
    c.expect(
        divPow10_checked_q320res(x, 96).residue == RESIDUE_GT_HALF,
        || "k=96".into(),
    );
    c.expect(
        divPow10_q320res(U320::from_dw0(1250), 2).residue == RESIDUE_HALF,
        || "1250/100".into(),
    );
    c.done("div_pow10_wrappers");
}

// MARK: - 320 / 160 MG divide

fn check_div(c: &mut Check, x: &BI, y: &BI) {
    let g = divRem_320_160_mg(u320(x), u192(y));
    c.expect(bi(g.quot()) == x / y, || format!("quot x={x} y={y}"));
    c.expect(bi192(g.rem()) == x % y, || format!("rem x={x} y={y}"));
}

#[test]
fn div_rem_320_160_random() {
    let mut rng = SplitMix(160);
    let mut c = Check::default();
    let ones: [u64; 5] = [0, 1, u64::MAX, u64::MAX - 1, 1 << 63];
    for _ in 0..6000 {
        let bits = (rng.next() % 160) as i64 + 1;
        // random_bits sets the top bit, so every y is exactly `bits` wide.
        let y = random_bits(&mut rng, bits);
        // Quotients with all-ones / boundary limbs drive the add-back and the
        // n2:n1 == d1:d0 paths.
        let mut qv = zero();
        for _ in 0..5 {
            let l = if (rng.next() & 1) == 0 {
                ones[(rng.next() % ones.len() as u64) as usize]
            } else {
                rng.next()
            };
            qv = (qv << 64usize) + BI::from(l);
        }
        let r = random_below(&mut rng, &y);
        let prod = &qv * &y + &r;
        if prod < two320() {
            check_div(&mut c, &prod, &y);
        }
        let xb = (rng.next() % 320) as i64 + 1;
        let x = random_bits(&mut rng, xb);
        check_div(&mut c, &x, &y);
        let eb = (rng.next() % 160) as i64 + 1;
        let exact = &y * random_bits(&mut rng, eb);
        if exact < two320() {
            check_div(&mut c, &exact, &y);
        }
    }
    check_div(&mut c, &(two320() - one()), &((one() << 160usize) - one()));
    check_div(&mut c, &(two320() - one()), &one());
    check_div(&mut c, &zero(), &BI::from(7u32));
    c.done("div_rem_320_160_random");
}

// The add-back and the n2:n1 == d1:d0 paths need a three-limb divisor
// (129-160 bits) and numerators random inputs reach with probability ~2^-63,
// so build them in normalized space: yn has its top bit set and `shift` zero
// low bits (ported from Swift/Zig).
#[test]
fn div_rem_320_160_add_back_and_all_ones_limb() {
    let mut rng = SplitMix(3);
    let mut c = Check::default();
    let two64 = one() << 64usize;
    let (mut add_back, mut all_ones) = (0, 0);
    for t in 0..20000 {
        let bits = 129 + (rng.next() % 32) as i64;
        let shift = (192 - bits) as usize; // 32..63
        let mut yn = random_bits(&mut rng, 192); // top bit set
        yn = &yn - (&yn % (one() << shift)); // clear the low `shift` bits
        let y = &yn >> shift;
        let top = &yn - (&yn % &two64); // the two limbs DIV3BY2 sees
        let mut xn: BI;
        if t % 2 == 0 {
            // Exact multiple of the top limbs + a small tail: the estimate is
            // one too large once the low limb is subtracted.
            let q = random_bits(&mut rng, 128) >> (rng.next() % 64) as usize;
            xn = q * &top + BI::from(rng.next());
            add_back += 1;
        } else {
            // Remainder = yn - eps (eps below the low limb) brought down one
            // limb: its top two limbs equal the divisor's.
            let low_limb = &yn % &two64;
            let eps_range = &low_limb >> shift;
            let eps = if eps_range > zero() {
                random_below(&mut rng, &eps_range)
            } else {
                zero()
            } << shift;
            let a = BI::from(rng.next());
            let b = BI::from(rng.next() & 0xFF);
            xn = ((&yn - eps) << 64usize) + a + b * (&yn << 128usize);
            all_ones += 1;
        }
        xn = &xn - (&xn % (one() << shift)); // clear the low `shift` bits
        let xs = &xn >> shift;
        if xs >= two320() {
            continue;
        }
        check_div(&mut c, &xs, &y);
    }
    assert!((add_back > 0) && (all_ones > 0));
    c.done("div_rem_320_160_add_back_and_all_ones_limb");
}

// MARK: - isqrt_320

fn check_sqrt(c: &mut Check, r: &BI) {
    let s = bi192(isqrt_320(u320(r)));
    c.expect(&s * &s <= *r, || format!("s^2 > r for r={r}"));
    let s1 = &s + one();
    c.expect(&s1 * &s1 > *r, || format!("(s+1)^2 <= r for r={r}"));
}

#[test]
fn isqrt320() {
    let mut rng = SplitMix(96);
    let mut c = Check::default();
    for i in 0..5000usize {
        let rb = (rng.next() % 320) as i64 + 1;
        let r = random_bits(&mut rng, rb);
        check_sqrt(&mut c, &r);
        // Perfect squares and their neighbours.
        let s = random_bits(&mut rng, 160) >> (i % 160);
        let sq = &s * &s;
        c.expect(bi192(isqrt_320(u320(&sq))) == s, || format!("sqrt {sq}"));
        if sq > zero() {
            c.expect(bi192(isqrt_320(u320(&(&sq - one())))) == &s - one(), || {
                format!("sqrt {sq}-1")
            });
        }
        c.expect(bi192(isqrt_320(u320(&(&sq + (&s << 1usize))))) == s, || {
            format!("sqrt {sq}+2s")
        });
    }
    for r in [
        zero(),
        one(),
        BI::from(2u32),
        BI::from(3u32),
        BI::from(4u32),
        ten(96) - one(),
        two320() - one(),
        (one() << 128usize) - one(),
        one() << 128usize,
    ] {
        check_sqrt(&mut c, &r);
    }
    c.done("isqrt320");
}
