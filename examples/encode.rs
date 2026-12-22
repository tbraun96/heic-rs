//! Encode a PNG to HEIC, then decode it back and report the size, the time and how close it came.
//!
//! ```text
//! cargo run --release --example encode -- tests/fixtures/gradient-512.ref.png out.heic lossless
//! cargo run --release --example encode -- tests/fixtures/gradient-512.ref.png out.heic 60
//! ```
//!
//! The PNG is read by the `png` crate (a dev-dependency); heic-rs itself reads and writes bytes only.

use heic_rs::{DecodeOptions, EncodeOptions, Image, PixelLayout, decode, encode};
use std::time::Instant;

fn read_png(path: &str) -> Result<Image, Box<dyn std::error::Error>> {
    let mut decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path)?));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    let mut data = vec![0; reader.output_buffer_size().ok_or("PNG too large")?];
    let info = reader.next_frame(&mut data)?;
    data.truncate(info.buffer_size());
    let layout = match info.color_type {
        png::ColorType::Rgb => PixelLayout::Rgb8,
        png::ColorType::Rgba => PixelLayout::Rgba8,
        png::ColorType::Grayscale => PixelLayout::Gray8,
        other => {
            return Err(
                format!("colour type {other:?}: convert to RGB, RGBA or grey first").into(),
            );
        }
    };
    Ok(Image {
        data,
        width: info.width,
        height: info.height,
        layout,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, src, dst, quality] = args.as_slice() else {
        eprintln!("usage: encode <in.png> <out.heic> <lossless | 0-100>");
        std::process::exit(2);
    };
    let options = match quality.as_str() {
        "lossless" => EncodeOptions::lossless(),
        q => EncodeOptions::lossy(q.parse()?),
    };
    let image = read_png(src)?;
    let start = Instant::now();
    let heic = encode(&image, &options)?;
    let took = start.elapsed();
    std::fs::write(dst, &heic)?;
    let back = decode(&heic, &DecodeOptions::default().with_layout(image.layout))?;
    let mse = back
        .data
        .iter()
        .zip(&image.data)
        .map(|(&a, &b)| (f64::from(a) - f64::from(b)).powi(2))
        .sum::<f64>()
        / image.data.len() as f64;
    let fidelity = if mse == 0.0 {
        "identical".to_string()
    } else {
        format!("{:.2} dB PSNR", 10.0 * (65025.0 / mse).log10())
    };
    println!(
        "{}x{} in {:.2} ms: {} bytes ({:.2} bits a pixel), {fidelity}",
        image.width,
        image.height,
        took.as_secs_f64() * 1e3,
        heic.len(),
        heic.len() as f64 * 8.0 / (f64::from(image.width) * f64::from(image.height)),
    );
    Ok(())
}
