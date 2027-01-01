//! Every encoder benchmarked, called through its documented API.

use crate::corpus::Rgb;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Lossless,
    Lossy,
}

/// What an encoder produced: a HEIC file, or a raw Annex-B HEVC stream.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Heic,
    /// Raw HEVC of our own full-range BT.601 planes.
    AnnexB,
    /// Raw HEVC of the encoder's own limited-range BT.601 conversion.
    AnnexBLimited,
}

pub type Run = Box<dyn Fn(&Rgb, &[Vec<u8>; 3]) -> Vec<u8>>;

pub struct Enc {
    pub name: &'static str,
    pub version: &'static str,
    pub mode: Mode,
    pub config: String,
    pub output: Output,
    pub run: Run,
}

fn enc(
    name: &'static str,
    version: &'static str,
    mode: Mode,
    config: &str,
    output: Output,
    run: Run,
) -> Enc {
    Enc {
        name,
        version,
        mode,
        config: config.to_string(),
        output,
        run,
    }
}

fn heic_rs(opts: heic_rs::EncodeOptions) -> Run {
    Box::new(move |img, _| {
        let image = heic_rs::Image {
            data: img.data.clone(),
            width: img.width,
            height: img.height,
            layout: heic_rs::PixelLayout::Rgb8,
        };
        heic_rs::encode(&image, &opts).expect("heic-rs encodes")
    })
}

pub fn all(quality: u8, qp: u8) -> Vec<Enc> {
    use Mode::*;
    use Output::*;
    let mut out = vec![
        enc(
            "heic-rs",
            heic_rs_version(),
            Lossless,
            "lossless",
            Heic,
            heic_rs(heic_rs::EncodeOptions::lossless()),
        ),
        enc(
            "heic-rs",
            heic_rs_version(),
            Lossless,
            "lossless, 1 thread",
            Heic,
            heic_rs(heic_rs::EncodeOptions::lossless().with_threads(Some(1))),
        ),
        enc(
            "heic-rs",
            heic_rs_version(),
            Lossy,
            &format!("q{quality}"),
            Heic,
            heic_rs(heic_rs::EncodeOptions::lossy(quality)),
        ),
        enc(
            "heic-rs",
            heic_rs_version(),
            Lossy,
            &format!("q{quality}, 1 thread"),
            Heic,
            heic_rs(heic_rs::EncodeOptions::lossy(quality).with_threads(Some(1))),
        ),
    ];
    // Fast and Medium on every core, and Fast on one thread beside heic-rs on one thread.
    let fast = heifer::EncodeSpeed::Fast;
    for (speed, threads, label) in [
        (fast, 0, "Fast"),
        (heifer::EncodeSpeed::Medium, 0, "Medium"),
        (fast, 1, "Fast, 1 thread"),
    ] {
        let o = heifer::EncodeOptions::new()
            .with_speed(speed)
            .with_max_threads(threads);
        let lossless = o.clone().with_format(heifer::EncodeFormat::Lossless);
        let cfg = format!("Lossless, {label}");
        out.push(enc(
            "heifer",
            "1.9.0",
            Lossless,
            &cfg,
            Heic,
            heifer(lossless),
        ));
        let lossy = o
            .with_format(heifer::EncodeFormat::Ycbcr420)
            .with_quality(quality);
        let cfg = format!("4:2:0 q{quality}, {label}");
        out.push(enc("heifer", "1.9.0", Lossy, &cfg, Heic, heifer(lossy)));
    }
    let mut c = hpvca::EncodeConfig::default();
    c.lossless = true;
    c.chroma = hpvca::ChromaFormat::Yuv444;
    out.push(enc(
        "hpvca",
        "0.2.4",
        Lossless,
        "lossless 4:4:4, Fast",
        Heic,
        Box::new(move |img, _| {
            hpvca::encode_rgb(&img.data, img.width, img.height, &c).expect("hpvca")
        }),
    ));
    let mut c = hpvca::EncodeConfig::default();
    c.quality = quality;
    c.chroma = hpvca::ChromaFormat::Yuv420;
    out.push(enc(
        "hpvca",
        "0.2.4",
        Lossy,
        &format!("4:2:0 q{quality}, Fast"),
        Heic,
        Box::new(move |img, _| {
            hpvca::encode_rgb(&img.data, img.width, img.height, &c).expect("hpvca")
        }),
    ));
    out.push(enc(
        "jflib-img-heif",
        "0.2.2",
        Lossless,
        "IOF_LOSSLESS",
        Heic,
        jflib(true, quality),
    ));
    out.push(enc(
        "jflib-img-heif",
        "0.2.2",
        Lossy,
        &format!("4:2:0 q{quality}"),
        Heic,
        jflib(false, quality),
    ));
    out.push(enc(
        "oxideav-heif",
        "0.0.16",
        Lossless,
        "pcm (uncompressed)",
        Heic,
        Box::new(|img, _| {
            let o = oxideav_heif::EncodeOptions::default().with_hevc_mode("pcm".into());
            oxideav_heif::encode_rgb8(img.width, img.height, &img.data, &o).expect("oxideav")
        }),
    ));
    out.push(enc(
        "oxideav-heif",
        "0.0.16",
        Lossy,
        &format!("qp{qp}"),
        Heic,
        Box::new(move |img, _| {
            let o = oxideav_heif::EncodeOptions::default().with_qp(qp);
            oxideav_heif::encode_rgb8(img.width, img.height, &img.data, &o).expect("oxideav")
        }),
    ));
    out.extend(crate::raw::encoders(qp));
    #[cfg(feature = "copyleft")]
    out.extend(crate::copyleft::encoders(qp));
    #[cfg(feature = "libheif")]
    out.extend(crate::libheif::encoders(quality));
    out
}

/// The version under test: this checkout.
pub fn heic_rs_version() -> &'static str {
    include_str!("../../../Cargo.toml")
        .lines()
        .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
        .expect("Cargo.toml states the version")
}

fn heifer(o: heifer::EncodeOptions) -> Run {
    Box::new(move |img, _| {
        heifer::encode_rgb8(img.width, img.height, &img.data, &o).expect("heifer")
    })
}

fn jflib(lossless: bool, quality: u8) -> Run {
    use gfx::{FMT_ARGB, Surface};
    use img_core::{IOF_LOSSLESS, ImgOpt};
    Box::new(move |img, _| {
        let mut sf = Surface::new(img.width as i32, img.height as i32, FMT_ARGB);
        let stride = sf.stride as usize;
        for y in 0..img.height as usize {
            for x in 0..img.width as usize {
                let p = &img.data[(y * img.width as usize + x) * 3..];
                sf.px[y * stride + x * 4..y * stride + x * 4 + 4]
                    .copy_from_slice(&[p[2], p[1], p[0], 255]);
            }
        }
        let opt = if lossless {
            ImgOpt {
                flags: IOF_LOSSLESS,
                ..Default::default()
            }
        } else {
            ImgOpt {
                quality: quality as _,
                chroma: 420,
                ..Default::default()
            }
        };
        let mut out = Vec::new();
        let rc = img_heif::encode(&sf, &opt, &mut out);
        assert!(rc >= 0, "jflib rc {rc}");
        out
    })
}
