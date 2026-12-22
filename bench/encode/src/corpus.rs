//! The images, read from PNG into 8-bit RGB.

pub struct Rgb {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

pub fn load(path: &str) -> Rgb {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().expect("png header");
    let mut buf = vec![0; reader.output_buffer_size().expect("png size")];
    let info = reader.next_frame(&mut buf).expect("png frame");
    let px = (info.width * info.height) as usize;
    let data: Vec<u8> = match info.color_type {
        png::ColorType::Rgb => buf[..px * 3].to_vec(),
        png::ColorType::Rgba => buf[..px * 4]
            .chunks(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect(),
        png::ColorType::Grayscale => buf[..px].iter().flat_map(|&g| [g, g, g]).collect(),
        png::ColorType::GrayscaleAlpha => buf[..px * 2]
            .chunks(2)
            .flat_map(|p| [p[0], p[0], p[0]])
            .collect(),
        other => panic!("{path}: unexpected colour type {other:?}"),
    };
    let name = std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Rgb {
        name,
        width: info.width,
        height: info.height,
        data,
    }
}

/// BT.601 full-range 4:2:0, for the encoders that take planes rather than RGB.
pub fn yuv420(img: &Rgb) -> [Vec<u8>; 3] {
    let (w, h) = (img.width as usize, img.height as usize);
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let mut y = vec![0u8; w * h];
    let (mut u, mut v) = (vec![0u8; cw * ch], vec![0u8; cw * ch]);
    let px = |x: usize, yy: usize| -> [f32; 3] {
        let p = &img.data[(yy.min(h - 1) * w + x.min(w - 1)) * 3..];
        [p[0] as f32, p[1] as f32, p[2] as f32]
    };
    for j in 0..h {
        for i in 0..w {
            let [r, g, b] = px(i, j);
            y[j * w + i] = (0.299 * r + 0.587 * g + 0.114 * b)
                .round()
                .clamp(0.0, 255.0) as u8;
        }
    }
    for j in 0..ch {
        for i in 0..cw {
            let mut s = [0f32; 3];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let p = px(2 * i + dx, 2 * j + dy);
                for k in 0..3 {
                    s[k] += p[k] / 4.0;
                }
            }
            let [r, g, b] = s;
            u[j * cw + i] = (128.0 - 0.168736 * r - 0.331264 * g + 0.5 * b)
                .round()
                .clamp(0.0, 255.0) as u8;
            v[j * cw + i] = (128.0 + 0.5 * r - 0.418688 * g - 0.081312 * b)
                .round()
                .clamp(0.0, 255.0) as u8;
        }
    }
    [y, u, v]
}

/// The inverse of [`yuv420`], nearest-neighbour chroma, for scoring raw HEVC output.
pub fn rgb_from_yuv420(
    y: &[u16],
    ys: usize,
    u: &[u16],
    v: &[u16],
    cs: usize,
    w: usize,
    h: usize,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(w * h * 3);
    for j in 0..h {
        for i in 0..w {
            let yy = y[j * ys + i] as f32;
            let cb = u[(j / 2) * cs + i / 2] as f32 - 128.0;
            let cr = v[(j / 2) * cs + i / 2] as f32 - 128.0;
            for c in [
                yy + 1.402 * cr,
                yy - 0.344136 * cb - 0.714136 * cr,
                yy + 1.772 * cb,
            ] {
                out.push(c.round().clamp(0.0, 255.0) as u8);
            }
        }
    }
    out
}

pub fn psnr(a: &[u8], b: &[u8]) -> f64 {
    if a.len() != b.len() {
        return f64::NAN;
    }
    let se: f64 = a
        .iter()
        .zip(b)
        .map(|(&x, &y)| (x as f64 - y as f64).powi(2))
        .sum();
    if se == 0.0 {
        return f64::INFINITY;
    }
    10.0 * (255.0f64 * 255.0 * a.len() as f64 / se).log10()
}
