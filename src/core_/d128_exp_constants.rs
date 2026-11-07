// D38 constants for the exp / exp10 Padé kernels. Transliterated byte-for-byte
// from Swift D128ExpConstants (raw limbs + pre-packed qExpAndSignBit; the Q
// weights are P(-z), odd-index weights negated). The trailing comment on each
// numerator entry is the 38-digit decimal it encodes.

use super::D38;
use crate::primitive::U256;

pub(crate) const D38_EIGHT: D38 = D38::from_raw(0, 0x8, 0); // 8

// ln(10) to 50 significant digits, as a U256 coefficient × 10^-49. The exp range
// reduction r = x − n·ln10 cancels ~5 leading digits of x, so a 38-digit ln10
// would lose precision; this carries enough guard digits.
pub(crate) const U256_LN10_50_COEFF: U256 = U256 {
    dw0: 15733924570658476943u64 as i64,
    dw1: 10197472284333201977u64 as i64,
    dw2: 67666894227,
    dw3: 0,
};
pub(crate) const LN10_50_QEXP: i64 = -49;

// [9,9] Padé numerator weights for exp(z).
pub(crate) const padeExpPWeights: [D38; 10] = [
    D38::from_raw(0, 0x1, 0),                                             // 1
    D38::from_raw(-2, 0x5, 0),                                            // 0.5
    D38::from_raw(-76, 0x3d5b8b8f0f0f0f0f, 0x08d9ccc8831ee9f0), // 0.11764705882352941176470588235294117647
    D38::from_raw(-78, 0x597ad630a0a0a0a1, 0x0ce84aa469e26a7e), // 0.017156862745098039215686274509803921569
    D38::from_raw(-80, 0x597ad630a0a0a0a1, 0x0ce84aa469e26a7e), // 0.0017156862745098039215686274509803921569
    D38::from_raw(-82, 0x3fea06b505050505, 0x09383550ddeade5a), // 0.00012254901960784313725490196078431372549
    D38::from_raw(-86, 0x3aa301932d6f132d, 0x2f47a1d336f6185f), // 0.0000062845651080945198592257415786827551533
    D38::from_raw(-88, 0xb9835bfdb4cc3db5u64 as i64, 0x10e2b9cb6f0ebf8f), // 2.2444875386051856640091934209581268405E-7
    D38::from_raw(-92, 0xbce4b9cc3dd02f27u64 as i64, 0x266060714238caa3), // 5.1011080422845128727481668658139246375E-9
    D38::from_raw(-96, 0x0ac5403844ae6d47, 0x2aa3f9616606367d), // 5.6678978247605698586090742953488051527E-11
];
// Q(z) = P(-z): odd-index weights negated.
pub(crate) const padeExpQWeights: [D38; 10] = [
    D38::from_raw(0, 0x1, 0),
    D38::from_raw(-1, 0x5, 0),
    D38::from_raw(-76, 0x3d5b8b8f0f0f0f0f, 0x08d9ccc8831ee9f0),
    D38::from_raw(-77, 0x597ad630a0a0a0a1, 0x0ce84aa469e26a7e),
    D38::from_raw(-80, 0x597ad630a0a0a0a1, 0x0ce84aa469e26a7e),
    D38::from_raw(-81, 0x3fea06b505050505, 0x09383550ddeade5a),
    D38::from_raw(-86, 0x3aa301932d6f132d, 0x2f47a1d336f6185f),
    D38::from_raw(-87, 0xb9835bfdb4cc3db5u64 as i64, 0x10e2b9cb6f0ebf8f),
    D38::from_raw(-92, 0xbce4b9cc3dd02f27u64 as i64, 0x266060714238caa3),
    D38::from_raw(-95, 0x0ac5403844ae6d47, 0x2aa3f9616606367d),
];

// [9,9] Padé numerator weights for 10^z.
pub(crate) const padeExp10PWeights: [D38; 10] = [
    D38::from_raw(0, 0x1, 0),                                             // 1
    D38::from_raw(-74, 0x807c96848fd5346eu64 as i64, 0x08a94f0cdd576cac), // 1.1512925464970228420089957273421821038
    D38::from_raw(-76, 0x21cc2113a7fd8d45, 0x2eed0a571e8de5b0), // 0.62375271887981153065431369277576678725
    D38::from_raw(-76, 0xf4e9363a62617bf3u64 as i64, 0x0fc1e71d7bcd64d7), // 0.20945220803021078496789615208818637811
    D38::from_raw(-78, 0x537b20eabe312f13, 0x2448678953f745ea), // 0.048228153190505110248516490071932743443
    D38::from_raw(-80, 0x560b758714d33fc3, 0x3bacac2d9d34d9d1), // 0.0079321018999350207382307581722084196291
    D38::from_raw(-82, 0xfd639a8b96c97b33u64 as i64, 0x4676e43cf59484ef), // 0.00093663279953333980407088694976192281395
    D38::from_raw(-84, 0xf0199ba9f1621e42u64 as i64, 0x39f250b64ef98cc1), // 0.000077024168636241020775343936951782874690
    D38::from_raw(-86, 0x966b9d1214d97312u64 as i64, 0x1e530442c4685593), // 0.0000040307886932288201762295127255197250322
    D38::from_raw(-88, 0x53324cc0c47f6de9, 0x07c21ca062c8cf5b), // 0.00000010312482175597367540252796938795052521
];
pub(crate) const padeExp10QWeights: [D38; 10] = [
    D38::from_raw(0, 0x1, 0),
    D38::from_raw(-73, 0x807c96848fd5346eu64 as i64, 0x08a94f0cdd576cac),
    D38::from_raw(-76, 0x21cc2113a7fd8d45, 0x2eed0a571e8de5b0),
    D38::from_raw(-75, 0xf4e9363a62617bf3u64 as i64, 0x0fc1e71d7bcd64d7),
    D38::from_raw(-78, 0x537b20eabe312f13, 0x2448678953f745ea),
    D38::from_raw(-79, 0x560b758714d33fc3, 0x3bacac2d9d34d9d1),
    D38::from_raw(-82, 0xfd639a8b96c97b33u64 as i64, 0x4676e43cf59484ef),
    D38::from_raw(-83, 0xf0199ba9f1621e42u64 as i64, 0x39f250b64ef98cc1),
    D38::from_raw(-86, 0x966b9d1214d97312u64 as i64, 0x1e530442c4685593),
    D38::from_raw(-87, 0x53324cc0c47f6de9, 0x07c21ca062c8cf5b),
];
