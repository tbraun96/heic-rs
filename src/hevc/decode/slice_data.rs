//! Slice segment data: the CTU loop, tiles and wavefront substreams (7.3.8.1).

use super::ctu::coding_tree_unit;
use super::geom::{Geometry, Start};
use super::near::Near;
use super::state::Dec;
use crate::hevc::cabac::{Cabac, NUM_CTX};
use crate::hevc::error::{Error, Result};
use crate::hevc::filter::{CtbFilter, FilterInfo};
use crate::hevc::nal::Rbsp;
use crate::hevc::picture::Picture;
use crate::hevc::ps::scaling::ScalingFactors;
use crate::hevc::ps::{Pps, Sps};
use crate::hevc::slice::SliceHeader;
use alloc::vec::Vec;

/// Decodes one slice segment into the picture. `kept` goes from one slice
/// segment of the picture to the next.
#[allow(clippy::too_many_arguments)]
pub fn decode_slice<'a>(
    sps: &'a Sps,
    pps: &'a Pps,
    geo: &'a Geometry,
    sf: Option<&'a ScalingFactors>,
    pic: &'a mut Picture,
    fi: &'a mut FilterInfo,
    h: SliceHeader,
    rbsp: &'a Rbsp,
    kept: &mut Kept,
) -> Result<()> {
    let starts = substream_starts(&h, rbsp);
    let qp_bd_y = 6 * (sps.bit_depth_y as i32 - 8);
    let qp_bd_c = 6 * (sps.bit_depth_c as i32 - 8);
    let cab = Cabac::new(&rbsp.data, starts[0], h.qp)?;
    let ctb_template = CtbFilter {
        deblock_disabled: h.deblock_disabled,
        beta_offset_div2: h.beta_offset_div2.clamp(-6, 6) as i8,
        tc_offset_div2: h.tc_offset_div2.clamp(-6, 6) as i8,
        across_slices: h.across_slices,
        sao: Default::default(),
    };
    let mut d = Dec {
        sps,
        pps,
        geo,
        sf,
        pic,
        fi,
        cat: sps.chroma_array_type,
        qp_bd_y,
        qp_bd_c,
        log2_qg: sps
            .log2_ctb
            .saturating_sub(pps.diff_cu_qp_delta_depth as usize),
        log2_cqg: sps
            .log2_ctb
            .saturating_sub(pps.diff_cu_chroma_qp_offset_depth as usize),
        near: Near::default(),
        ctb_rs: 0,
        qp_pred: h.qp,
        qp_last: h.qp,
        qp_y: h.qp,
        qp_delta_coded: false,
        cqo_coded: false,
        cqo_cb: 0,
        cqo_cr: 0,
        tq_bypass: false,
        intra_split: false,
        mode_y: [1; 4],
        mode_c: [1; 4],
        cbf_cb: [[false; 2]; 6],
        cbf_cr: [[false; 2]; 6],
        coeffs: [0; 1024],
        coeff_bounds: (0, 0),
        first_qg: true,
        stat_coeff: [0; 4],
        sh: h,
        cab,
    };
    let first = geo.rs_to_ts[d.sh.segment_address as usize] as usize;
    let mut ts = first;
    let mut sub = 0usize;
    loop {
        let rs = geo.ts_to_rs[ts] as usize;
        d.fi.slice_addr[rs] = d.sh.slice_address;
        d.fi.ctb[rs] = ctb_template;
        d.near = Near::new(sps, geo, d.fi, rs);
        let start = geo.starts(ts, pps.wpp_enabled);
        if ts == first || start != Start::Within {
            start_entropy(&mut d, start, kept);
        }
        coding_tree_unit(&mut d, rs)?;
        if pps.wpp_enabled && geo.second_in_tile_row(rs) {
            kept.above = Some(Entropy::of(&d));
        }
        if d.cab.terminate()? != 0 {
            kept.before = Some((Entropy::of(&d), d.qp_last));
            return Ok(()); // end_of_slice_segment_flag
        }
        ts += 1;
        if ts >= geo.size_ctbs {
            return Err(Error::InvalidData("slice runs past the end of the picture"));
        }
        if geo.starts(ts, pps.wpp_enabled) != Start::Within {
            d.cab.terminate()?; // end_of_subset_one_bit, always 1
            sub += 1;
            // The entry point says where the next substream starts; without one
            // it begins at the byte boundary after end_of_subset_one_bit.
            let off = starts
                .get(sub)
                .copied()
                .unwrap_or_else(|| d.cab.aligned_pos());
            d.cab.restart_at(off)?;
        }
    }
}

/// What the entropy decoder adapts to: the context variables and `StatCoeff`.
#[derive(Clone, Copy)]
struct Entropy {
    ctx: [u8; NUM_CTX],
    stat_coeff: [i32; 4],
}

impl Entropy {
    fn of(d: &Dec<'_>) -> Entropy {
        Entropy {
            ctx: d.cab.ctx,
            stat_coeff: d.stat_coeff,
        }
    }
}

/// What the storage process of clause 9.3.1 keeps for later in the picture.
#[derive(Default)]
pub struct Kept {
    /// After the second coding tree block of the last row of a tile.
    above: Option<Entropy>,
    /// At the end of the slice segment before, and the `QpY` it ended with.
    before: Option<(Entropy, i32)>,
}

/// Initialises the entropy decoder and the predicted quantiser at the start
/// of a slice segment, a tile or a wavefront row (clauses 9.3.2.1 and 8.6.1).
fn start_entropy(d: &mut Dec<'_>, start: Start, kept: &Kept) {
    let from = match start {
        Start::Tile => None,
        // What the row above kept holds when the block above and to the right
        // of this one is available.
        Start::Row => kept.above.filter(|_| d.near.above_right()),
        Start::Within => match kept.before {
            Some((entropy, qp)) if d.sh.dependent => {
                (d.first_qg, d.qp_last) = (false, qp);
                d.cab.ctx = entropy.ctx;
                d.stat_coeff = entropy.stat_coeff;
                return;
            }
            _ => None,
        },
    };
    d.first_qg = true;
    d.qp_last = d.sh.qp;
    d.cab.init_contexts(d.sh.qp);
    d.stat_coeff = [0; 4];
    if let Some(entropy) = from {
        d.cab.ctx = entropy.ctx;
        d.stat_coeff = entropy.stat_coeff;
    }
}

/// Converts the entry point offsets into RBSP byte offsets.
fn substream_starts(h: &SliceHeader, rbsp: &Rbsp) -> Vec<usize> {
    let mut starts = Vec::with_capacity(h.entry_points.len() + 1);
    starts.push(h.data_offset);
    let mut nal_off = rbsp.rbsp_to_nal(h.data_offset);
    for &e in &h.entry_points {
        nal_off += e as usize;
        starts.push(rbsp.nal_to_rbsp(nal_off));
    }
    starts
}
