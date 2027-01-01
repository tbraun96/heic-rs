//! libheif with its x265 plugin, linked from the system, through its C API: the common non-Rust
//! path, for context. The C API rather than a safe wrapper, because the wrapper cannot set the
//! `nclx` matrix, and without matrix 0 libheif converts RGB to YCbCr and "lossless" is not.

use crate::encoders::{Enc, Mode, Output};
use libheif_sys as lh;
use std::ffi::{CStr, c_void};
use std::ptr;

fn ok(e: lh::heif_error, what: &str) {
    if e.code != lh::heif_error_code_heif_error_Ok {
        // SAFETY: libheif's message is always a valid C string.
        let msg = unsafe { CStr::from_ptr(e.message) }.to_string_lossy();
        panic!("libheif {what}: {msg}");
    }
}

unsafe extern "C" fn collect(
    _: *mut lh::heif_context,
    data: *const c_void,
    size: usize,
    user: *mut c_void,
) -> lh::heif_error {
    // SAFETY: `user` is the Vec passed to heif_context_write below; `data` holds `size` bytes.
    unsafe {
        (*(user as *mut Vec<u8>))
            .extend_from_slice(std::slice::from_raw_parts(data as *const u8, size))
    };
    lh::heif_error {
        code: lh::heif_error_code_heif_error_Ok,
        subcode: 0,
        message: c"ok".as_ptr(),
    }
}

fn encode(img: &crate::corpus::Rgb, lossless: bool, quality: u8, preset: &CStr) -> Vec<u8> {
    let (w, h) = (img.width as i32, img.height as i32);
    let mut out = Vec::new();
    // SAFETY: every pointer comes from libheif and is used within its lifetime; planes are
    // written within `stride * h` bytes as libheif reports them.
    unsafe {
        lh::heif_init(ptr::null_mut());
        let mut image = ptr::null_mut();
        ok(
            lh::heif_image_create(
                w,
                h,
                lh::heif_colorspace_heif_colorspace_RGB,
                lh::heif_chroma_heif_chroma_444,
                &mut image,
            ),
            "image",
        );
        let channels = [
            lh::heif_channel_heif_channel_R,
            lh::heif_channel_heif_channel_G,
            lh::heif_channel_heif_channel_B,
        ];
        for (k, &c) in channels.iter().enumerate() {
            ok(lh::heif_image_add_plane(image, c, w, h, 8), "plane");
            let mut stride = 0;
            let p = lh::heif_image_get_plane(image, c, &mut stride);
            for y in 0..h as usize {
                let row = std::slice::from_raw_parts_mut(p.add(y * stride as usize), w as usize);
                for (x, o) in row.iter_mut().enumerate() {
                    *o = img.data[(y * w as usize + x) * 3 + k];
                }
            }
        }
        let nclx = lh::heif_nclx_color_profile_alloc();
        (*nclx).color_primaries = 1;
        (*nclx).transfer_characteristics = 13;
        (*nclx).matrix_coefficients = if lossless { 0 } else { 6 };
        (*nclx).full_range_flag = 1;
        ok(lh::heif_image_set_nclx_color_profile(image, nclx), "nclx");
        let ctx = lh::heif_context_alloc();
        let mut encoder = ptr::null_mut();
        ok(
            lh::heif_context_get_encoder_for_format(
                ctx,
                lh::heif_compression_format_heif_compression_HEVC,
                &mut encoder,
            ),
            "x265",
        );
        ok(
            lh::heif_encoder_set_parameter_string(encoder, c"preset".as_ptr(), preset.as_ptr()),
            "preset",
        );
        if lossless {
            ok(lh::heif_encoder_set_lossless(encoder, 1), "lossless");
            ok(
                lh::heif_encoder_set_parameter_string(encoder, c"chroma".as_ptr(), c"444".as_ptr()),
                "chroma",
            );
        } else {
            ok(
                lh::heif_encoder_set_lossy_quality(encoder, i32::from(quality)),
                "quality",
            );
            ok(
                lh::heif_encoder_set_parameter_string(encoder, c"chroma".as_ptr(), c"420".as_ptr()),
                "chroma",
            );
        }
        ok(
            lh::heif_context_encode_image(ctx, image, encoder, ptr::null(), ptr::null_mut()),
            "encode",
        );
        let mut writer = lh::heif_writer {
            writer_api_version: 1,
            write: Some(collect),
        };
        ok(
            lh::heif_context_write(ctx, &mut writer, (&mut out as *mut Vec<u8>).cast()),
            "write",
        );
        lh::heif_encoder_release(encoder);
        lh::heif_context_free(ctx);
        lh::heif_nclx_color_profile_free(nclx);
        lh::heif_image_release(image);
    }
    out
}

/// The versions of libheif and of its HEVC encoder, as the libraries give them.
fn version() -> &'static str {
    // SAFETY: both functions return static C strings, and the descriptor is valid when counted.
    let (libheif, encoder) = unsafe {
        lh::heif_init(ptr::null_mut());
        let mut descriptor = ptr::null();
        let found = lh::heif_get_encoder_descriptors(
            lh::heif_compression_format_heif_compression_HEVC,
            c"x265".as_ptr(),
            &mut descriptor,
            1,
        );
        assert_eq!(found, 1, "libheif has no x265 plugin");
        (
            CStr::from_ptr(lh::heif_get_version()).to_string_lossy(),
            CStr::from_ptr(lh::heif_encoder_descriptor_get_name(descriptor)).to_string_lossy(),
        )
    };
    let x265 = encoder
        .rsplit_once('(')
        .map_or(&*encoder, |(_, version)| version.trim_end_matches(')'));
    format!("{libheif} / {x265}").leak()
}

pub fn encoders(quality: u8) -> Vec<Enc> {
    let version = version();
    let mut v = Vec::new();
    for (preset, label) in [
        (c"slow", "slow (libheif's default)"),
        (c"ultrafast", "ultrafast"),
    ] {
        v.push(Enc {
            name: "libheif + x265",
            version,
            mode: Mode::Lossless,
            config: format!("lossless 4:4:4, matrix 0, preset {label}"),
            output: Output::Heic,
            run: Box::new(move |img, _| encode(img, true, 0, preset)),
        });
        v.push(Enc {
            name: "libheif + x265",
            version,
            mode: Mode::Lossy,
            config: format!("4:2:0 q{quality}, preset {label}"),
            output: Output::Heic,
            run: Box::new(move |img, _| encode(img, false, quality, preset)),
        });
    }
    v
}
