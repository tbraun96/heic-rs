//! Pure-Rust HEVC encoders that write a raw bitstream rather than a HEIC file. They take
//! 4:2:0 planes, converted before the clock starts, and their output is scored as
//! Annex-B HEVC.

use crate::encoders::{Enc, Mode, Output};

fn annexb_from_lengths(out: &mut Vec<u8>, data: &[u8]) {
    let mut i = 0;
    while i + 4 <= data.len() {
        let n = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&data[i + 4..i + 4 + n]);
        i += 4 + n;
    }
}

pub fn encoders(qp: u8) -> Vec<Enc> {
    let mut v = Vec::new();
    v.push(Enc {
        name: "effectcraft-hevcenc",
        version: crate::versions::pinned("effectcraft-hevcenc"),
        mode: Mode::Lossy,
        config: format!("constant qp{qp}"),
        output: Output::AnnexB,
        run: Box::new(move |img, yuv| {
            use effectcraft_hevcenc::{Encoder, EncoderConfig, Frame, RateControl};
            let (w, h) = (img.width, img.height);
            let wide = |p: &Vec<u8>| p.iter().map(|&s| s as u16).collect::<Vec<u16>>();
            let (y, u, vv) = (wide(&yuv[0]), wide(&yuv[1]), wide(&yuv[2]));
            let mut c = EncoderConfig::new(w, h, 30, 1);
            c.rate = RateControl::ConstantQp(qp);
            c.keyint = 1;
            c.full_range = true;
            let mut e = Encoder::new(c).expect("effectcraft");
            let f = Frame {
                y: &y,
                u: &u,
                v: &vv,
                y_stride: w as usize,
                uv_stride: (w as usize).div_ceil(2),
            };
            let p = e.encode(&f);
            let mut out = Vec::new();
            for s in e.parameter_sets() {
                out.extend_from_slice(&[0, 0, 0, 1]);
                out.extend_from_slice(&s);
            }
            annexb_from_lengths(&mut out, &p.data);
            out
        }),
    });
    v.push(Enc {
        name: "nanocodec",
        version: crate::versions::pinned("nanocodec"),
        mode: Mode::Lossy,
        config: format!("qp{qp}"),
        output: Output::AnnexB,
        run: Box::new(move |img, yuv| {
            use nanocodec::hevc::HevcBackend;
            use nanocodec::{
                Codec, Encoder, EncoderConfig, FrameRate, ParamOverrides, RawFrame, StreamSignal,
            };
            let (w, h) = (img.width as usize, img.height as usize);
            let mut i420 = yuv[0].clone();
            i420.extend_from_slice(&yuv[1]);
            i420.extend_from_slice(&yuv[2]);
            let cfg = EncoderConfig {
                codec: Codec::Hevc,
                width: w,
                height: h,
                frame_rate: FrameRate { num: 30, den: 1 },
                quantizer: qp as u32,
                intra_period: 1,
                block_log2: 4,
                key_qp_offset: None,
                temporal_layers: 1,
                signal: StreamSignal::default(),
                params: ParamOverrides::default(),
            };
            let mut e = Encoder::<HevcBackend>::new(cfg).expect("nanocodec");
            e.encode_raw(&RawFrame::packed_i420(&i420, w, h).expect("i420"))
                .expect("nanocodec")
                .data
        }),
    });
    v.push(Enc {
        name: "zvidlib-hevc-encoder",
        version: crate::versions::pinned("zvidlib-hevc-encoder"),
        mode: Mode::Lossy,
        config: format!("qp{qp}, RGBA in"),
        output: Output::AnnexBLimited,
        run: Box::new(move |img, _| zvidlib(img, qp)),
    });
    v
}

fn zvidlib(img: &crate::corpus::Rgb, qp: u8) -> Vec<u8> {
    use std::future::Future;
    use std::task::{Context, Poll, Waker};
    use zvidlib_core::*;
    fn block_on<T>(f: impl Future<Output = T>) -> T {
        let mut f = Box::pin(f);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }
    let rgba: Vec<u8> = img
        .data
        .chunks(3)
        .flat_map(|p| [p[0], p[1], p[2], 255])
        .collect();
    let limits = Limits::default();
    let dims = VideoDimensions::new(img.width, img.height, &limits).expect("dims");
    let frame = VideoFrame::new(
        dims,
        PixelFormat::Rgba8,
        ColorRange::Limited,
        vec![Plane {
            data: rgba,
            stride: img.width as usize * 4,
        }],
        &limits,
    )
    .expect("frame");
    let cfg = VideoEncoderConfig {
        codec: Codec::Hevc,
        profile: CodecProfile::HevcMain,
        coded_dimensions: dims,
        input_format: PixelFormat::Rgba8,
        color_range: ColorRange::Limited,
        hardware: HardwarePreference::Avoid,
        timescale: 30_000,
        frame_duration: 1_001,
        configuration: vec![qp, 0, 0, 0, 1],
        color_description: None,
    };
    let fac = zvidlib_hevc_encoder::native_hevc_video_encoder_factory();
    let mut e = fac.create(&cfg, &limits).expect("zvidlib");
    let src = FrameSource::Cpu(CpuFrameSource {
        frame: &frame,
        orientation: Orientation::TopLeft,
    });
    let mut s = block_on(e.encode(FrameIndex(0), src)).expect("zvidlib encode");
    s.extend(block_on(e.finish()).expect("zvidlib finish"));
    let hvcc = &e.config().decoder_config[8..];
    let mut out = Vec::new();
    let (n, mut i) = (hvcc[22] as usize, 23);
    for _ in 0..n {
        let cnt = u16::from_be_bytes([hvcc[i + 1], hvcc[i + 2]]) as usize;
        i += 3;
        for _ in 0..cnt {
            let l = u16::from_be_bytes([hvcc[i], hvcc[i + 1]]) as usize;
            i += 2;
            out.extend_from_slice(&[0, 0, 0, 1]);
            out.extend_from_slice(&hvcc[i..i + l]);
            i += l;
        }
    }
    annexb_from_lengths(&mut out, &s[0].data);
    out
}
