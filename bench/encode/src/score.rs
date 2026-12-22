//! Decoding each output back and comparing it with the source.

use crate::corpus::{Rgb, psnr, rgb_from_yuv420};
use crate::encoders::Output;

pub struct Score {
    pub exact: bool,
    pub psnr: f64,
    pub decoder: String,
}

pub fn score(img: &Rgb, bytes: &[u8], output: Output) -> Score {
    let decoded: Result<(Vec<u8>, String), String> = match output {
        Output::Heic => heic(bytes),
        Output::AnnexB | Output::AnnexBLimited => {
            annexb(bytes, img, output == Output::AnnexBLimited)
        }
    };
    match decoded {
        Ok((rgb, decoder)) => Score {
            exact: rgb == img.data,
            psnr: psnr(&rgb, &img.data),
            decoder,
        },
        Err(e) => Score {
            exact: false,
            psnr: f64::NAN,
            decoder: format!("failed: {e}"),
        },
    }
}

fn heic(bytes: &[u8]) -> Result<(Vec<u8>, String), String> {
    let opts = heic_rs::DecodeOptions::default().with_layout(heic_rs::PixelLayout::Rgb8);
    match heic_rs::decode(bytes, &opts) {
        Ok(i) => Ok((i.data, "heic-rs".into())),
        Err(ours) => heif_dec(bytes).map_err(|e| format!("heic-rs: {ours}; heif-dec: {e}")),
    }
}

/// libheif's `heif-dec`, when heic-rs cannot read a file.
fn heif_dec(bytes: &[u8]) -> Result<(Vec<u8>, String), String> {
    let dir = std::env::temp_dir().join(format!("heic-rs-bench-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (src, dst) = (dir.join("in.heic"), dir.join("out.png"));
    std::fs::write(&src, bytes).map_err(|e| e.to_string())?;
    let st = std::process::Command::new("heif-dec")
        .arg(&src)
        .arg(&dst)
        .output()
        .map_err(|e| e.to_string())?;
    if !st.status.success() {
        return Err(String::from_utf8_lossy(&st.stderr).into_owned());
    }
    let rgb = crate::corpus::load(dst.to_str().unwrap_or_default());
    Ok((rgb.data, "heif-dec".into()))
}

fn annexb(bytes: &[u8], img: &Rgb, limited: bool) -> Result<(Vec<u8>, String), String> {
    let mut nals: Vec<&[u8]> = Vec::new();
    let mut starts = Vec::new();
    let mut i = 0;
    while i + 3 <= bytes.len() {
        if bytes[i] == 0 && bytes[i + 1] == 0 && bytes[i + 2] == 1 {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    for (k, &s) in starts.iter().enumerate() {
        let mut e = starts.get(k + 1).map(|&n| n - 3).unwrap_or(bytes.len());
        while e > s && bytes[e - 1] == 0 {
            e -= 1;
        }
        nals.push(&bytes[s..e]);
    }
    let kind = |n: &[u8]| (n[0] >> 1) & 63;
    let sets: Vec<&[u8]> = nals
        .iter()
        .copied()
        .filter(|n| (32..=34).contains(&kind(n)))
        .collect();
    let slices: Vec<&[u8]> = nals.iter().copied().filter(|n| kind(n) < 32).collect();
    let f = heic_rs::hevc::decode_still(&sets, &slices).map_err(|e| e.to_string())?;
    let (w, h) = (img.width as usize, img.height as usize);
    let (y, cb, cr) = if limited {
        let y: Vec<u16> =
            f.y.iter()
                .map(|&s| {
                    (((s as f32 - 16.0) * 255.0 / 219.0)
                        .round()
                        .clamp(0.0, 255.0)) as u16
                })
                .collect();
        let c = |v: &[u16]| -> Vec<u16> {
            v.iter()
                .map(|&s| {
                    (((s as f32 - 128.0) * 255.0 / 224.0 + 128.0)
                        .round()
                        .clamp(0.0, 255.0)) as u16
                })
                .collect()
        };
        (y, c(&f.cb), c(&f.cr))
    } else {
        (f.y.clone(), f.cb.clone(), f.cr.clone())
    };
    Ok((
        rgb_from_yuv420(&y, f.y_stride as usize, &cb, &cr, f.c_stride as usize, w, h),
        "heic-rs (raw HEVC)".into(),
    ))
}
