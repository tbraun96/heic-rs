//! Availability against clauses 6.5.2 and 6.4.1 as they are written.

use super::*;
use crate::hevc::decode::geom::tests::sps;
use crate::hevc::filter::CtbFilter;
use crate::hevc::ps::Pps;

/// `MinTbAddrZs` of the 4x4 block at `(x, y)`, bit by bit (clause 6.5.2).
fn z_address(g: &Geometry, x: usize, y: usize) -> u32 {
    let ctb = g.w_ctbs * (y >> g.ctb_log2) + (x >> g.ctb_log2);
    let shift = g.ctb_log2 - 2;
    let mut z = g.rs_to_ts[ctb] << (shift * 2);
    for i in 0..shift {
        let m = 1usize << i;
        z += if (x >> 2) & m != 0 { (m * m) as u32 } else { 0 };
        z += if (y >> 2) & m != 0 {
            2 * (m * m) as u32
        } else {
            0
        };
    }
    z
}

#[test]
fn every_neighbour_is_as_available_as_the_clause_says() {
    for (w, h, log2_ctb, cols, rows, slices) in [
        (200usize, 120usize, 4usize, 1, 1, 7),
        (200, 120, 5, 3, 2, 5),
        (264, 72, 6, 2, 1, 2),
        (128, 128, 6, 1, 1, 1),
        (8, 8, 4, 1, 1, 1),
    ] {
        let sps = sps(w, h, log2_ctb);
        let pps = Pps {
            num_tile_cols: cols,
            num_tile_rows: rows,
            uniform_spacing: true,
            ..Default::default()
        };
        let g = Geometry::new(&sps, &pps).expect("geometry");
        // Slices of equal length in tile scan order.
        let slice = |rs: usize| g.rs_to_ts[rs] * slices / g.size_ctbs as u32;
        let fi = FilterInfo {
            bit_depth_y: 8,
            bit_depth_c: 8,
            chroma_array_type: 1,
            sub_w: 2,
            sub_h: 2,
            ctb_log2: log2_ctb,
            pic_w_ctbs: g.w_ctbs,
            pic_h_ctbs: g.h_ctbs,
            chroma_qp_offsets: [0; 2],
            pcm_loop_filter_disabled: false,
            across_tiles: true,
            sao_enabled: false,
            ctb: vec![CtbFilter::default(); g.size_ctbs],
            tile_id: g.tile_id.clone(),
            slice_addr: (0..g.size_ctbs).map(slice).collect(),
        };
        let ctb = 1isize << log2_ctb;
        for rs in 0..g.size_ctbs {
            let near = Near::new(&sps, &g, &fi, rs);
            let (x0, y0) = ((rs % g.w_ctbs) << log2_ctb, (rs / g.w_ctbs) << log2_ctb);
            for at in 0..(ctb * ctb / 16) as usize {
                let (xc, yc) = (
                    x0 + 4 * (at % (ctb as usize / 4)),
                    y0 + 4 * (at / (ctb as usize / 4)),
                );
                if xc >= w || yc >= h {
                    continue;
                }
                for to in 0..4 * ctb {
                    // Around the block, one coding tree block to each side.
                    let d = to % (2 * ctb) - ctb;
                    let (dx, dy) = if to < 2 * ctb { (d, -1) } else { (-1, d) };
                    let (xn, yn) = (xc as isize + dx, yc as isize + dy);
                    let inside = xn >= 0 && yn >= 0 && xn < w as isize && yn < h as isize;
                    let want = inside && {
                        let (xn, yn) = (xn as usize, yn as usize);
                        let a = (yn >> log2_ctb) * g.w_ctbs + (xn >> log2_ctb);
                        z_address(&g, xn, yn) <= z_address(&g, xc, yc)
                            && slice(a) == slice(rs)
                            && g.tile_id[a] == g.tile_id[rs]
                    };
                    assert_eq!(
                        near.available((xc, yc), xn as usize, yn as usize),
                        want,
                        "{w}x{h}: ({xn}, {yn}) from ({xc}, {yc})"
                    );
                }
            }
        }
    }
}
