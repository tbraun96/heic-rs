//! The encoder's end-to-end property: PNG -> pixels -> heic-rs encode ->
//! heic-rs decode gives back exactly the PNG's bytes, in lossless mode.
//!
//! The PNGs are decoded by the `png` crate, not by anything in this crate, so
//! the expected bytes do not depend on the code under test. The sources are
//! `tests/fixtures/encode/*.png` (made by `scripts/gen-encode-pngs.py`: odd and
//! tiny sizes, grey, alpha, noise, a grid) and the synthetic photo, gradient
//! and checkerboard reference images.

use heic_rs::{DecodeOptions, EncodeOptions, Image, PixelLayout, decode, encode};

/// The PNG's pixels, in the layout of its colour type.
fn read_png(path: &str) -> Image {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::IDENTITY);
    let mut reader = decoder
        .read_info()
        .unwrap_or_else(|e| panic!("{path}: {e}"));
    let size = reader.output_buffer_size().expect("PNG fits in memory");
    let mut data = vec![0; size];
    let info = reader
        .next_frame(&mut data)
        .unwrap_or_else(|e| panic!("{path}: {e}"));
    data.truncate(info.buffer_size());
    assert_eq!(
        info.bit_depth,
        png::BitDepth::Eight,
        "{path}: 8-bit sources only"
    );
    let layout = match info.color_type {
        png::ColorType::Rgb => PixelLayout::Rgb8,
        png::ColorType::Rgba => PixelLayout::Rgba8,
        png::ColorType::Grayscale => PixelLayout::Gray8,
        other => panic!("{path}: colour type {other:?} is not a test source"),
    };
    Image {
        data,
        width: info.width,
        height: info.height,
        layout,
    }
}

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// Encodes losslessly, decodes into the source's layout, and demands equality.
fn round_trip(name: &str) {
    let src = read_png(&fixture(name));
    let heic =
        encode(&src, &EncodeOptions::lossless()).unwrap_or_else(|e| panic!("{name}: encode: {e}"));
    let back = decode(&heic, &DecodeOptions::default().with_layout(src.layout))
        .unwrap_or_else(|e| panic!("{name}: decode: {e}"));
    assert_eq!(
        (back.width, back.height),
        (src.width, src.height),
        "{name}: size"
    );
    let differ = back
        .data
        .iter()
        .zip(&src.data)
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        back.data == src.data,
        "{name}: {differ} of {} bytes differ after a lossless round trip",
        src.data.len()
    );
    if let Ok(dir) = std::env::var("HEIC_RS_ENCODE_OUT") {
        // For the independent-decoder check in CI: keep each file beside a
        // name that says what it must decode to.
        let stem = name
            .rsplit('/')
            .next()
            .unwrap_or(name)
            .trim_end_matches(".png");
        std::fs::write(format!("{dir}/{stem}.heic"), &heic).expect("write the encoded file");
    }
}

macro_rules! round_trips {
    ($($test:ident: $name:expr,)*) => {$(
        #[test]
        fn $test() {
            round_trip($name);
        }
    )*};
}

round_trips! {
    one_pixel: "encode/one-1x1.png",
    odd_size: "encode/odd-17x13.png",
    gradient: "encode/gradient-64x48.png",
    noise: "encode/noise-40x40.png",
    rgba_varying_alpha: "encode/alpha-33x21.png",
    rgba_opaque: "encode/opaque-alpha-24x24.png",
    grey: "encode/grey-31x9.png",
    grid_of_tiles: "encode/grid-530x520.png",
    photo: "photo-2048.ref.png",
    gradient_512: "gradient-512.ref.png",
    checkerboard: "checker-1024.ref.png",
}

/// The test can fail: a lossless file with one coded byte changed decodes to
/// different pixels or not at all. Without this, a decoder that ignored its
/// input would pass every test above.
#[test]
fn a_corrupted_file_does_not_round_trip() {
    let src = read_png(&fixture("encode/gradient-64x48.png"));
    let mut heic = encode(&src, &EncodeOptions::lossless()).expect("encode");
    // The last bytes of the file are slice data (`mdat` comes last).
    let at = heic.len() - 40;
    heic[at] ^= 0x55;
    let opts = DecodeOptions::default().with_layout(src.layout);
    if let Ok(back) = decode(&heic, &opts) {
        assert_ne!(
            back.data, src.data,
            "a corrupted slice decoded to the source"
        );
    }
}

/// Lossy mode stays close: a floor on quality, not a reference value.
#[test]
fn lossy_is_close() {
    let src = read_png(&fixture("gradient-512.ref.png"));
    for q in [30u8, 60, 90] {
        let heic = encode(&src, &EncodeOptions::lossy(q)).expect("encode");
        let back =
            decode(&heic, &DecodeOptions::default().with_layout(src.layout)).expect("decode");
        let mse = back
            .data
            .iter()
            .zip(&src.data)
            .map(|(&a, &b)| (f64::from(a) - f64::from(b)).powi(2))
            .sum::<f64>()
            / src.data.len() as f64;
        let psnr = 10.0 * (255.0f64 * 255.0 / mse.max(1e-9)).log10();
        assert!(psnr > 38.0, "q{q}: {psnr:.2} dB");
    }
}
