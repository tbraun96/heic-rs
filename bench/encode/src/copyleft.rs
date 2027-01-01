//! still265, GPL-2.0-or-later: benchmarked as a black box behind the `copyleft` feature.

use crate::encoders::{Enc, Mode, Output};

pub fn encoders(qp: u8) -> Vec<Enc> {
    use still265::{
        ColorSpace, Effort, HeicEncodeOptions, Image, RustStillHevcEncoder, encode_heic,
    };
    let lossy = move |img: &crate::corpus::Rgb, _: &[Vec<u8>; 3]| {
        let enc = RustStillHevcEncoder::new(Effort::Fast);
        let image = Image::from_rgb8(&img.data, img.width, img.height, ColorSpace::Srgb, false, 8);
        encode_heic(image, &enc, qp, HeicEncodeOptions::default()).expect("still265")
    };
    let near = |img: &crate::corpus::Rgb, _: &[Vec<u8>; 3]| {
        let enc = RustStillHevcEncoder::new(Effort::Fast);
        let image = Image::from_rgb8(&img.data, img.width, img.height, ColorSpace::Rgb, false, 8);
        encode_heic(image, &enc, 0, HeicEncodeOptions::default()).expect("still265")
    };
    vec![
        Enc {
            name: "still265",
            version: crate::versions::pinned("still265"),
            mode: Mode::Lossless,
            config: "RGB 4:4:4 qp0, Fast (near-lossless)".into(),
            output: Output::Heic,
            run: Box::new(near),
        },
        Enc {
            name: "still265",
            version: crate::versions::pinned("still265"),
            mode: Mode::Lossy,
            config: format!("qp{qp}, Fast"),
            output: Output::Heic,
            run: Box::new(lossy),
        },
    ]
}
