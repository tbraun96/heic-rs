//! heic-rs against `heic` on the same files: whole file in, RGB8 out.
//!
//! ```text
//! cargo run --release --manifest-path bench/native/Cargo.toml -- <file.heic>...
//! ```
//!
//! For each file the decoders take turns: one decode to warm up, then nine, of
//! which the best counts. That cycle runs ten times over all files and the
//! lowest is reported, one JSON line a file. `heic` runs with the features its
//! README recommends and `parallel`; heic-rs also runs on one thread.

use std::time::Instant;

const CYCLES: usize = 10;
const RUNS: usize = 9;

/// A decoder: the file's bytes in, the number of RGB8 bytes out.
type Decode = fn(&[u8]) -> usize;

const DECODERS: [(&str, Decode); 3] = [
    ("ours_ms", |bytes| ours(bytes, None)),
    ("theirs_ms", theirs),
    ("serial_ms", |bytes| ours(bytes, Some(1))),
];

fn ours(bytes: &[u8], threads: Option<usize>) -> usize {
    let options = heic_rs::DecodeOptions::default()
        .with_layout(heic_rs::PixelLayout::Rgb8)
        .with_threads(threads);
    let image = heic_rs::decode(bytes, &options).expect("heic-rs decodes the file");
    image.data.len()
}

fn theirs(bytes: &[u8]) -> usize {
    let image = heic::DecoderConfig::new()
        .decode(bytes, heic::PixelLayout::Rgb8)
        .expect("heic decodes the file");
    image.data.len()
}

fn best_of_runs(decode: Decode, bytes: &[u8], expected: usize) -> f64 {
    assert_eq!(decode(bytes), expected, "a decoder gave another size");
    (0..RUNS).fold(f64::MAX, |best, _| {
        let started = Instant::now();
        let size = decode(std::hint::black_box(bytes));
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        std::hint::black_box(size);
        best.min(ms)
    })
}

fn main() {
    let files: Vec<(String, Vec<u8>)> = std::env::args()
        .skip(1)
        .map(|f| (f.clone(), std::fs::read(&f).expect("a readable file")))
        .collect();
    let mut best = vec![[f64::MAX; DECODERS.len()]; files.len()];
    for cycle in 0..CYCLES {
        for ((_, bytes), best) in files.iter().zip(&mut best) {
            let info = heic_rs::probe(bytes).expect("a HEIC file");
            let expected = info.width as usize * info.height as usize * 3;
            for turn in 0..DECODERS.len() {
                let at = (cycle + turn) % DECODERS.len();
                best[at] = best[at].min(best_of_runs(DECODERS[at].1, bytes, expected));
            }
        }
    }
    for ((file, bytes), best) in files.iter().zip(&best) {
        let info = heic_rs::probe(bytes).expect("a HEIC file");
        let name = std::path::Path::new(file)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let times: Vec<String> = DECODERS
            .iter()
            .zip(best)
            .map(|((key, _), ms)| format!("\"{key}\": {ms:.4}"))
            .collect();
        println!(
            "{{\"file\": \"{name}\", \"width\": {}, \"height\": {}, {}}}",
            info.width,
            info.height,
            times.join(", ")
        );
    }
}
