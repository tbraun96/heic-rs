//! Encode each image with every encoder, alternately, and write JSON lines of what each produced and how long it took.
//!
//! ```text
//! cargo run --release --features copyleft,libheif -- --runs 9 --out results.jsonl img.png ...
//! ```
//!
//! For each image every encoder runs once as a warm-up (its output is kept and scored), then
//! `runs` rounds follow, each encoder once per round in an order rotated every round, so that
//! whatever else the machine was doing falls on all of them alike. Each encoder's round times are
//! written as one line once the rounds are done.

#[cfg(feature = "copyleft")]
mod copyleft;
mod corpus;
mod encoders;
#[cfg(feature = "libheif")]
mod libheif;
mod raw;
mod score;
mod versions;

use std::io::Write;
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut runs, mut quality, mut qp, mut out, mut images) =
        (9usize, 50u8, None, String::from("results.jsonl"), vec![]);
    let mut only: Option<String> = None;
    let mut mode: Option<encoders::Mode> = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--runs" => runs = args.next().and_then(|v| v.parse().ok()).expect("--runs N"),
            "--quality" => {
                quality = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .expect("--quality Q")
            }
            "--qp" => {
                qp = Some(
                    args.next()
                        .and_then(|v| v.parse::<u8>().ok())
                        .expect("--qp QP"),
                )
            }
            "--out" => out = args.next().expect("--out PATH"),
            "--only" => only = args.next(),
            "--lossless-only" => mode = Some(encoders::Mode::Lossless),
            "--lossy-only" => mode = Some(encoders::Mode::Lossy),
            _ => images.push(a),
        }
    }
    let run_id = std::env::var("RUN_ID").unwrap_or_else(|_| {
        format!(
            "{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        )
    });
    let machine = std::env::var("MACHINE").unwrap_or_default();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&out)
        .expect("open output");
    // Encoders that take a QP get the one heic-rs's quality maps to, so a sweep compares like with like.
    let qp = qp.unwrap_or(((51 * (100 - u32::from(quality)) + 50) / 100) as u8);
    for path in &images {
        let img = corpus::load(path);
        let yuv = corpus::yuv420(&img);
        let encs: Vec<_> = encoders::all(quality, qp)
            .into_iter()
            .filter(|e| only.as_deref().is_none_or(|o| e.name.contains(o)))
            .filter(|e| mode.is_none_or(|m| e.mode == m))
            .collect();
        let head = |e: &encoders::Enc| {
            format!(
                "\"run\":\"{run_id}\",\"machine\":\"{machine}\",\"image\":\"{}\",\"width\":{},\"height\":{},\"encoder\":\"{}\",\"version\":\"{}\",\"mode\":\"{}\",\"quality\":{},\"qp\":{qp},\"config\":\"{}\"",
                img.name,
                img.width,
                img.height,
                e.name,
                e.version,
                if e.mode == encoders::Mode::Lossless {
                    "lossless"
                } else {
                    "lossy"
                },
                if e.mode == encoders::Mode::Lossless {
                    "null".to_string()
                } else {
                    quality.to_string()
                },
                e.config
            )
        };
        for e in &encs {
            let t = Instant::now();
            let bytes = (e.run)(&img, &yuv);
            let warm = t.elapsed().as_secs_f64() * 1e3;
            let s = score::score(&img, &bytes, e.output);
            let psnr = if s.psnr.is_infinite() {
                "null".into()
            } else {
                format!("{:.3}", s.psnr)
            };
            writeln!(file, "{{{},\"phase\":\"result\",\"bytes\":{},\"exact\":{},\"psnr\":{},\"decoded_by\":\"{}\",\"warmup_ms\":{warm:.3}}}",
                head(e), bytes.len(), s.exact, psnr, s.decoder).expect("write");
            eprintln!(
                "{} {} [{}]: {} bytes, exact {}, psnr {psnr}, {warm:.1} ms ({})",
                img.name,
                e.name,
                e.config,
                bytes.len(),
                s.exact,
                s.decoder
            );
        }
        // One line per encoder and image: the times of its rounds, in round order.
        let mut times = vec![Vec::with_capacity(runs); encs.len()];
        for round in 0..runs {
            for k in 0..encs.len() {
                let i = (k + round) % encs.len();
                let t = Instant::now();
                let bytes = (encs[i].run)(&img, &yuv);
                times[i].push(t.elapsed().as_secs_f64() * 1e3);
                std::hint::black_box(bytes);
            }
        }
        for (e, ms) in encs.iter().zip(&times) {
            let ms: Vec<String> = ms.iter().map(|v| format!("{v:.4}")).collect();
            writeln!(
                file,
                "{{{},\"phase\":\"time\",\"ms\":[{}]}}",
                head(e),
                ms.join(",")
            )
            .expect("write");
        }
    }
}
