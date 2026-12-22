//! The slice header (clause 7.3.6.1) and the NAL unit wrapping (clause 7.3.1)
//! of an encoded still picture.

use super::Config;
use crate::hevc::bits::BitWriter;
use alloc::vec::Vec;

/// `slice_segment_header()` of the IDR slice whose first coding tree block is
/// `address` of the picture's `pic_ctbs`, byte-aligned.
pub fn slice_header(cfg: &Config, address: usize, pic_ctbs: usize) -> Vec<u8> {
    let mut w = BitWriter::default();
    w.put(u32::from(address == 0), 1); // first_slice_segment_in_pic_flag
    w.put(0, 1); // no_output_of_prior_pics_flag
    w.ue(0); // slice_pic_parameter_set_id
    if address > 0 {
        // slice_segment_address, in Ceil(Log2(PicSizeInCtbsY)) bits.
        let bits = usize::BITS - (pic_ctbs - 1).leading_zeros();
        w.put(address as u32, bits);
    }
    w.ue(2); // slice_type: I
    w.se(0); // slice_qp_delta
    if !cfg.lossless {
        w.put(1, 1); // slice_loop_filter_across_slices_enabled_flag
    }
    w.put(1, 1); // byte_alignment(): alignment_bit_equal_to_one
    while w.len_bits() % 8 != 0 {
        w.put(0, 1);
    }
    w.bytes
}

/// Wraps an RBSP in a two-byte NAL unit header, inserting emulation prevention bytes.
pub fn to_nal(nal_type: u8, rbsp: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rbsp.len() + rbsp.len() / 64 + 2);
    out.extend_from_slice(&[nal_type << 1, 1]);
    let mut zeros = 0usize;
    for &b in rbsp {
        if zeros >= 2 && b <= 3 {
            out.push(3);
            zeros = 0;
        }
        zeros = if b == 0 { zeros + 1 } else { 0 };
        out.push(b);
    }
    out
}
