// Moller & Granlund 2011 ("Improved division by invariant integers") reciprocal
// division primitives (tier-1, like barrettStep). Each division STEP estimates a
// quotient word by multiplying the numerator by a precomputed reciprocal v, then
// applies <= 2 compare-subtract corrections -- no hardware divide in the step. One
// 128/64 divide remains in the reciprocal build (vReciprocal_*); a table+Newton build
// would remove even that (MgDivideProductionMigrationWorkOrder.md Section 9).
// Algorithm numbering (M&G): Alg. 3 = single-word reciprocal; Alg. 4 = DIV2BY1 (2-word
// / 1-word); Alg. 5 = DIV3BY2 (3-word / 2-word). GMP symbols: invert_limb, invert_pi1,
// udiv_qrnnd_preinv, udiv_qr_3by2.
//
// In Rust: native u128 carries the 128-bit intermediates exactly; all arithmetic is
// wrapping_* (Swift's & operators).

use super::quot64_rem64::Quot64Rem64;
use super::quot64_rem128::Quot64Rem128;

// --- Single-word reciprocal (M&G Alg. 3, GMP invert_limb) ---

/// Single-word reciprocal `v` of a normalized 1-word divisor `d` (top bit set):
/// `v = floor((2^128 - 1) / d) - 2^64`. The value DIV2BY1 (Alg. 4) consumes.
/// One 128/64 divide. Precondition: `d` normalized (`d >= 2^63`).
#[inline(always)]
pub(crate) fn vReciprocal_64_64_mg(d: i64) -> i64 {
    let d = d as u64;
    let x = 0_u64.wrapping_sub(d).wrapping_sub(1);
    ((((x as u128) << 64) | (u64::MAX as u128)) / (d as u128)) as u64 as i64
}

// --- Two-word reciprocal (extends Alg. 3; GMP invert_pi1) ---

/// Single-word reciprocal `v` of the normalized 2-word divisor `(d1:d0)` (d1's
/// top bit set): extends the Alg. 3 single-word reciprocal of `d1` to the
/// two-word divisor. Returns the value DIV3BY2 (Alg. 5) consumes. One 128/64
/// divide. Precondition: `d1 >= 2^63`.
#[inline(always)]
pub(crate) fn vReciprocal_64_128_mg(d1: i64, d0: i64) -> i64 {
    let d1 = d1 as u64;
    let d0 = d0 as u64;
    let x = 0_u64.wrapping_sub(d1).wrapping_sub(1);
    let mut v = ((((x as u128) << 64) | (u64::MAX as u128)) / (d1 as u128)) as u64;
    let mut p = d1.wrapping_mul(v).wrapping_add(d0);
    if p < d0 {
        v = v.wrapping_sub(1);
        if p >= d1 {
            v = v.wrapping_sub(1);
            p = p.wrapping_sub(d1);
        }
        p = p.wrapping_sub(d1);
    }
    let t = (d0 as u128).wrapping_mul(v as u128);
    let t1 = (t >> 64) as u64;
    let t0 = t as u64;
    p = p.wrapping_add(t1);
    if p < t1 {
        v = v.wrapping_sub(1);
        if p >= d1 && (p > d1 || t0 >= d0) {
            v = v.wrapping_sub(1);
        }
    }
    v as i64
}

// --- 2-by-1 word division (M&G Alg. 4, GMP udiv_qrnnd_preinv) ---

/// Divide the 2-word numerator `(u1:u0)` by the normalized 1-word divisor `d`
/// (top bit set) using the precomputed reciprocal `v`. Requires `u1 < d`.
/// Returns the 64-bit quotient and the `< d` remainder. No hardware divide.
#[inline(always)]
pub(crate) fn divRem_q64r64_128x64x64_v_mg(u1: i64, u0: i64, d: i64, v: i64) -> Quot64Rem64 {
    let u1 = u1 as u64;
    let u0 = u0 as u64;
    let d = d as u64;
    let v = v as u64;
    let prod = (u1 as u128).wrapping_mul(v as u128);
    let p_hi = (prod >> 64) as u64;
    let p_lo = prod as u64;
    let qfull =
        (((p_hi as u128) << 64) | (p_lo as u128)).wrapping_add(((u1 as u128) << 64) | (u0 as u128));
    let mut q = (qfull >> 64) as u64;
    let q0 = qfull as u64;
    q = q.wrapping_add(1);
    let mut r = u0.wrapping_sub(q.wrapping_mul(d));
    if r > q0 {
        q = q.wrapping_sub(1);
        r = r.wrapping_add(d);
    } // estimate one too large
    if r >= d {
        q = q.wrapping_add(1);
        r = r.wrapping_sub(d);
    } // still one short (rare)
    Quot64Rem64::new(q as i64, r as i64)
}

// --- 3-by-2 word division (M&G Alg. 5, GMP udiv_qr_3by2) ---

/// Divide the 3-word numerator `(n2:n1:n0)` by the normalized 2-word divisor
/// `(d1:d0)` using the precomputed reciprocal `v`. Requires `(n2:n1) < (d1:d0)`.
/// Returns the 64-bit quotient and the `< d` 128-bit remainder. No hardware divide.
#[inline(always)]
pub(crate) fn divRem_q64r128_192x128x64_v_mg(
    n2: i64,
    n1: i64,
    n0: i64,
    d1: i64,
    d0: i64,
    v: i64,
) -> Quot64Rem128 {
    let n2 = n2 as u64;
    let n1 = n1 as u64;
    let n0 = n0 as u64;
    let d1 = d1 as u64;
    let d0 = d0 as u64;
    let v = v as u64;
    let d = ((d1 as u128) << 64) | (d0 as u128);

    // (q : q0) = n2*v + (n2 : n1)
    let prod = (n2 as u128).wrapping_mul(v as u128);
    let p_hi = (prod >> 64) as u64;
    let p_lo = prod as u64;
    let qfull =
        (((p_hi as u128) << 64) | (p_lo as u128)).wrapping_add(((n2 as u128) << 64) | (n1 as u128));
    let mut q = (qfull >> 64) as u64;
    let q0 = qfull as u64;

    // rem = (n1 : n0) - (q+1)*d  (low 128 bits exact; true rem < d)
    let n10 = ((n1 as u128) << 64) | (n0 as u128);
    let mut rem = n10
        .wrapping_sub((q as u128).wrapping_mul(d))
        .wrapping_sub(d);
    q = q.wrapping_add(1);

    if (rem >> 64) as u64 >= q0 {
        q = q.wrapping_sub(1);
        rem = rem.wrapping_add(d);
    } // estimate one too large
    if rem >= d {
        q = q.wrapping_add(1);
        rem = rem.wrapping_sub(d);
    } // still one short (rare)
    Quot64Rem128::new(q as i64, rem as u64 as i64, (rem >> 64) as u64 as i64)
}

// --- Divide-free reciprocals (M&G Alg. 2: a table seed and Newton steps) ---

/// RECIP_V0[i] = floor((2^19 - 3*2^8) / (256 + i)): the 11-bit first approximation of
/// Moller & Granlund Alg. 2, indexed by the top nine bits of a normalized divisor less
/// 256.
pub(crate) static RECIP_V0: [u16; 256] = [
    2045, 2037, 2029, 2021, 2013, 2005, 1998, 1990, 1983, 1975, 1968, 1960, 1953, 1946, 1938, 1931,
    1924, 1917, 1910, 1903, 1896, 1889, 1883, 1876, 1869, 1863, 1856, 1849, 1843, 1836, 1830, 1824,
    1817, 1811, 1805, 1799, 1792, 1786, 1780, 1774, 1768, 1762, 1756, 1750, 1745, 1739, 1733, 1727,
    1722, 1716, 1710, 1705, 1699, 1694, 1688, 1683, 1677, 1672, 1667, 1661, 1656, 1651, 1646, 1641,
    1636, 1630, 1625, 1620, 1615, 1610, 1605, 1600, 1596, 1591, 1586, 1581, 1576, 1572, 1567, 1562,
    1558, 1553, 1548, 1544, 1539, 1535, 1530, 1526, 1521, 1517, 1513, 1508, 1504, 1500, 1495, 1491,
    1487, 1483, 1478, 1474, 1470, 1466, 1462, 1458, 1454, 1450, 1446, 1442, 1438, 1434, 1430, 1426,
    1422, 1418, 1414, 1411, 1407, 1403, 1399, 1396, 1392, 1388, 1384, 1381, 1377, 1374, 1370, 1366,
    1363, 1359, 1356, 1352, 1349, 1345, 1342, 1338, 1335, 1332, 1328, 1325, 1322, 1318, 1315, 1312,
    1308, 1305, 1302, 1299, 1295, 1292, 1289, 1286, 1283, 1280, 1276, 1273, 1270, 1267, 1264, 1261,
    1258, 1255, 1252, 1249, 1246, 1243, 1240, 1237, 1234, 1231, 1228, 1226, 1223, 1220, 1217, 1214,
    1211, 1209, 1206, 1203, 1200, 1197, 1195, 1192, 1189, 1187, 1184, 1181, 1179, 1176, 1173, 1171,
    1168, 1165, 1163, 1160, 1158, 1155, 1153, 1150, 1148, 1145, 1143, 1140, 1138, 1135, 1133, 1130,
    1128, 1125, 1123, 1121, 1118, 1116, 1113, 1111, 1109, 1106, 1104, 1102, 1099, 1097, 1095, 1092,
    1090, 1088, 1086, 1083, 1081, 1079, 1077, 1074, 1072, 1070, 1068, 1066, 1064, 1061, 1059, 1057,
    1055, 1053, 1051, 1049, 1047, 1044, 1042, 1040, 1038, 1036, 1034, 1032, 1030, 1028, 1026, 1024,
];

/// Single-word reciprocal `v = floor((2^128 - 1) / d) - 2^64` of a normalized 1-word
/// divisor `d` (top bit set), without a divide: Moller & Granlund 2011, Alg. 2 (a
/// table seed and three Newton steps, then one adjustment). The same value as
/// vReciprocal_64_64_mg, whose 128/64 divide is a software routine on arm64.
#[inline(always)]
pub(crate) fn vReciprocal_64_64_mgNewton(d: u64) -> u64 {
    let d0 = d & 1;
    let d40 = (d >> 24) + 1;
    let d63 = (d >> 1) + d0;
    let v0 = RECIP_V0[((d >> 55) & 255) as usize] as u64;
    let v1 = (v0 << 11)
        .wrapping_sub(v0.wrapping_mul(v0).wrapping_mul(d40) >> 40)
        .wrapping_sub(1);
    let v2 = (v1 << 13)
        .wrapping_add(v1.wrapping_mul((1u64 << 60).wrapping_sub(v1.wrapping_mul(d40))) >> 47);
    let e = ((v2 >> 1) & d0.wrapping_neg()).wrapping_sub(v2.wrapping_mul(d63)); // modulo 2^64
    let h = (((v2 as u128) * (e as u128)) >> 64) as u64;
    let v3 = (v2 << 31).wrapping_add(h >> 1);
    let p = (v3 as u128) * (d as u128);
    let (h, l) = ((p >> 64) as u64, p as u64);
    let (_, c) = l.overflowing_add(d);
    v3.wrapping_sub(h.wrapping_add(d).wrapping_add(c as u64))
}

/// vReciprocal_64_128_mg for the normalized 2-word divisor (d1:d0), started from the
/// divide-free vReciprocal_64_64_mgNewton: the same value, no 128/64 divide.
#[inline(always)]
pub(crate) fn vReciprocal_64_128_mgNewton(d1: u64, d0: u64) -> u64 {
    let mut v = vReciprocal_64_64_mgNewton(d1);
    let mut p = d1.wrapping_mul(v).wrapping_add(d0);
    if p < d0 {
        v = v.wrapping_sub(1);
        if p >= d1 {
            v = v.wrapping_sub(1);
            p = p.wrapping_sub(d1);
        }
        p = p.wrapping_sub(d1);
    }
    let t = (d0 as u128) * (v as u128);
    let (t1, t0) = ((t >> 64) as u64, t as u64);
    p = p.wrapping_add(t1);
    if p < t1 {
        v = v.wrapping_sub(1);
        if (p >= d1) && ((p > d1) || (t0 >= d0)) {
            v = v.wrapping_sub(1);
        }
    }
    v
}
