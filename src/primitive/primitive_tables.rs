// Shared read-only power-of-ten table (PrimitiveLayer.md §4.5, D16) as a single
// flat signed-i64 limb array, lo first (D23/D28) — byte-identical to the C / JVM
// / Swift ports so one table generator emits every core. The table is laid out
// in two stride regions, concatenated:
//   • 10^0 .. 10^38 as U128 (lo, hi) pairs   → offset (p << 1),          0..77
//   • 10^39 .. 10^77 as U256 (dw0..dw3) quads → offset 78 + ((p-39) << 2), 78..233
// then POW5_64 (5^0..5^13) folded into the tail at 234..247, padded to 256 so a
// single `& 0xFF` (POW10_BCE) on any limb index proves it in-bounds (BCE). The
// store is 16-byte aligned so a (lo, hi) pair loads as one 128-bit access.
// Core reads only the dword surface (pow10_128_dw0/_dw1, pow10_256_dw0..3,
// pow5_64); Primitive composes whole values from those accessors.

use super::u128::U128;
use super::u128_arith::{cmp_int_128x128, fromLoHi_128_64x64};

pub(crate) const MASK16L: u64 = 0x0000_0000_0000_FFFF;
pub(crate) const MASK32L: u64 = 0x0000_0000_FFFF_FFFF;
pub(crate) const MASK48L: u64 = 0x0000_FFFF_FFFF_FFFF;
pub(crate) const MASK54L: u64 = 0x003F_FFFF_FFFF_FFFF;

// Whole-table BCE mask: the store is 256 longs, so masking any limb index with
// 0xFF proves 0 <= idx < 256 to the optimizer. Valid indices never exceed 247.
pub(crate) const POW10_BCE: i64 = 0xFF;

// Offset (in longs) where the 4-limb (U256) region begins: 39 two-limb pairs.
pub(crate) const POW10_QUAD_BASE: i64 = 78;

// Offset (in longs) of the POW5_64 region (5^0..5^13) folded into the tail.
pub(crate) const POW5_64_BASE: i64 = 234;

// MARK: - Storage (16-byte aligned for single-`ldp` pair loads)

#[repr(align(16))]
pub(crate) struct Pow10Storage {
    pub(crate) dw: [i64; 256],
}

// MARK: - Table

#[rustfmt::skip]
pub(in crate::primitive) static POW10: Pow10Storage = Pow10Storage {
    dw: [
        // --- Region A: 10^0 .. 10^38 as U128 (lo, hi) pairs, offset (p << 1) ---
        0x1, 0, // 10^0
        0xA, 0, // 10^1
        0x64, 0, // 10^2
        0x3E8, 0, // 10^3
        0x2710, 0, // 10^4
        0x186A0, 0, // 10^5
        0xF4240, 0, // 10^6
        0x989680, 0, // 10^7
        0x5F5E100, 0, // 10^8
        0x3B9ACA00, 0, // 10^9
        0x2540BE400, 0, // 10^10
        0x174876E800, 0, // 10^11
        0xE8D4A51000, 0, // 10^12
        0x9184E72A000, 0, // 10^13
        0x5AF3107A4000, 0, // 10^14
        0x38D7EA4C68000, 0, // 10^15
        0x2386F26FC10000, 0, // 10^16
        0x16345785D8A0000, 0, // 10^17
        0xDE0B6B3A7640000, 0, // 10^18
        0x8AC7230489E80000u64 as i64, 0, // 10^19
        0x6BC75E2D63100000, 0x5, // 10^20
        0x35C9ADC5DEA00000, 0x36, // 10^21
        0x19E0C9BAB2400000, 0x21E, // 10^22
        0x2C7E14AF6800000, 0x152D, // 10^23
        0x1BCECCEDA1000000, 0xD3C2, // 10^24
        0x161401484A000000, 0x84595, // 10^25
        0xDCC80CD2E4000000u64 as i64, 0x52B7D2, // 10^26
        0x9FD0803CE8000000u64 as i64, 0x33B2E3C, // 10^27
        0x3E25026110000000, 0x204FCE5E, // 10^28
        0x6D7217CAA0000000, 0x1431E0FAE, // 10^29
        0x4674EDEA40000000, 0xC9F2C9CD0, // 10^30
        0xC0914B2680000000u64 as i64, 0x7E37BE2022, // 10^31
        0x85ACEF8100000000u64 as i64, 0x4EE2D6D415B, // 10^32
        0x38C15B0A00000000, 0x314DC6448D93, // 10^33
        0x378D8E6400000000, 0x1ED09BEAD87C0, // 10^34
        0x2B878FE800000000, 0x13426172C74D82, // 10^35
        0xB34B9F1000000000u64 as i64, 0xC097CE7BC90715, // 10^36
        0xF436A000000000, 0x785EE10D5DA46D9, // 10^37
        0x98A224000000000, 0x4B3B4CA85A86C47A, // 10^38
        // --- Region B: 10^39 .. 10^77 as U256 (dw0..dw3) quads, offset 78 + ((p-39) << 2) ---
        0x5F65568000000000, 0xF050FE938943ACC4u64 as i64, 0x2, 0, // 10^39
        0xB9F5610000000000u64 as i64, 0x6329F1C35CA4BFAB, 0x1D, 0, // 10^40
        0x4395CA0000000000, 0xDFA371A19E6F7CB5u64 as i64, 0x125, 0, // 10^41
        0xA3D9E40000000000u64 as i64, 0xBC627050305ADF14u64 as i64, 0xB7A, 0, // 10^42
        0x6682E80000000000, 0x5BD86321E38CB6CE, 0x72CB, 0, // 10^43
        0x11D100000000000, 0x9673DF52E37F2410u64 as i64, 0x47BF1, 0, // 10^44
        0xB22A00000000000, 0xE086B93CE2F768A0u64 as i64, 0x2CD76F, 0, // 10^45
        0x6F5A400000000000, 0xC5433C60DDAA1640u64 as i64, 0x1C06A5E, 0, // 10^46
        0x5986800000000000, 0xB4A05BC8A8A4DE84u64 as i64, 0x118427B3, 0, // 10^47
        0x7F41000000000000, 0xE4395D69670B12B, 0xAF298D05, 0, // 10^48
        0xF88A000000000000u64 as i64, 0x8EA3DA61E066EBB2u64 as i64, 0x6D79F8232, 0, // 10^49
        0xB564000000000000u64 as i64, 0x926687D2C40534FDu64 as i64, 0x446C3B15F9, 0, // 10^50
        0x15E8000000000000, 0xB8014E3BA83411E9u64 as i64, 0x2AC3A4EDBBF, 0, // 10^51
        0xDB10000000000000u64 as i64, 0x300D0E549208B31A, 0x1ABA4714957D, 0, // 10^52
        0x8EA0000000000000u64 as i64, 0xE0828F4DB456FF0Cu64 as i64, 0x10B46C6CDD6E3, 0, // 10^53
        0x9240000000000000u64 as i64, 0xC51999090B65F67Du64 as i64, 0xA70C3C40A64E6, 0, // 10^54
        0xB680000000000000u64 as i64, 0xB2FFFA5A71FBA0E7u64 as i64, 0x6867A5A867F103, 0, // 10^55
        0x2100000000000000, 0xFDFFC78873D4490Du64 as i64, 0x4140C78940F6A24, 0, // 10^56
        0x4A00000000000000, 0xEBFDCB54864ADA83u64 as i64, 0x28C87CB5C89A2571, 0, // 10^57
        0xE400000000000000u64 as i64, 0x37E9F14D3EEC8920, 0x97D4DF19D6057673u64 as i64, 0x1, // 10^58
        0xE800000000000000u64 as i64, 0x2F236D04753D5B48, 0xEE50B7025C36A080u64 as i64, 0xF, // 10^59
        0x1000000000000000, 0xD762422C946590D9u64 as i64, 0x4F2726179A224501, 0x9F, // 10^60
        0xA000000000000000u64 as i64, 0x69D695BDCBF7A87A, 0x17877CEC0556B212, 0x639, // 10^61
        0x4000000000000000, 0x2261D969F7AC94CA, 0xEB4AE1383562F4B8u64 as i64, 0x3E3A, // 10^62
        0x8000000000000000u64 as i64, 0x57D27E23ACBDCFE6, 0x30ECCC3215DD8F31, 0x26E4D, // 10^63
        0, 0x6E38ED64BF6A1F01, 0xE93FF9F4DAA797EDu64 as i64, 0x184F03, // 10^64
        0, 0x4E3945EF7A25360A, 0x1C7FC3908A8BEF46, 0xF31627, // 10^65
        0, 0xE3CBB5AC5741C64, 0x1CFDA3A5697758BF, 0x97EDD87, // 10^66
        0, 0x8E5F518BB6891BE8u64 as i64, 0x21E864761EA97776, 0x5EF4A747, // 10^67
        0, 0x8FB92F75215B1710u64 as i64, 0x5313EC9D329EAAA1, 0x3B58E88C7, // 10^68
        0, 0x9D3BDA934D8EE6A0u64 as i64, 0x3EC73E23FA32AA4F, 0x25179157C9, // 10^69
        0, 0x245689C107950240, 0x73C86D67C5FAA71C, 0x172EBAD6DDC, // 10^70
        0, 0x6B61618A4BD21680, 0x85D4460DBBCA8719u64 as i64, 0xE7D34C64A9C, // 10^71
        0, 0x31CDCF66F634E100, 0x3A4ABC8955E946FE, 0x90E40FBEEA1D, // 10^72
        0, 0xF20A1A059E10CA00u64 as i64, 0x46EB5D5D5B1CC5ED, 0x5A8E89D752524, // 10^73
        0, 0x746504382CA7E400, 0xC531A5A58F1FBB4Bu64 as i64, 0x3899162693736A, // 10^74
        0, 0x8BF22A31BE8EE800u64 as i64, 0xB3F07877973D50F2u64 as i64, 0x235FADD81C2822B, // 10^75
        0, 0x7775A5F171951000, 0x764B4ABE8652979, 0x161BCCA7119915B5, // 10^76
        0, 0xAA987B6E6FD2A000u64 as i64, 0x49EF0EB713F39EBE, 0xDD15FE86AFFAD912u64 as i64, // 10^77
        // --- Tail: POW5_64 (5^0..5^13) at offsets 234..247, then 8 zero pads to 256 ---
        1, 5, 25, 125, // 5^0..5^3
        625, 3_125, 15_625, 78_125, // 5^4..5^7
        390_625, 1_953_125, 9_765_625, 48_828_125, // 5^8..5^11
        244_140_625, 1_220_703_125, // 5^12..5^13
        0, 0, 0, 0, // (padding)
        0, 0, 0, 0, // (padding)
    ],
};

// MARK: - Read surface

// Region A — 10^p (p <= 38) as a (lo, hi) pair at flat offset (p << 1). The
// final index is masked with POW10_BCE so the read is provably in-bounds.
#[inline(always)]
pub(crate) fn pow10_128_dw0(p: i64) -> i64 {
    verify!("", p <= 38);
    POW10.dw[((p << 1) & POW10_BCE) as usize]
}
#[inline(always)]
pub(crate) fn pow10_128_dw1(p: i64) -> i64 {
    verify!("", p <= 38);
    POW10.dw[(((p << 1) | 1) & POW10_BCE) as usize]
}

// Region B — 10^(39+i) as a (dw0..dw3) quad at flat offset POW10_QUAD_BASE + (i << 2).
#[inline(always)]
pub(crate) fn pow10_256_dw0(i: i64) -> i64 {
    POW10.dw[((POW10_QUAD_BASE + (i << 2)) & POW10_BCE) as usize]
}
#[inline(always)]
pub(crate) fn pow10_256_dw1(i: i64) -> i64 {
    POW10.dw[((POW10_QUAD_BASE + (i << 2) + 1) & POW10_BCE) as usize]
}
#[inline(always)]
pub(crate) fn pow10_256_dw2(i: i64) -> i64 {
    POW10.dw[((POW10_QUAD_BASE + (i << 2) + 2) & POW10_BCE) as usize]
}
#[inline(always)]
pub(crate) fn pow10_256_dw3(i: i64) -> i64 {
    POW10.dw[((POW10_QUAD_BASE + (i << 2) + 3) & POW10_BCE) as usize]
}

// POW5_64 region — 5^p (p <= 13) as a single i64 limb at flat offset
// POW5_64_BASE + p (5^13 < 2^31, so the sign bit is always clear).
#[inline(always)]
pub(crate) fn pow5_64(p: i64) -> i64 {
    verify!("", p <= 13);
    POW10.dw[((POW5_64_BASE + p) & POW10_BCE) as usize]
}

// Whole-value 10^p as a U128, composed from the dword accessors. Mirrors the
// Java/Kotlin pow10U128; the optimizer fuses the two aligned loads into one ldp.
#[inline(always)]
pub(crate) fn pow10U128(p: i64) -> U128 {
    fromLoHi_128_64x64(pow10_128_dw0(p), pow10_128_dw1(p))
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
