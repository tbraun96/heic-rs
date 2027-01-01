//! Tests for the limits of clause 7.4.3.3 on what a picture parameter set adds
//! to the chroma quantisers and how far it scales the SAO offsets.

use super::{chroma_qp_offset, parse};
use crate::hevc::bits::{BitReader, BitWriter};
use alloc::vec::Vec;

/// A picture parameter set with these chroma offsets and SAO scales.
fn pps(cb: i32, cr: i32, listed: i32, scale: u32) -> Vec<u8> {
    let mut w = BitWriter::default();
    w.ue(0); // pps_pic_parameter_set_id
    w.ue(0); // pps_seq_parameter_set_id
    w.put(0, 7); // dependent slices, output flag, 3 header bits, sign hiding, cabac_init
    w.ue(0); // num_ref_idx_l0_default_active_minus1
    w.ue(0); // num_ref_idx_l1_default_active_minus1
    w.se(0); // init_qp_minus26
    w.put(0, 3); // constrained intra, transform skip, cu_qp_delta
    w.se(cb); // pps_cb_qp_offset
    w.se(cr); // pps_cr_qp_offset
    w.put(0, 10); // all flags from slice chroma offsets to the scaling lists' and the lists'
    w.ue(0); // log2_parallel_merge_level_minus2
    w.put(0, 1); // slice_segment_header_extension_present_flag
    w.put(0b1_1000_0000, 9); // pps_extension_present_flag, pps_range_extension_flag
    w.put(0, 1); // cross_component_prediction_enabled_flag
    w.put(1, 1); // chroma_qp_offset_list_enabled_flag
    w.ue(0); // diff_cu_chroma_qp_offset_depth
    w.ue(0); // chroma_qp_offset_list_len_minus1
    w.se(listed); // cb_qp_offset_list[0]
    w.se(0); // cr_qp_offset_list[0]
    w.ue(scale); // log2_sao_offset_scale_luma
    w.ue(scale); // log2_sao_offset_scale_chroma
    w.rbsp_trailing();
    w.bytes
}

#[test]
fn the_ends_of_the_ranges_are_read() {
    let p = parse(&pps(-12, 12, -12, 6)).expect("the PPS parses");
    assert_eq!((p.cb_qp_offset, p.cr_qp_offset), (-12, 12));
    assert_eq!(p.cb_qp_offset_list, [-12]);
    assert_eq!((p.sao_offset_scale_luma, p.sao_offset_scale_chroma), (6, 6));
}

#[test]
fn values_outside_the_ranges_are_refused() {
    for (cb, cr, listed, scale) in [
        (13, 0, 0, 0),
        (0, -13, 0, 0),
        (i32::MAX, 0, 0, 0),
        (0, 0, 13, 0),
        (0, 0, 0, 7),
        (0, 0, 0, 40),
    ] {
        assert!(
            parse(&pps(cb, cr, listed, scale)).is_err(),
            "{cb} {cr} {listed} {scale}"
        );
    }
}

#[test]
fn a_slice_keeps_the_sum_of_the_offsets_in_range() {
    let read = |base, offset| {
        let mut w = BitWriter::default();
        w.se(offset);
        w.rbsp_trailing();
        chroma_qp_offset(&mut BitReader::new(&w.bytes), base)
    };
    assert_eq!(read(-4, 12).expect("8 is in range"), 12);
    assert!(read(1, 12).is_err());
    assert!(read(-1, -12).is_err());
    assert!(read(-6, 13).is_err());
}
