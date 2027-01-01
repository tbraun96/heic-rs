//! Context index derivations for residual coding (clauses 9.3.4.2.3 to .2.7).

use crate::hevc::cabac::{Arith, NUM_CTX, off};
use crate::hevc::scan::SUB_RASTER;

/// `ctxIdxMap` for `sig_coeff_flag` in a 4x4 transform block (Table 9-39),
/// by raster position `(yC << 2) | xC`.
const SIG_MAP_4X4: [u8; 16] = [0, 1, 4, 5, 2, 3, 4, 5, 6, 6, 8, 8, 7, 7, 8, 8];

/// `sigCtx` before the size and colour offsets, by `prevCsbf` and raster
/// position `(yP << 2) | xP` inside the sub-block (clause 9.3.4.2.5).
const SIG_PATTERN: [[u8; 16]; 4] = [
    [2, 1, 1, 0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0],
    [2, 2, 2, 2, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0],
    [2, 1, 0, 0, 2, 1, 0, 0, 2, 1, 0, 0, 2, 1, 0, 0],
    [2; 16],
];

/// Index into [`SIG_SCAN`] of the contexts of a 4x4 transform block.
const SMALL: usize = 4;
/// Index into [`SIG_SCAN`] for `transform_skip_context_enabled_flag`, under
/// which every position shares one context.
const FLAT: usize = 5;

/// The maps above by scan position rather than raster position:
/// `SIG_SCAN[map][scanIdx][n]`, `map` being `prevCsbf`, [`SMALL`] or [`FLAT`].
static SIG_SCAN: [[[u8; 16]; 3]; 6] = sig_scan();

const fn sig_scan() -> [[[u8; 16]; 3]; 6] {
    let maps = [
        SIG_PATTERN[0],
        SIG_PATTERN[1],
        SIG_PATTERN[2],
        SIG_PATTERN[3],
        SIG_MAP_4X4,
        [0; 16],
    ];
    let mut out = [[[0u8; 16]; 3]; 6];
    let mut i = 0;
    while i < 6 * 3 * 16 {
        let (map, scan, m) = (i / 48, i / 16 % 3, i % 16);
        out[map][scan][m] = maps[map][SUB_RASTER[scan][m] as usize];
        i += 1;
    }
    out
}

/// Derives `scanIdx` (clause 7.4.9.11): 0 diagonal, 1 horizontal, 2 vertical.
///
/// `cat` is `ChromaArrayType`.
pub fn scan_index(cat: u8, log2_size: usize, c_idx: usize, pred_mode: u8) -> usize {
    let mode_dependent =
        log2_size == 2 || (log2_size == 3 && c_idx == 0) || (log2_size == 3 && cat == 3);
    if !mode_dependent {
        return 0;
    }
    if (6..=14).contains(&pred_mode) {
        2
    } else if (22..=30).contains(&pred_mode) {
        1
    } else {
        0
    }
}

/// `ctxOffset` and `ctxShift` of `last_sig_coeff_x/y_prefix` (clause 9.3.4.2.3).
pub fn last_ctx(log2_size: usize, c_idx: usize) -> (usize, usize) {
    if c_idx == 0 {
        (
            3 * (log2_size - 2) + ((log2_size - 1) >> 2),
            (log2_size + 1) >> 2,
        )
    } else {
        (15, log2_size - 2)
    }
}

/// Decodes `last_sig_coeff_x/y_prefix` and their suffixes (clause 9.3.3.10).
#[inline(always)]
pub fn last_position(
    a: &mut Arith<'_>,
    ctx: &mut [u8; NUM_CTX],
    log2_size: usize,
    c_idx: usize,
) -> (usize, usize) {
    let (ctx_offset, ctx_shift) = last_ctx(log2_size, c_idx);
    let c_max = (log2_size << 1) - 1;
    let mut prefix = [0usize; 2];
    for (k, base) in [off::LAST_X, off::LAST_Y].into_iter().enumerate() {
        let mut v = 0usize;
        while v < c_max {
            if a.decision(&mut ctx[base + ctx_offset + (v >> ctx_shift)]) == 0 {
                break;
            }
            v += 1;
        }
        prefix[k] = v;
    }
    let mut out = [0usize; 2];
    for k in 0..2 {
        out[k] = if prefix[k] > 3 {
            let bits = (prefix[k] >> 1) - 1;
            let suffix = a.bypass_bits(bits as u32) as usize;
            ((1usize << bits) * (2 + (prefix[k] & 1))) + suffix
        } else {
            prefix[k]
        };
    }
    (out[0], out[1])
}

/// The `sig_coeff_flag` context derivation for one sub-block (clause 9.3.4.2.5).
///
/// Everything that is fixed across the coefficients of a sub-block — the
/// `prevCsbf` pattern, the block size and colour offsets — is settled once
/// here, leaving one table lookup per coefficient.
pub struct SigCtx {
    table: &'static [u8; 16],
    add: usize,
    /// Context of the DC coefficient, where it does not follow the table.
    dc: Option<usize>,
}

impl SigCtx {
    /// `prev` is `prevCsbf`: one for the sub-block to the right being coded,
    /// plus two for the one below. `corner` is true for the sub-block that
    /// holds the DC coefficient.
    #[inline(always)]
    pub fn new(
        prev: usize,
        log2_size: usize,
        chroma: bool,
        corner: bool,
        scan_idx: usize,
        ts_ctx: bool,
    ) -> SigCtx {
        let component = if chroma { 27 } else { 0 };
        let (map, add, dc) = if ts_ctx {
            (FLAT, 42 + usize::from(chroma), None)
        } else if log2_size == 2 {
            (SMALL, component, None)
        } else {
            let size = match (chroma, log2_size) {
                (true, 3) => 9,
                (true, _) => 12,
                (false, 3) if scan_idx == 0 => 9,
                (false, 3) => 15,
                (false, _) => 21,
            };
            let inner = if corner || chroma { 0 } else { 3 };
            let add = component + size + inner;
            (prev & 3, add, corner.then_some(component))
        };
        let table = &SIG_SCAN[map][scan_idx];
        SigCtx { table, add, dc }
    }

    /// `ctxInc` of scan position `m`.
    #[inline(always)]
    pub fn at(&self, m: usize) -> usize {
        match self.dc {
            Some(dc) if m == 0 => dc,
            _ => usize::from(self.table[m & 15]) + self.add,
        }
    }
}
