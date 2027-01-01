//! CABAC state transition and range tables (clause 9.3.4.3).

/// `rangeTabLps[pStateIdx][qRangeIdx]`, Table 9-46.
pub const RANGE_TAB_LPS: [[u8; 4]; 64] = [
    [128, 176, 208, 240],
    [128, 167, 197, 227],
    [128, 158, 187, 216],
    [123, 150, 178, 205],
    [116, 142, 169, 195],
    [111, 135, 160, 185],
    [105, 128, 152, 175],
    [100, 122, 144, 166],
    [95, 116, 137, 158],
    [90, 110, 130, 150],
    [85, 104, 123, 142],
    [81, 99, 117, 135],
    [77, 94, 111, 128],
    [73, 89, 105, 122],
    [69, 85, 100, 116],
    [66, 80, 95, 110],
    [62, 76, 90, 104],
    [59, 72, 86, 99],
    [56, 69, 81, 94],
    [53, 65, 77, 89],
    [51, 62, 73, 85],
    [48, 59, 69, 80],
    [46, 56, 66, 76],
    [43, 53, 63, 72],
    [41, 50, 59, 69],
    [39, 48, 56, 65],
    [37, 45, 54, 62],
    [35, 43, 51, 59],
    [33, 41, 48, 56],
    [32, 39, 46, 53],
    [30, 37, 43, 50],
    [29, 35, 41, 48],
    [27, 33, 39, 45],
    [26, 31, 37, 43],
    [24, 30, 35, 41],
    [23, 28, 33, 39],
    [22, 27, 32, 37],
    [21, 26, 30, 35],
    [20, 24, 29, 33],
    [19, 23, 27, 31],
    [18, 22, 26, 30],
    [17, 21, 25, 28],
    [16, 20, 23, 27],
    [15, 19, 22, 25],
    [14, 18, 21, 24],
    [14, 17, 20, 23],
    [13, 16, 19, 22],
    [12, 15, 18, 21],
    [12, 14, 17, 20],
    [11, 14, 16, 19],
    [11, 13, 15, 18],
    [10, 12, 15, 17],
    [10, 12, 14, 16],
    [9, 11, 13, 15],
    [9, 11, 12, 14],
    [8, 10, 12, 14],
    [8, 9, 11, 13],
    [7, 9, 11, 12],
    [7, 9, 10, 12],
    [7, 8, 10, 11],
    [6, 8, 9, 11],
    [6, 7, 9, 10],
    [6, 7, 8, 9],
    [2, 2, 2, 2],
];

/// [`RANGE_TAB_LPS`] flat, at `pStateIdx << 2 | qRangeIdx`, padded so that no
/// index a byte can hold is out of bounds.
pub static RANGE_LPS: [u8; 256] = range_lps();

const fn range_lps() -> [u8; 256] {
    let mut out = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        out[i] = RANGE_TAB_LPS[i >> 2][i & 3];
        i += 1;
    }
    out
}

/// Fractional bits of [`RECIPROCAL`].
pub const RECIPROCAL_SHIFT: u32 = 34;

/// `1 / ivlCurrRange`, rounded up, at `ivlCurrRange - 256`.
///
/// `(n * RECIPROCAL[r - 256]) >> RECIPROCAL_SHIFT` is `n / r` exactly for every
/// `n` below `1 << 25`: the rounding adds less than `n / (1 << 34)`, under
/// `1 / 512`, and a quotient is at least `1 / 510` short of the next integer.
pub static RECIPROCAL: [u32; 256] = reciprocals();

const fn reciprocals() -> [u32; 256] {
    let mut out = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        out[i] = ((1u64 << RECIPROCAL_SHIFT) / (256 + i as u64)) as u32 + 1;
        i += 1;
    }
    out
}

/// The context variable after one decoded bin, at `lps << 7 | ctx`.
///
/// `ctx` is the context variable the bin was decoded with, packed as
/// `pStateIdx << 1 | valMps`, and `lps` is 1 when the bin was the least
/// probable symbol. This is Table 9-47 with the `valMps` flip of clause
/// 9.3.4.3.2.2 folded in, so that the engine picks the next state with one
/// load instead of a branch on the bin.
pub static NEXT_CTX: [u8; 256] = next_ctx();

const fn next_ctx() -> [u8; 256] {
    let mut out = [0u8; 256];
    let mut s = 0;
    while s < 128 {
        let state = s >> 1;
        let mps = (s & 1) as u8;
        out[s] = (TRANS_IDX_MPS[state] << 1) | mps;
        let flipped = if state == 0 { 1 - mps } else { mps };
        out[128 | s] = (TRANS_IDX_LPS[state] << 1) | flipped;
        s += 1;
    }
    out
}

/// `transIdxLps[pStateIdx]`, Table 9-47.
pub const TRANS_IDX_LPS: [u8; 64] = [
    0, 0, 1, 2, 2, 4, 4, 5, 6, 7, 8, 9, 9, 11, 11, 12, 13, 13, 15, 15, 16, 16, 18, 18, 19, 19, 21,
    21, 22, 22, 23, 24, 24, 25, 26, 26, 27, 27, 28, 29, 29, 30, 30, 30, 31, 32, 32, 33, 33, 33, 34,
    34, 35, 35, 35, 36, 36, 36, 37, 37, 37, 38, 38, 63,
];

/// `transIdxMps[pStateIdx]`, Table 9-47.
pub const TRANS_IDX_MPS: [u8; 64] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26,
    27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50,
    51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 62, 63,
];
