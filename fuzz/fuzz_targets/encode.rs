//! The encoder's round-trip property: any image the encoder accepts comes back from the decoder
//! byte for byte in lossless mode, and decodes at the right size in lossy mode. The first bytes
//! choose the size, the layout and the mode; the rest are the pixels, repeated to fill.
#![no_main]

use heic_rs::{DecodeOptions, EncodeOptions, Image, PixelLayout, decode, encode};
use libfuzzer_sys::fuzz_target;

const LAYOUTS: [PixelLayout; 5] = [
    PixelLayout::Rgb8,
    PixelLayout::Rgba8,
    PixelLayout::Bgr8,
    PixelLayout::Bgra8,
    PixelLayout::Gray8,
];

fuzz_target!(|data: &[u8]| {
    let [w, h, layout, mode, pixels @ ..] = data else {
        return;
    };
    // Up to 160x160: past the first 128-row slice, so slice boundaries are reached, and small
    // enough to run many times a second.
    let (width, height) = (u32::from(w % 160) + 1, u32::from(h % 160) + 1);
    let layout = LAYOUTS[usize::from(*layout) % LAYOUTS.len()];
    let len = (width * height) as usize * layout.bytes_per_pixel();
    let data: Vec<u8> = if pixels.is_empty() {
        vec![0; len]
    } else {
        pixels.iter().copied().cycle().take(len).collect()
    };
    let image = Image { data, width, height, layout };
    let lossless = mode & 0x80 == 0;
    let options = if lossless {
        EncodeOptions::lossless()
    } else {
        EncodeOptions::lossy(mode % 101)
    }
    .with_threads(Some(1));
    let heic = encode(&image, &options).expect("a valid image encodes");
    let back = decode(&heic, &DecodeOptions::default().with_layout(layout)).expect("our own file decodes");
    assert_eq!((back.width, back.height), (width, height));
    if lossless {
        assert!(back.data == image.data, "lossless round trip changed the pixels");
    }
});
