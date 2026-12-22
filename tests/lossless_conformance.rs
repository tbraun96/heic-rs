//! Decoding lossless files from an independent encoder.
//!
//! `tests/fixtures/encode/x265-lossless-444*.heic` were written by libheif's
//! `heif-enc` with x265 (`-L -p chroma=444 --matrix_coefficients=0
//! --full_range_flag=1`) from the PNG of the same stem; see the fixtures
//! README. They exercise the decoder's range-extension paths — 4:4:4,
//! `cu_transquant_bypass_flag`, the identity matrix, a monochrome alpha
//! plane — on a bitstream heic-rs did not write, and must decode to the
//! source PNG's bytes exactly.

use heic_rs::{DecodeOptions, PixelLayout, decode};

fn png_pixels(path: &str) -> (Vec<u8>, u32, u32) {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("PNG header");
    let mut data = vec![0; reader.output_buffer_size().expect("PNG fits in memory")];
    let info = reader.next_frame(&mut data).expect("PNG data");
    data.truncate(info.buffer_size());
    (data, info.width, info.height)
}

fn check(heic: &str, png: &str, layout: PixelLayout) {
    let dir = format!("{}/tests/fixtures/encode", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(format!("{dir}/{heic}")).expect("fixture");
    let (want, w, h) = png_pixels(&format!("{dir}/{png}"));
    let got = decode(&bytes, &DecodeOptions::default().with_layout(layout)).expect("decodes");
    assert_eq!((got.width, got.height), (w, h), "{heic}: size");
    assert!(got.data == want, "{heic}: decoded bytes differ from {png}");
}

#[test]
fn x265_lossless_444() {
    check(
        "x265-lossless-444.heic",
        "gradient-64x48.png",
        PixelLayout::Rgb8,
    );
}

#[test]
fn x265_lossless_444_odd_size() {
    check(
        "x265-lossless-444-odd.heic",
        "odd-17x13.png",
        PixelLayout::Rgb8,
    );
}

#[test]
fn x265_lossless_444_with_alpha() {
    check(
        "x265-lossless-444-alpha.heic",
        "alpha-33x21.png",
        PixelLayout::Rgba8,
    );
}
