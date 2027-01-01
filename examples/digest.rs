//! Print a checksum of the pixels of HEIF files: what `bench/browser/pixels.mjs`
//! holds a browser's decode against.
//!
//! ```text
//! cargo run --release --example digest -- a.heic b.heic
//! ```
//!
//! One line a file: 32-bit FNV-1a over its RGBA bytes, then its name.

use heic_rs::{DecodeOptions, PixelLayout};

fn main() {
    let options = DecodeOptions::default().with_layout(PixelLayout::Rgba8);
    for file in std::env::args().skip(1) {
        match heic_rs::io::decode_file(&file, &options) {
            Ok(image) => println!("{} {file}", fnv1a(&image.data)),
            Err(e) => {
                eprintln!("{file}: {e}");
                std::process::exit(1);
            }
        }
    }
}

fn fnv1a(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |hash, byte| {
        (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    })
}
