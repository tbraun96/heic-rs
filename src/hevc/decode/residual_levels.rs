//! Level, sign and remainder decoding for one 4x4 residual sub-block.

use crate::hevc::cabac::{Arith, NUM_CTX, PEEK, off};
use crate::hevc::error::{Error, Result};
use crate::hevc::scan::SUB_RASTER;
use crate::hevc::transform::{Coeffs, Scale};

/// Longest prefix `coeff_abs_level_remaining` may have.
const MAX_PREFIX: u32 = 24;

/// What the sub-blocks of one transform block have in common.
pub struct Block<'a> {
    /// The scaled coefficients, at `y * n + x`.
    pub coeffs: &'a mut Coeffs,
    /// The `StatCoeff` in force, with persistent Rice adaptation only.
    pub stat_coeff: Option<&'a mut i32>,
    /// How levels become coefficients; `None` when they are residuals as is.
    pub scale: Option<Scale<'a>>,
    /// Sign data hiding is on for this block.
    pub hides_signs: bool,
    pub chroma: bool,
    pub log2_size: usize,
    pub scan_idx: usize,
    /// No level of the sub-block before was greater than one.
    pub all_ones: bool,
}

/// Decodes the greater1, greater2, sign and remainder bins of one sub-block.
///
/// The first `num` entries of `sig` are the significant scan positions of the
/// sub-block, highest first, which is the order every one of these syntax
/// elements is coded in; `num` is not zero. `inner` is false for the
/// sub-block that holds the DC coefficient.
#[inline(always)]
pub fn decode_levels(
    a: &mut Arith<'_>,
    ctx: &mut [u8; NUM_CTX],
    b: &mut Block<'_>,
    sig: &[u8; 16],
    num: usize,
    inner: bool,
    (xs, ys): (usize, usize),
) -> Result<()> {
    let ctx_set = 2 * usize::from(inner && !b.chroma) + usize::from(!b.all_ones);
    let base = off::GT1 + ctx_set * 4 + 16 * usize::from(b.chroma);
    // Bit `k` of `gt1` is `coeff_abs_level_greater1_flag` of `sig[k]`.
    let mut gt1 = 0u32;
    let mut c1 = 1usize;
    for k in 0..num.min(8) {
        let bin = a.decision(&mut ctx[base + c1]);
        gt1 |= bin << k;
        // Zero for good after the first flag set, else counting up to three.
        c1 = if bin != 0 || c1 == 0 {
            0
        } else {
            (c1 + 1).min(3)
        };
    }
    b.all_ones = gt1 == 0;
    // Levels below are 1 + greater1 + greater2; those that may be larger still
    // have a remainder: all past the eighth, and the others flagged greater
    // than they have flags to say so.
    let mut escapes = gt1 | 0xff00;
    let mut gt2 = 0;
    if gt1 != 0 {
        let first = gt1 & gt1.wrapping_neg();
        if a.decision(&mut ctx[off::GT2 + ctx_set + 4 * usize::from(b.chroma)]) != 0 {
            gt2 = first;
        } else {
            escapes ^= first;
        }
    }
    let hide = b.hides_signs && sig[0] - sig[(num - 1) & 15] > 3;
    // The sign flags come as one run of bypass bins, `sig[0]`'s first, with
    // the hidden one (the lowest position) simply absent from the end.
    let coded_signs = num - usize::from(hide);
    let signs = a.bypass_bits(coded_signs as u32) << ((16 - coded_signs) & 31);
    let mut rice = b.stat_coeff.as_ref().map_or(0, |s| (**s / 4) as u32);
    // Only without persistent adaptation does the parameter stop at 4 (9-24, 9-25);
    // with it, no level of 16 bits brings it near 31.
    let most = if b.stat_coeff.is_some() { 31 } else { 4 };
    let mut stat = b.stat_coeff.as_deref_mut();
    let mut sum = 0i64;
    let raster = &SUB_RASTER[b.scan_idx];
    let corner = ((ys << b.log2_size) + xs) << 2;
    for (k, &m) in sig.iter().enumerate().take(num) {
        let mut level = i64::from(1 + ((gt1 >> k) & 1) + ((gt2 >> k) & 1));
        if (escapes >> k) & 1 != 0 {
            let rem = read_remaining(a, rice)?;
            if let Some(s) = stat.take() {
                update_stat(s, rem);
            }
            level += i64::from(rem);
            if level > 3i64 << rice {
                rice = (rice + 1).min(most);
            }
        }
        sum += level;
        let mut negative = (signs >> (15 - k)) & 1 != 0;
        if hide && k == num - 1 {
            negative = sum & 1 != 0;
        }
        let level = if negative { -level } else { level }.clamp(-32768, 32767) as i32;
        let r = usize::from(raster[usize::from(m & 15)]);
        let at = corner + ((r >> 2) << b.log2_size) + (r & 3);
        b.coeffs[at & 1023] = match &b.scale {
            Some(s) => s.apply(level, at) as i16,
            None => level as i16,
        };
    }
    Ok(())
}

/// Decodes `coeff_abs_level_remaining` (clause 9.3.3.11).
#[inline(always)]
fn read_remaining(a: &mut Arith<'_>, rice: u32) -> Result<u32> {
    let bins = a.peek();
    let mut prefix = (!(bins << (32 - PEEK))).leading_zeros();
    if prefix >= PEEK {
        a.take(bins, PEEK);
        prefix = PEEK;
        while a.bypass() == 1 {
            prefix += 1;
            if prefix > MAX_PREFIX {
                return Err(Error::InvalidData(
                    "coeff_abs_level_remaining prefix too long",
                ));
            }
        }
    }
    let (extra, head) = if prefix < 3 {
        (0, prefix << rice)
    } else {
        (prefix - 3, ((1u32 << (prefix - 3)) + 2).wrapping_shl(rice))
    };
    let (used, bits) = (prefix + 1, extra + rice);
    let suffix = if used + bits <= PEEK {
        // The whole code is among the bins already worked out.
        a.take(bins, used + bits);
        (bins >> (PEEK - used - bits)) & ((1 << bits) - 1)
    } else {
        if used <= PEEK {
            a.take(bins, used);
        }
        if bits > 31 {
            return Err(Error::InvalidData("coefficient level out of range"));
        }
        a.bypass_bits(bits)
    };
    Ok(head.wrapping_add(suffix))
}

/// Applies the `StatCoeff` update of clause 9.3.3.11.
fn update_stat(stat: &mut i32, rem: u32) {
    let (s, rem) = (*stat, i64::from(rem));
    if rem >= 3i64 << (s / 4) {
        *stat = s + 1;
    } else if 2 * rem < (1i64 << (s / 4)) && s > 0 {
        *stat = s - 1;
    }
}
