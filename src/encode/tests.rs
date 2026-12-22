//! Whole files: encode an image, decode the file, compare.

use super::{EncodeOptions, encode};
use crate::image::{DecodeOptions, Image, PixelLayout};
use alloc::vec::Vec;

fn image(w: u32, h: u32, layout: PixelLayout, seed: u32) -> Image {
    let bpp = layout.bytes_per_pixel();
    let mut rng = seed.max(1);
    let mut data = Vec::with_capacity(w as usize * h as usize * bpp);
    for y in 0..h {
        for x in 0..w {
            for c in 0..bpp as u32 {
                rng ^= rng << 13;
                rng ^= rng >> 17;
                rng ^= rng << 5;
                let smooth = (x * 3 + y * 2 + c * 70) & 255;
                data.push(((smooth + (rng % 9)) & 255) as u8);
            }
        }
    }
    Image {
        data,
        width: w,
        height: h,
        layout,
    }
}

fn lossless(w: u32, h: u32, layout: PixelLayout) {
    let img = image(w, h, layout, w * 7 + h);
    let file = encode(&img, &EncodeOptions::lossless()).expect("encodes");
    let out = crate::decode(&file, &DecodeOptions::default().with_layout(layout)).expect("decodes");
    assert_eq!((out.width, out.height), (w, h));
    assert!(out.data == img.data, "{w}x{h} {layout:?} is not bit-exact");
}

#[test]
fn lossless_files_decode_to_the_same_bytes() {
    for layout in [
        PixelLayout::Rgb8,
        PixelLayout::Rgba8,
        PixelLayout::Bgr8,
        PixelLayout::Gray8,
    ] {
        for (w, h) in [(1, 1), (17, 13), (64, 64), (513, 40), (600, 1030)] {
            lossless(w, h, layout);
        }
    }
}

#[test]
fn bad_input_is_refused() {
    let mut img = image(4, 4, PixelLayout::Rgb8, 1);
    img.data.pop();
    assert!(encode(&img, &EncodeOptions::lossless()).is_err());
    let img = image(4, 4, PixelLayout::Rgb8, 1);
    assert!(encode(&img, &EncodeOptions::lossy(101)).is_err());
    let img = image(4, 4, PixelLayout::Rgb16, 1);
    assert!(encode(&img, &EncodeOptions::lossless()).is_err());
}
