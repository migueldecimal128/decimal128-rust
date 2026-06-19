// Shared read-only power-of-ten table (PrimitiveLayer.md §4.5, D16). 10^0..10^77
// is held in one `[u128; 128]` store laid out in two regions:
//   • 10^0 .. 10^38  -> one u128 each, at index p                  (0..38)
//   • 10^39 .. 10^77 -> a (lo128, hi128) pair per U256 value,       (39..116)
//                       at index POW10_QUAD_BASE + ((p - 39) << 1)
// 117 entries round up to 128 so a single `& 0x7F` (POW10_BCE) on any index
// proves it in-bounds (BCE). Native `u128` is 16-byte aligned, so a whole element
// loads as a single 128-bit access with no `#[repr(align)]` wrapper. The 5^0..5^13
// row lives in a small separate `i64` store (POW5_64). Core reads only the dword
// surface (pow10_128_dw0/_dw1, pow10_256_dw0..3, pow5_64); Primitive composes whole
// values from those accessors. SWIFT-PARITY: matches the Swift port's native-u128
// storage; the C / JVM ports keep the flat-i64 form.

use super::u128::U128;
use super::u128_arith::cmp_int_128x128;

pub(crate) const MASK16L: u64 = 0x0000_0000_0000_FFFF;
pub(crate) const MASK32L: u64 = 0x0000_0000_FFFF_FFFF;
pub(crate) const MASK48L: u64 = 0x0000_FFFF_FFFF_FFFF;
pub(crate) const MASK54L: u64 = 0x003F_FFFF_FFFF_FFFF;

// Whole-table BCE mask: the store is 128 elements, so masking any index with 0x7F
// proves 0 <= idx < 128. Valid indices never exceed 116, so the mask is a no-op.
pub(crate) const POW10_BCE: i64 = 0x7F;

// Index where the U256 (lo128, hi128) pair region begins: right after the 39
// single-u128 entries for 10^0..10^38.
pub(crate) const POW10_QUAD_BASE: i64 = 39;

// BCE mask for the 16-element POW5_64 store (5^0..5^13).
pub(crate) const POW5_BCE: i64 = 0xF;

// MARK: - Table (native u128 -> 16-byte aligned, single-load elements)

#[rustfmt::skip]
pub(in crate::primitive) static POW10: [u128; 128] = [
    // Region A: 10^0..10^38, one u128 per value at index p
    1, // 10^0
    10, // 10^1
    100, // 10^2
    1000, // 10^3
    10000, // 10^4
    100000, // 10^5
    1000000, // 10^6
    10000000, // 10^7
    100000000, // 10^8
    1000000000, // 10^9
    10000000000, // 10^10
    100000000000, // 10^11
    1000000000000, // 10^12
    10000000000000, // 10^13
    100000000000000, // 10^14
    1000000000000000, // 10^15
    10000000000000000, // 10^16
    100000000000000000, // 10^17
    1000000000000000000, // 10^18
    10000000000000000000, // 10^19
    100000000000000000000, // 10^20
    1000000000000000000000, // 10^21
    10000000000000000000000, // 10^22
    100000000000000000000000, // 10^23
    1000000000000000000000000, // 10^24
    10000000000000000000000000, // 10^25
    100000000000000000000000000, // 10^26
    1000000000000000000000000000, // 10^27
    10000000000000000000000000000, // 10^28
    100000000000000000000000000000, // 10^29
    1000000000000000000000000000000, // 10^30
    10000000000000000000000000000000, // 10^31
    100000000000000000000000000000000, // 10^32
    1000000000000000000000000000000000, // 10^33
    10000000000000000000000000000000000, // 10^34
    100000000000000000000000000000000000, // 10^35
    1000000000000000000000000000000000000, // 10^36
    10000000000000000000000000000000000000, // 10^37
    100000000000000000000000000000000000000, // 10^38
    // Region B: 10^39..10^77 as (lo128, hi128) pairs at POW10_QUAD_BASE + ((p-39) << 1)
    319435266158123073073250785136463577088, 2, // 10^39 (lo, hi)
    131811359292784559562136384478721867776, 29, // 10^40 (lo, hi)
    297266492165030205231240022491914043392, 293, // 10^41 (lo, hi)
    250405986282794344605403365464994742272, 2938, // 10^42 (lo, hi)
    122083294381374201810411402627569942528, 29387, // 10^43 (lo, hi)
    199985843050926627713990203980394790912, 293873, // 10^44 (lo, hi)
    298446595904573959823029002645106851840, 2938735, // 10^45 (lo, hi)
    262207023678231890523293166996922826752, 29387358, // 10^46 (lo, hi)
    240093668335749660989309417946850787328, 293873587, // 10^47 (lo, hi)
    18960114910927365649471927446130393088, 2938735877, // 10^48 (lo, hi)
    189601149109273656494719274461303930880, 29387358770, // 10^49 (lo, hi)
    194599656488044247630319707454198251520, 293873587705, // 10^50 (lo, hi)
    244584730275750158986324037383141457920, 2938735877055, // 10^51 (lo, hi)
    63870734310932345619618121809037099008, 29387358770557, // 10^52 (lo, hi)
    298424976188384992732806610658602778624, 293873587705571, // 10^53 (lo, hi)
    261990826516342219621069247131882094592, 2938735877055718, // 10^54 (lo, hi)
    237931696716852951967070219296443465728, 29387358770557187, // 10^55 (lo, hi)
    337622765642898738890454548373825388544, 293873587705571876, // 10^56 (lo, hi)
    313686354140541217734174016852339982336, 2938735877055718769, // 10^57 (lo, hi)
    74322239116966006171368701637485920256, 29387358770557187699, // 10^58 (lo, hi)
    62657657327783134786937801511322779648, 293873587705571876992, // 10^59 (lo, hi)
    286294206356892884406003407681459585024, 2938735877055718769921, // 10^60 (lo, hi)
    140683128201421136353037217360450158592, 29387358770557187699218, // 10^61 (lo, hi)
    45701814330457509676873743877428740096, 293873587705571876992184, // 10^62 (lo, hi)
    116735776383636633305362831342519189504, 2938735877055718769921841, // 10^63 (lo, hi)
    146510663073550942663504491129887260672, 29387358770557187699218413, // 10^64 (lo, hi)
    103977163051755572781546481571799760896, 293873587705571876992184134, // 10^65 (lo, hi)
    18924529754740337425340993422692974592, 2938735877055718769921841343, // 10^66 (lo, hi)
    189245297547403374253409934226929745920, 29387358770557187699218413430, // 10^67 (lo, hi)
    191041140869341425217226305110456401920, 293873587705571876992184134305, // 10^68 (lo, hi)
    208999574088721934855390013945722961920, 2938735877055718769921841343055, // 10^69 (lo, hi)
    48301539361588567773652494866620350464, 29387358770557187699218413430556, // 10^70 (lo, hi)
    142733026694947214273150341234435293184, 293873587705571876992184134305561, // 10^71 (lo, hi)
    66200799265718288878004982617280086016, 2938735877055718769921841343055614, // 10^72 (lo, hi)
    321725625736244425316675218741032648704, 29387358770557187699218413430556141, // 10^73 (lo, hi)
    154714955073998081996380720524412583936, 293873587705571876992184134305561419, // 10^74 (lo, hi)
    186020083056226966110308775517052993536, 2938735877055718769921841343055614194, // 10^75 (lo, hi)
    158788995957577343786214718011688878080, 29387358770557187699218413430556141945, // 10^76 (lo, hi)
    226760491892019584008648750389815934976, 293873587705571876992184134305561419454, // 10^77 (lo, hi)
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // padding to 128 (POW10_BCE)
];

#[rustfmt::skip]
pub(in crate::primitive) static POW5_64: [i64; 16] = [
    1, // 5^0
    5, // 5^1
    25, // 5^2
    125, // 5^3
    625, // 5^4
    3125, // 5^5
    15625, // 5^6
    78125, // 5^7
    390625, // 5^8
    1953125, // 5^9
    9765625, // 5^10
    48828125, // 5^11
    244140625, // 5^12
    1220703125, // 5^13
    0, 0, // padding to 16 (POW5_BCE)
];

// MARK: - Read surface

// Region A — 10^p (p <= 38) as one u128 at index p; split into (lo, hi) i64 dwords
// for the core-facing surface. The index is masked with POW10_BCE so the read is
// provably in-bounds (BCE).
#[inline(always)]
pub(crate) fn pow10_128_dw0(p: i64) -> i64 {
    verify!("", p <= 38);
    POW10[(p & POW10_BCE) as usize] as i64
}
#[inline(always)]
pub(crate) fn pow10_128_dw1(p: i64) -> i64 {
    verify!("", p <= 38);
    (POW10[(p & POW10_BCE) as usize] >> 64) as i64
}

// Region B — 10^(39+i) as a (lo128, hi128) pair at POW10_QUAD_BASE + (i << 1).
// dw0/dw1 are the lo128 halves, dw2/dw3 the hi128 halves.
#[inline(always)]
pub(crate) fn pow10_256_dw0(i: i64) -> i64 {
    POW10[((POW10_QUAD_BASE + (i << 1)) & POW10_BCE) as usize] as i64
}
#[inline(always)]
pub(crate) fn pow10_256_dw1(i: i64) -> i64 {
    (POW10[((POW10_QUAD_BASE + (i << 1)) & POW10_BCE) as usize] >> 64) as i64
}
#[inline(always)]
pub(crate) fn pow10_256_dw2(i: i64) -> i64 {
    POW10[((POW10_QUAD_BASE + (i << 1) + 1) & POW10_BCE) as usize] as i64
}
#[inline(always)]
pub(crate) fn pow10_256_dw3(i: i64) -> i64 {
    (POW10[((POW10_QUAD_BASE + (i << 1) + 1) & POW10_BCE) as usize] >> 64) as i64
}

// POW5_64 region — 5^p (p <= 13) as a single i64 limb (5^13 < 2^31, so the sign
// bit is always clear).
#[inline(always)]
pub(crate) fn pow5_64(p: i64) -> i64 {
    verify!("", p <= 13);
    POW5_64[(p & POW5_BCE) as usize]
}

// Whole-value 10^p as a U128 — a direct Region-A element read. Used only by the
// verify carve-out below (debug-only) and POW10_34/_38; non-verify core reads the
// dword surface, so no whole-value table read reaches a hot path. Mirrors the
// Java/Kotlin pow10U128.
#[inline(always)]
pub(crate) fn pow10U128(p: i64) -> U128 {
    U128(POW10[(p & POW10_BCE) as usize])
}

#[inline(always)]
pub(crate) fn POW10_34() -> U128 {
    pow10U128(34)
}
#[inline(always)]
pub(crate) fn POW10_38() -> U128 {
    pow10U128(38)
}

// The FNZ/canonical coefficient bound predicates over 10^34, the seam form of
// Core's `coeff < POW10_34` / `coeff >= POW10_34`.
#[inline(always)]
pub(crate) fn isLt_pow10_34_bool_128(dw0: i64, dw1: i64) -> bool {
    cmp_int_128x128(dw0, dw1, pow10_128_dw0(34), pow10_128_dw1(34)) < 0
}

#[inline(always)]
pub(crate) fn isGe_pow10_34_bool_128(dw0: i64, dw1: i64) -> bool {
    cmp_int_128x128(dw0, dw1, pow10_128_dw0(34), pow10_128_dw1(34)) >= 0
}

// Core's `cmp(coeff, 10^p)` against the POW10 table, both lookups folded into
// Primitive. Returns the cmp_int_128x128 sign code (<0 / 0 / >0).
#[inline(always)]
pub(crate) fn cmp_int_128x128_pow10(dw0: i64, dw1: i64, p: i64) -> i64 {
    cmp_int_128x128(dw0, dw1, pow10_128_dw0(p), pow10_128_dw1(p))
}
