//! The HEVC (ITU-T H.265) still-picture intra encoder.
//!
//! It writes one IDR picture as slices of [`SLICE_ROWS`] luma rows each, which
//! are coded independently and so in parallel: lossless 4:4:4 or monochrome with
//! `cu_transquant_bypass_flag` on every coding unit ([`lossless`]), or lossy
//! 4:2:0 or monochrome with quantised transforms ([`lossy`]). It reuses the
//! decoder's prediction, transforms and context derivations wherever the two
//! must agree, so that an encoder and a decoder of this crate cannot drift
//! apart on a sample.

mod cabac;
mod cost;
mod fwd;
mod lossless;
mod lossy;
mod lossy_tu;
mod modes;
mod nal;
mod pic;
mod ps;
mod residual;

pub use pic::Plane;

use crate::error::Result;
use crate::parallel;
use alloc::vec::Vec;
use cabac::Writer;
use pic::Pic;

/// What the VUI says about colour (Annex E).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signal {
    pub primaries: u8,
    pub transfer: u8,
    pub matrix: u8,
    pub full_range: bool,
}

/// Everything that shapes one encoded picture.
pub struct Config {
    /// The picture's size, before padding to whole coding units.
    pub width: usize,
    pub height: usize,
    /// The coded size: `width` and `height` rounded up to 8.
    pub coded_width: usize,
    pub coded_height: usize,
    /// `chroma_format_idc`: 0, 1 or 3.
    pub chroma: u8,
    pub lossless: bool,
    /// The slice QP; unused, but still signalled, when lossless.
    pub qp: u8,
    pub ctb_log2: usize,
    pub max_tb_log2: usize,
    pub max_tr_depth_intra: u32,
    pub signal: Signal,
}

impl Config {
    /// A configuration for a `width` x `height` picture.
    pub fn new(
        width: usize,
        height: usize,
        chroma: u8,
        lossless: bool,
        qp: u8,
        signal: Signal,
    ) -> Config {
        let (ctb_log2, max_tb_log2, max_tr_depth_intra) = if lossless {
            (lossless::CTB_LOG2, 2, 1)
        } else {
            (lossy::CTB_LOG2, lossy::MAX_TB_LOG2, 1)
        };
        Config {
            width,
            height,
            coded_width: width.div_ceil(8) * 8,
            coded_height: height.div_ceil(8) * 8,
            chroma,
            lossless,
            qp,
            ctb_log2,
            max_tb_log2,
            max_tr_depth_intra,
            signal,
        }
    }
}

/// Luma rows in one slice. A slice is coded without reference to any other,
/// so slices are what a single picture is encoded in parallel by; the split
/// depends only on the picture's size, never on the thread count, so the
/// output is the same however many threads there are. Deblocking still runs
/// across slice edges in lossy pictures.
pub const SLICE_ROWS: usize = 128;

/// An encoded picture: its VPS, SPS and PPS, and its slices, each a NAL unit
/// with its two-byte header and without a length prefix or start code.
pub struct Coded {
    /// The twelve bytes of `profile_tier_level()` that `hvcC` repeats.
    pub ptl: [u8; 12],
    pub vps: Vec<u8>,
    pub sps: Vec<u8>,
    pub pps: Vec<u8>,
    pub slices: Vec<Vec<u8>>,
}

/// Encodes one picture. `planes` are the components in coding order (Y, Cb,
/// Cr; or G, B, R), each already padded to the coded size of its component.
pub fn encode(cfg: &Config, planes: &[Plane], threads: Option<usize>) -> Result<Coded> {
    let profile = ps::Profile::of(cfg);
    let bands: Vec<usize> = (0..cfg.coded_height).step_by(SLICE_ROWS).collect();
    let slices = parallel::try_map(&bands, threads, |&y0| Ok(slice(cfg, planes, y0)))?;
    let sps = ps::sps(cfg, profile);
    let mut ptl = [0u8; 12];
    // The SPS opens with one byte of ids, then the general profile, tier and level, byte-aligned.
    ptl.copy_from_slice(&sps[1..13]);
    Ok(Coded {
        ptl,
        vps: nal::to_nal(32, &ps::vps(profile)),
        sps: nal::to_nal(33, &sps),
        pps: nal::to_nal(34, &ps::pps(cfg)),
        slices,
    })
}

/// Codes the slice of the picture's rows from `y0`: its own picture state,
/// cut from `planes`, so that nothing above it is available, as in the decoder.
fn slice(cfg: &Config, planes: &[Plane], y0: usize) -> Vec<u8> {
    let rows = SLICE_ROWS.min(cfg.coded_height - y0);
    let band: Vec<Plane> = planes
        .iter()
        .enumerate()
        .map(|(c, p)| {
            let s = usize::from(c > 0 && cfg.chroma == 1);
            let (from, n) = ((y0 >> s) * p.width, (rows >> s) * p.width);
            Plane {
                data: p.data[from..from + n].to_vec(),
                width: p.width,
                height: rows >> s,
            }
        })
        .collect();
    // Lossy coding predicts from its reconstruction, so it keeps the source apart.
    let src = if cfg.lossless {
        Vec::new()
    } else {
        band.clone()
    };
    let lossy = lossy::Lossy::new(&src, cfg.qp);
    let mut pic = Pic::new(band, cfg.chroma, cfg.ctb_log2);
    let ctb = 1usize << cfg.ctb_log2;
    let w_ctbs = cfg.coded_width.div_ceil(ctb);
    let total = w_ctbs * rows.div_ceil(ctb);
    let mut w = Writer::new(i32::from(cfg.qp), cfg.coded_width * rows / 2 + 64);
    for k in 0..total {
        let (x, y) = ((k % w_ctbs) << cfg.ctb_log2, (k / w_ctbs) << cfg.ctb_log2);
        if cfg.lossless {
            lossless::ctu(&mut w, &mut pic, x, y);
        } else {
            lossy::ctu(&mut w, &mut pic, &lossy, x, y);
        }
        w.terminate(u32::from(k + 1 == total)); // end_of_slice_segment_flag
    }
    let pic_ctbs = w_ctbs * cfg.coded_height.div_ceil(ctb);
    let mut data = nal::slice_header(cfg, (y0 / ctb) * w_ctbs, pic_ctbs);
    data.extend_from_slice(&w.finish());
    nal::to_nal(19, &data)
}

#[cfg(test)]
mod tests;
