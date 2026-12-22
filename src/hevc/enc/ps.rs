//! The parameter sets and slice header of an encoded still picture
//! (clauses 7.3.2.1 to 7.3.2.3, 7.3.3, 7.3.6.1 and Annex E).

use super::Config;
use crate::hevc::bits::BitWriter;
use alloc::vec::Vec;

/// What `profile_tier_level()` says, worked out once for the VPS and the SPS.
#[derive(Clone, Copy)]
pub struct Profile {
    /// `general_profile_idc`: 1 (Main) or 4 (format range extensions).
    pub idc: u8,
    /// The nine range-extension constraint flags, `max_12bit` first; zero for Main.
    pub constraints: u16,
    /// `general_level_idc`.
    pub level: u8,
}

impl Profile {
    /// The profile and level a picture of this configuration conforms to.
    pub fn of(cfg: &Config) -> Profile {
        let level = level_idc(cfg.width as u64, cfg.height as u64);
        if !cfg.lossless && cfg.chroma == 1 {
            return Profile {
                idc: 1,
                constraints: 0,
                level,
            };
        }
        // max_12bit, max_10bit, max_8bit, max_422chroma, max_420chroma,
        // max_monochrome, intra, one_picture_only, lower_bit_rate: Main 4:4:4
        // Still Picture, or Monochrome for a single plane.
        let constraints = if cfg.chroma == 0 {
            0b1_1111_1001
        } else {
            0b1_1100_0111
        };
        Profile {
            idc: 4,
            constraints,
            level,
        }
    }
}

/// The lowest `general_level_idc` (Table A.8) whose `MaxLumaPs` holds the picture.
fn level_idc(w: u64, h: u64) -> u8 {
    const LEVELS: [(u64, u8); 8] = [
        (36_864, 30),
        (122_880, 60),
        (245_760, 63),
        (552_960, 90),
        (983_040, 93),
        (2_228_224, 120),
        (8_912_896, 150),
        (35_651_584, 180),
    ];
    let side = w.max(h);
    for (max_ps, idc) in LEVELS {
        if w * h <= max_ps && side * side <= 8 * max_ps {
            return idc;
        }
    }
    186
}

fn profile_tier_level(w: &mut BitWriter, p: Profile) {
    w.put(0, 2); // general_profile_space
    w.put(0, 1); // general_tier_flag
    w.put(u32::from(p.idc), 5);
    for j in 0..32u8 {
        let compatible = j == p.idc || (p.idc == 1 && j == 2);
        w.put(u32::from(compatible), 1);
    }
    w.put(0b1001, 4); // progressive, not interlaced, no packing constraint, frame only
    w.put(u32::from(p.constraints), 9);
    w.put(0, 32); // general_reserved_zero_34bits
    w.put(0, 2);
    w.put(0, 1); // general_inbld_flag
    w.put(u32::from(p.level), 8);
}

/// `video_parameter_set_rbsp()`.
pub fn vps(p: Profile) -> Vec<u8> {
    let mut w = BitWriter::default();
    w.put(0, 4); // vps_video_parameter_set_id
    w.put(3, 2); // vps_base_layer_internal_flag, vps_base_layer_available_flag
    w.put(0, 6); // vps_max_layers_minus1
    w.put(0, 3); // vps_max_sub_layers_minus1
    w.put(1, 1); // vps_temporal_id_nesting_flag
    w.put(0xffff, 16); // vps_reserved_0xffff_16bits
    profile_tier_level(&mut w, p);
    w.put(0, 1); // vps_sub_layer_ordering_info_present_flag
    w.ue(0); // vps_max_dec_pic_buffering_minus1
    w.ue(0); // vps_max_num_reorder_pics
    w.ue(0); // vps_max_latency_increase_plus1
    w.put(0, 6); // vps_max_layer_id
    w.ue(0); // vps_num_layer_sets_minus1
    w.put(0, 1); // vps_timing_info_present_flag
    w.put(0, 1); // vps_extension_flag
    w.rbsp_trailing();
    w.bytes
}

/// `seq_parameter_set_rbsp()`.
pub fn sps(cfg: &Config, p: Profile) -> Vec<u8> {
    let mut w = BitWriter::default();
    w.put(0, 4); // sps_video_parameter_set_id
    w.put(0, 3); // sps_max_sub_layers_minus1
    w.put(1, 1); // sps_temporal_id_nesting_flag
    profile_tier_level(&mut w, p);
    w.ue(0); // sps_seq_parameter_set_id
    w.ue(u32::from(cfg.chroma));
    if cfg.chroma == 3 {
        w.put(0, 1); // separate_colour_plane_flag
    }
    w.ue(cfg.coded_width as u32);
    w.ue(cfg.coded_height as u32);
    let (right, bottom) = (cfg.coded_width - cfg.width, cfg.coded_height - cfg.height);
    if right + bottom > 0 {
        let unit = if cfg.chroma == 1 { 2 } else { 1 };
        w.put(1, 1); // conformance_window_flag
        w.ue(0);
        w.ue((right / unit) as u32);
        w.ue(0);
        w.ue((bottom / unit) as u32);
    } else {
        w.put(0, 1);
    }
    w.ue(0); // bit_depth_luma_minus8
    w.ue(0); // bit_depth_chroma_minus8
    w.ue(0); // log2_max_pic_order_cnt_lsb_minus4
    w.put(1, 1); // sps_sub_layer_ordering_info_present_flag
    w.ue(0); // sps_max_dec_pic_buffering_minus1
    w.ue(0); // sps_max_num_reorder_pics
    w.ue(0); // sps_max_latency_increase_plus1
    w.ue(0); // log2_min_luma_coding_block_size_minus3: 8x8
    w.ue((cfg.ctb_log2 - 3) as u32);
    w.ue(0); // log2_min_luma_transform_block_size_minus2: 4x4
    w.ue((cfg.max_tb_log2 - 2) as u32);
    w.ue(0); // max_transform_hierarchy_depth_inter
    w.ue(cfg.max_tr_depth_intra);
    w.put(0, 1); // scaling_list_enabled_flag
    w.put(0, 1); // amp_enabled_flag
    w.put(0, 1); // sample_adaptive_offset_enabled_flag
    w.put(0, 1); // pcm_enabled_flag
    w.ue(0); // num_short_term_ref_pic_sets
    w.put(0, 1); // long_term_ref_pics_present_flag
    w.put(0, 1); // sps_temporal_mvp_enabled_flag
    w.put(0, 1); // strong_intra_smoothing_enabled_flag
    w.put(1, 1); // vui_parameters_present_flag
    vui(&mut w, cfg);
    w.put(0, 1); // sps_extension_present_flag
    w.rbsp_trailing();
    w.bytes
}

/// `vui_parameters()` carrying only `video_signal_type`.
fn vui(w: &mut BitWriter, cfg: &Config) {
    w.put(0, 1); // aspect_ratio_info_present_flag
    w.put(0, 1); // overscan_info_present_flag
    w.put(1, 1); // video_signal_type_present_flag
    w.put(5, 3); // video_format: unspecified
    w.put(u32::from(cfg.signal.full_range), 1);
    w.put(1, 1); // colour_description_present_flag
    w.put(u32::from(cfg.signal.primaries), 8);
    w.put(u32::from(cfg.signal.transfer), 8);
    w.put(u32::from(cfg.signal.matrix), 8);
    w.put(0, 1); // chroma_loc_info_present_flag
    w.put(0, 3); // neutral_chroma_indication, field_seq, frame_field_info_present
    w.put(0, 1); // default_display_window_flag
    w.put(0, 1); // vui_timing_info_present_flag
    w.put(0, 1); // bitstream_restriction_flag
}

/// `pic_parameter_set_rbsp()`.
pub fn pps(cfg: &Config) -> Vec<u8> {
    let mut w = BitWriter::default();
    w.ue(0); // pps_pic_parameter_set_id
    w.ue(0); // pps_seq_parameter_set_id
    w.put(0, 1); // dependent_slice_segments_enabled_flag
    w.put(0, 1); // output_flag_present_flag
    w.put(0, 3); // num_extra_slice_header_bits
    w.put(0, 1); // sign_data_hiding_enabled_flag
    w.put(0, 1); // cabac_init_present_flag
    w.ue(0); // num_ref_idx_l0_default_active_minus1
    w.ue(0); // num_ref_idx_l1_default_active_minus1
    w.se(i32::from(cfg.qp) - 26); // init_qp_minus26
    w.put(0, 1); // constrained_intra_pred_flag
    w.put(0, 1); // transform_skip_enabled_flag
    w.put(0, 1); // cu_qp_delta_enabled_flag
    w.se(0); // pps_cb_qp_offset
    w.se(0); // pps_cr_qp_offset
    w.put(0, 1); // pps_slice_chroma_qp_offsets_present_flag
    w.put(0, 2); // weighted_pred_flag, weighted_bipred_flag
    w.put(u32::from(cfg.lossless), 1); // transquant_bypass_enabled_flag
    w.put(0, 1); // tiles_enabled_flag
    w.put(0, 1); // entropy_coding_sync_enabled_flag
    // Deblocking crosses slice edges: lossy pictures have no seams where the slices meet.
    w.put(u32::from(!cfg.lossless), 1); // pps_loop_filter_across_slices_enabled_flag
    w.put(1, 1); // deblocking_filter_control_present_flag
    w.put(0, 1); // deblocking_filter_override_enabled_flag
    // Lossless pictures have nothing to deblock; lossy ones are deblocked by the decoder.
    w.put(u32::from(cfg.lossless), 1); // pps_deblocking_filter_disabled_flag
    if !cfg.lossless {
        w.se(0); // pps_beta_offset_div2
        w.se(0); // pps_tc_offset_div2
    }
    w.put(0, 1); // pps_scaling_list_data_present_flag
    w.put(0, 1); // lists_modification_present_flag
    w.ue(0); // log2_parallel_merge_level_minus2
    w.put(0, 1); // slice_segment_header_extension_present_flag
    w.put(0, 1); // pps_extension_present_flag
    w.rbsp_trailing();
    w.bytes
}
