//! Golden vectors: one small stream for each clause that a decoder can get
//! wrong without an ordinary file showing it.
//!
//! The streams in `tests/fixtures/hevc/clauses` are valid HEVC that no common
//! encoder writes: a generator chose the syntax elements at random. What they
//! decode to is settled by HM 18.0, the reference software of the standard
//! (Rec. ITU-T H.265.2); `scripts/clause-vectors.py` prints the checksums below
//! from it.

use super::decode_annexb;

macro_rules! vectors {
    ($($name:ident: $file:literal, $sum:literal;)*) => {$(
        #[test]
        fn $name() {
            check(
                include_bytes!(concat!("../../tests/fixtures/hevc/clauses/", $file, ".hevc")),
                $sum,
            );
        }
    )*};
}

vectors! {
    // 8.7.3.2: the four bands of a band offset go round from band 31 to band 0.
    sao_bands_wrap: "sao-band-wrap", 0x6458_7a17_f8ae_001b;
    // 8.7.3.2: between two slices the flag of the later one decides.
    sao_edges_ask_the_later_slice: "sao-across-slices", 0x7963_6fc1_140a_c1bb;
    // 8.7.2.5.5: deblocking leaves out the chroma QP offset of the slice.
    deblocking_has_no_slice_offset: "deblock-slice-chroma-qp", 0xeb56_d822_3fe6_6771;
    // 9.3.1: with no block above and to the right, a wavefront row starts afresh.
    wavefronts_one_block_wide: "wpp-one-ctb-wide", 0x9ef9_d463_4c4f_20c1;
    // 9.3.1: every row of a tile is a wavefront of its own.
    wavefronts_in_tiles: "wpp-tiles", 0x5839_c675_de5c_7eb1;
    // 9.3.2.5: a wavefront takes over the Rice statistics too.
    wavefronts_keep_rice_statistics: "wpp-persistent-rice", 0xba63_8639_7477_cee1;
    // 7.4.7.1 and 9.3.1: a dependent slice segment goes on where the last ended,
    dependent_segments: "dependent-slices", 0x7c1a_5579_14dc_f765;
    // 8.6.1: and so does the prediction of its quantiser.
    dependent_segments_keep_the_quantiser: "dependent-slices-qp", 0x8061_32d1_7603_8287;
    // 8.4.3: in 4:4:4 each quarter of an NxN coding unit has its chroma mode.
    chroma_modes_go_by_position: "chroma-modes-444", 0x1e71_f9c6_7d49_353c;
    // 8.6.2: the residual of a lossless 4x4 block may be rotated,
    bypassed_blocks_rotate: "bypass-rotation", 0x7086_8b16_1195_8b7d;
    // and blocks of other sizes never are.
    larger_blocks_do_not_rotate: "skip-rotation-4x4-only", 0x14ac_4c29_d03d_d965;
    // 9.3.3.11: persistent adaptation lets the Rice parameter pass 4.
    rice_parameter_passes_four: "persistent-rice", 0xdf55_5b19_17f5_f522;
    // 7.4.5, Table 7-5: the default 4x4 scaling list is flat.
    default_4x4_scaling_list: "scaling-4x4-default", 0x4a0d_8b4b_c451_9827;
}

/// FNV-1a over every sample of Y, Cb and Cr, as two bytes, the low one first.
fn check(stream: &[u8], expected: u64) {
    let f = decode_annexb(stream).expect("decode");
    let (w, h) = (f.width as usize, f.height as usize);
    let (cw, ch) = f.chroma.chroma_size(f.width, f.height);
    let chroma = (cw as usize, ch as usize, f.c_stride as usize);
    let mut sum = 0xcbf2_9ce4_8422_2325u64;
    for (plane, (w, h, stride)) in [
        (&f.y, (w, h, f.y_stride as usize)),
        (&f.cb, chroma),
        (&f.cr, chroma),
    ] {
        for row in plane.chunks(stride.max(1)).take(h) {
            for byte in row[..w].iter().flat_map(|v| v.to_le_bytes()) {
                sum = (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    assert_eq!(
        sum, expected,
        "{sum:#x} is not the reference's {expected:#x}"
    );
}
