use super::*;
use crate::hevc::bits::BitWriter;

/// Near the largest magnitude `se(v)` can carry.
const FAR: i32 = i32::MAX - 1;

/// `scaling_list_data()` whose first 8x8-and-up list of `size_id` starts with the values given;
/// every list before it is the default one.
fn with(size_id: usize, dc: Option<i32>, first_delta: i32) -> Result<ScalingListData> {
    let mut w = BitWriter::default();
    for _ in 0..size_id * 6 {
        w.put(0, 1);
        w.ue(0);
    }
    w.put(1, 1);
    if let Some(dc) = dc {
        w.se(dc);
    }
    w.se(first_delta);
    for _ in 0..4096 {
        w.put(0b1, 1);
    }
    w.rbsp_trailing();
    let bytes = w.bytes;
    let mut d = ScalingListData::default();
    parse(&mut BitReader::new(&bytes), &mut d).map(|()| d)
}

#[test]
fn a_delta_outside_a_signed_byte_is_refused() {
    for delta in [-129, 128, -FAR, FAR] {
        assert!(
            matches!(
                with(0, None, delta),
                Err(Error::InvalidData("scaling_list_delta_coef out of range"))
            ),
            "{delta}"
        );
    }
}

#[test]
fn a_dc_coefficient_outside_a_byte_is_refused() {
    for dc in [-8, 248, -FAR, FAR] {
        assert!(
            matches!(
                with(2, Some(dc), 0),
                Err(Error::InvalidData("scaling_list_dc_coef out of range"))
            ),
            "{dc}"
        );
    }
}

#[test]
fn a_delta_at_the_ends_of_its_range_wraps_as_the_standard_says() {
    // nextCoef starts at 8 and is taken modulo 256 (7.3.4).
    assert_eq!(with(0, None, 127).expect("127").lists[0][0][0], 135);
    assert_eq!(with(0, None, -128).expect("-128").lists[0][0][0], 136);
}
