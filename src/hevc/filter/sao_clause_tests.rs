//! SAO against a sample-by-sample transcription of clause 8.7.3, on random pictures.

use super::super::CtbFilter;
use super::*;
use crate::hevc::picture::flags;

/// The offset of one sample, or `None` where the clause leaves it alone.
fn offset_of(
    src: &Plane,
    info: &FilterInfo,
    s: &SaoCtb,
    addr: usize,
    (px, py): (usize, usize),
    (sw, sh): (usize, usize),
    depth: u8,
) -> Option<i32> {
    let rec = i32::from(src.at(px, py));
    if s.type_idx == BAND {
        let mut table = [0usize; 32];
        for k in 0..4 {
            table[(k + usize::from(s.band_position)) & 31] = k + 1;
        }
        let values = [0, s.offsets[0], s.offsets[1], s.offsets[2], s.offsets[3]];
        return Some(values[table[(rec >> (depth - 5)) as usize]].into());
    }
    let mut idx = 2;
    for (dx, dy) in EO[usize::from(s.eo_class & 3)] {
        let (nx, ny) = (px.checked_add_signed(dx)?, py.checked_add_signed(dy)?);
        if nx >= src.width || ny >= src.height {
            return None;
        }
        if apart(info, info.ctb_of(nx * sw, ny * sh), addr) {
            return None;
        }
        idx += (rec - i32::from(src.at(nx, ny))).signum();
    }
    Some([s.offsets[0], s.offsets[1], 0, s.offsets[2], s.offsets[3]][idx as usize].into())
}

/// The conditions under which `edgeIdx` is 0 for a neighbour in the coding
/// tree block `near` of a sample in `cur`. In these pictures a slice never
/// comes with tiles, so the raster address is the decoding order.
fn apart(info: &FilterInfo, near: usize, cur: usize) -> bool {
    let another_slice = info.slice_addr[near] != info.slice_addr[cur];
    let flag = |ctb: usize| info.ctb[ctb].across_slices;
    (another_slice && near < cur && !flag(cur))
        || (another_slice && cur < near && !flag(near))
        || (!info.across_tiles && info.tile_id[near] != info.tile_id[cur])
}

/// The clause, one sample at a time, from a copy of the whole picture.
fn by_clause(pic: &mut Picture, info: &FilterInfo) {
    let src = [pic.y.clone(), pic.cb.clone(), pic.cr.clone()];
    for (c, src) in src.iter().enumerate() {
        let sub = if c == 0 {
            (1, 1)
        } else {
            (info.sub_w, info.sub_h)
        };
        let depth = if c == 0 {
            info.bit_depth_y
        } else {
            info.bit_depth_c
        };
        for py in 0..src.height {
            for px in 0..src.width {
                let (lx, ly) = (px * sub.0, py * sub.1);
                let addr = info.ctb_of(lx, ly);
                let s = info.ctb[addr].sao[c];
                let f = pic.cu_flags[pic.idx4(lx, ly)];
                let skipped = f & flags::TQ_BYPASS != 0
                    || (f & flags::PCM != 0 && info.pcm_loop_filter_disabled);
                if s.type_idx == 0 || skipped {
                    continue;
                }
                if let Some(o) = offset_of(src, info, &s, addr, (px, py), sub, depth) {
                    let v = (i32::from(src.at(px, py)) + o).clamp(0, (1 << depth) - 1);
                    [&mut pic.y, &mut pic.cb, &mut pic.cr][c].put(px, py, v as u16);
                }
            }
        }
    }
}

/// A random picture of up to 4x4 CTBs of 16, in one or more slices and tiles.
fn random_picture(seed: u64) -> (Picture, FilterInfo) {
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut next = move |n: u32| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % u64::from(n)) as u32
    };
    let (w, h) = (8 + 8 * next(7) as usize, 8 + 8 * next(7) as usize);
    let (sub_w, sub_h) = [(2, 2), (2, 1), (1, 1)][next(3) as usize];
    let (cols, rows) = (w.div_ceil(16), h.div_ceil(16));
    let depth = [8u8, 10, 12, 16][next(4) as usize];
    let split = next(3);
    let first_of_second = next(cols as u32 * rows as u32);
    let across = [next(2) == 0, next(2) == 0];
    let ctb = (0..cols * rows).map(|a| CtbFilter {
        across_slices: across[usize::from(a as u32 >= first_of_second)],
        sao: core::array::from_fn(|_| SaoCtb {
            type_idx: next(3) as u8,
            eo_class: next(4) as u8,
            band_position: next(32) as u8,
            offsets: core::array::from_fn(|_| next(15) as i16 - 7),
        }),
        ..CtbFilter::default()
    });
    let info = FilterInfo {
        bit_depth_y: depth,
        bit_depth_c: depth,
        chroma_array_type: 1,
        sub_w,
        sub_h,
        ctb_log2: 4,
        pic_w_ctbs: cols,
        pic_h_ctbs: rows,
        ctb: ctb.collect(),
        tile_id: (0..cols * rows)
            .map(|a| u16::from(split == 1 && a % cols > 0))
            .collect(),
        slice_addr: (0..(cols * rows) as u32)
            .map(|a| {
                if split == 2 && a >= first_of_second {
                    first_of_second
                } else {
                    0
                }
            })
            .collect(),
        chroma_qp_offsets: [0; 2],
        pcm_loop_filter_disabled: next(2) == 0,
        across_tiles: next(2) == 0,
        sao_enabled: true,
    };
    let mut pic = Picture::new(w, h, sub_w, sub_h).expect("picture");
    let (max, spread) = ((1u32 << depth) - 1, 1 + next(6));
    for plane in [&mut pic.y, &mut pic.cb, &mut pic.cr] {
        let base = [0, max / 2, max - spread][next(3) as usize];
        for v in plane.data.iter_mut() {
            *v = (base + next(spread + 1)) as u16;
        }
    }
    if next(2) == 0 {
        for f in pic.cu_flags.iter_mut() {
            *f = [0, 0, 0, flags::PCM, flags::TQ_BYPASS][next(5) as usize];
        }
    }
    (pic, info)
}

#[test]
fn matches_the_clause_on_random_pictures() {
    for seed in 1..1500u64 {
        let (mut want, info) = random_picture(seed);
        let (mut got, _) = random_picture(seed);
        by_clause(&mut want, &info);
        sao(&mut got, &info);
        assert_eq!(got.y.data, want.y.data, "seed {seed}: luma");
        assert_eq!(got.cb.data, want.cb.data, "seed {seed}: cb");
        assert_eq!(got.cr.data, want.cr.data, "seed {seed}: cr");
    }
}
