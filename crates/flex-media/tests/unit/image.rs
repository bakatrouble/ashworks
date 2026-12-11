//! Unit tests for `flex_media::image` (public API only).
use flate2::read::ZlibDecoder;
use flex_media::image::*;
use flex_swf::roundtrip::{encode, roundtrip_bytes, test_header, RoundTripOptions};
use image::ImageEncoder;
use std::io::Read as _;
use std::path::PathBuf;
use swf::{BitmapFormat, Compression, DefineBitsLossless, Tag};

/// SDK root relative to this crate: `crates/flex-media` → workspace root
/// → `apache-flex-sdk-4.16.1-src`.
fn sdk_asset(rel: &str) -> Vec<u8> {
    let path: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "..",
        "..",
        "apache-flex-sdk-4.16.1-src",
        rel,
    ]
    .iter()
    .collect();
    std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

#[test]
fn jpeg_logo_dims_and_verbatim_bytes() {
    let raw = sdk_asset(
        "frameworks/projects/spark/asdoc/en_US/spark/components/examples/assets/logo.jpg",
    );
    let asset = transcode_jpeg(&raw).unwrap();
    assert_eq!((asset.width, asset.height), (75, 94));
    assert_eq!(asset.data, raw, "JPEG payload must be the untouched stream");
    println!(
        "JPEG logo.jpg: src={}B {}x{}",
        raw.len(),
        asset.width,
        asset.height
    );
}

#[test]
fn jpeg_boxx_and_exif_sample_dims() {
    let boxx = sdk_asset(
        "frameworks/projects/mobilecomponents/asdoc/en_US/spark/components/examples/assets/boxx.jpg",
    );
    let asset = transcode_jpeg(&boxx).unwrap();
    assert_eq!((asset.width, asset.height), (125, 125));
    assert_eq!(asset.data, boxx);
    // EXIF-bearing sample: dims still decode, bytes still verbatim.
    let sample = sdk_asset(
        "frameworks/projects/framework/asdoc/en_US/mx/graphics/shaderClasses/examples/assets/SampleImage.jpg",
    );
    let asset = transcode_jpeg(&sample).unwrap();
    assert_eq!((asset.width, asset.height), (243, 162));
    assert_eq!(asset.data, sample);
    println!(
        "JPEG boxx.jpg={}B 125x125 SampleImage.jpg={}B 243x162",
        boxx.len(),
        sample.len()
    );
}

#[test]
fn png_calendar_dims_and_argb_shape() {
    let raw = sdk_asset("frameworks/projects/framework/assets/CalendarIcon.png");
    let asset = transcode_png(&raw).unwrap();
    assert_eq!((asset.width, asset.height), (23, 23));
    assert_eq!(asset.argb.len(), 23 * 23 * 4);
    println!(
        "PNG CalendarIcon.png: src={}B 23x23 argb={}B",
        raw.len(),
        asset.argb.len()
    );
}

#[test]
fn png_more_sdk_assets_dims() {
    // BrokenImage 14x16 + airframework gripper 7x9, both RGBA per `file`.
    for (rel, w, h) in [
        (
            "frameworks/projects/framework/assets/BrokenImage.assets/images/broken-image.png",
            14,
            16,
        ),
        (
            "frameworks/projects/airframework/assets/gripper_up.png",
            7,
            9,
        ),
    ] {
        let raw = sdk_asset(rel);
        let asset = transcode_png(&raw).unwrap();
        assert_eq!((asset.width, asset.height), (w, h), "{rel}");
        assert_eq!(asset.argb.len(), w as usize * h as usize * 4, "{rel}");
    }
}

#[test]
fn premultiply_matches_java_builder() {
    // Synthetic 2x1 RGBA: opaque red + half-transparent green.
    // Encoded via the `image` crate's PNG encoder (same `png` feature).
    let mut png = Vec::new();
    {
        let enc = image::codecs::png::PngEncoder::new(&mut png);
        let img: image::RgbaImage =
            image::RgbaImage::from_raw(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 128]).unwrap();
        enc.write_image(img.as_raw(), 2, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
    }
    let asset = transcode_png(&png).unwrap();
    assert_eq!((asset.width, asset.height), (2, 1));
    assert_eq!(
        asset.argb,
        vec![
            255, 255, 0, 0, // opaque: channels preserved
            128, 0, 128, 0, // (0*128)/255=0, (255*128)/255=128, (0*128)/255=0
        ]
    );
}

#[test]
fn transparent_pixel_zeroes_rgb_like_java() {
    // Alpha 0 with nonzero RGB → all zeros (player-bug workaround).
    let img: image::RgbaImage = image::RgbaImage::from_raw(1, 1, vec![10, 20, 30, 0]).unwrap();
    let mut png = Vec::new();
    {
        let enc = image::codecs::png::PngEncoder::new(&mut png);
        enc.write_image(img.as_raw(), 1, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
    }
    let asset = transcode_png(&png).unwrap();
    assert_eq!(asset.argb, vec![0, 0, 0, 0]);
}

#[test]
fn rejects_wrong_magic_and_empty() {
    assert_eq!(transcode_jpeg(&[]), Err(ImageError::Empty));
    assert_eq!(transcode_png(&[0u8; 3]), Err(ImageError::Empty));
    let png = sdk_asset("frameworks/projects/framework/assets/CalendarIcon.png");
    assert_eq!(transcode_jpeg(&png), Err(ImageError::NotJpeg));
    let jpg = sdk_asset(
        "frameworks/projects/spark/asdoc/en_US/spark/components/examples/assets/logo.jpg",
    );
    assert_eq!(transcode_png(&jpg), Err(ImageError::NotPng));
    assert_eq!(
        transcode_jpeg(b"hello world, not a jpeg........"),
        Err(ImageError::NotJpeg)
    );
}

// --- SWF round-trips (flex-swf + Ruffle `swf` 0.4) ---

#[test]
fn jpeg_definebitsjpeg2_roundtrip_is_byte_identical() {
    let raw = sdk_asset(
        "frameworks/projects/spark/asdoc/en_US/spark/components/examples/assets/logo.jpg",
    );
    let asset = transcode_jpeg(&raw).unwrap();
    let tags = vec![
        Tag::DefineBitsJpeg2 {
            id: 1,
            jpeg_data: &asset.data,
        },
        Tag::ShowFrame,
    ];
    let original = encode(&test_header(Compression::None), &tags).unwrap();
    let mem = roundtrip_bytes(&original, &RoundTripOptions::default()).unwrap();
    assert_eq!(mem.reencoded, original, "DefineBitsJpeg2 must round-trip");
    assert!(mem.tag_names.contains(&"DefineBitsJpeg2".to_string()));
    // Decode back: payload + identity preserved.
    let buf = swf::decompress_swf(&mem.reencoded[..]).unwrap();
    let parsed = swf::parse_swf(&buf).unwrap();
    match &parsed.tags[0] {
        Tag::DefineBitsJpeg2 { id, jpeg_data } => {
            assert_eq!(*id, 1);
            assert_eq!(*jpeg_data, asset.data.as_slice());
        }
        other => panic!("expected DefineBitsJpeg2, got {other:?}"),
    }
    println!(
        "JPEG→DefineBitsJpeg2(code 21): src={}B swf={}B byte-identical, dims {}x{}",
        raw.len(),
        original.len(),
        asset.width,
        asset.height
    );
}

#[test]
fn png_definebitslossless2_roundtrip_is_byte_identical() {
    let raw = sdk_asset("frameworks/projects/framework/assets/CalendarIcon.png");
    let asset = transcode_png(&raw).unwrap();
    let tags = vec![
        Tag::DefineBitsLossless(DefineBitsLossless {
            version: 2,
            id: 2,
            format: BitmapFormat::Rgb32,
            width: asset.width,
            height: asset.height,
            data: std::borrow::Cow::Borrowed(&asset.argb),
        }),
        Tag::ShowFrame,
    ];
    let original = encode(&test_header(Compression::None), &tags).unwrap();
    let mem = roundtrip_bytes(&original, &RoundTripOptions::default()).unwrap();
    assert_eq!(
        mem.reencoded, original,
        "DefineBitsLossless v2 must round-trip"
    );
    assert!(mem.tag_names.contains(&"DefineBitsLossless".to_string()));
    let buf = swf::decompress_swf(&mem.reencoded[..]).unwrap();
    let parsed = swf::parse_swf(&buf).unwrap();
    match &parsed.tags[0] {
        Tag::DefineBitsLossless(bits) => {
            assert_eq!(bits.version, 2, "stays stagDefineBitsLossless2 (36)");
            assert_eq!((bits.width, bits.height), (asset.width, asset.height));
            assert_eq!(bits.data.as_ref(), asset.argb.as_slice());
            assert!(matches!(bits.format, BitmapFormat::Rgb32));
        }
        other => panic!("expected DefineBitsLossless, got {other:?}"),
    }
    println!(
        "PNG→DefineBitsLossless2(code 36/Rgb32): src={}B swf={}B byte-identical, dims {}x{}, argb={}B",
        raw.len(),
        original.len(),
        asset.width,
        asset.height,
        asset.argb.len()
    );
}

#[test]
fn jpeg3_branch_reencodes_and_splits_alpha() {
    let raw = sdk_asset("frameworks/projects/framework/assets/CalendarIcon.png");
    // quality without compression is a Java error.
    assert_eq!(
        transcode_lossless_compressed(&raw, Some(80), false),
        Err(ImageError::QualityRequiresCompression)
    );
    assert_eq!(transcode_jpeg3(&raw, 101), Err(ImageError::InvalidQuality));
    let asset = transcode_jpeg3(&raw, 80).expect("jpeg3");
    assert_eq!((asset.width, asset.height), (23, 23));
    assert_eq!(&asset.jpeg_data[..2], &[0xFF, 0xD8], "re-encoded JPEG");
    // Alpha plane: zlib-wrapped, 23*23 raw bytes after inflate.
    let mut inflated = Vec::new();
    ZlibDecoder::new(&asset.alpha_data[..])
        .read_to_end(&mut inflated)
        .expect("alpha inflates");
    assert_eq!(inflated.len(), 23 * 23);
    // Round-trip as DefineBitsJpeg3 (code 35).
    let tags = vec![
        Tag::DefineBitsJpeg3(swf::DefineBitsJpeg3 {
            id: 7,
            version: 3,
            deblocking: swf::Fixed8::ZERO,
            data: &asset.jpeg_data,
            alpha_data: &asset.alpha_data,
        }),
        Tag::ShowFrame,
    ];
    let original = encode(&test_header(Compression::None), &tags).unwrap();
    let mem = roundtrip_bytes(&original, &RoundTripOptions::default()).unwrap();
    assert_eq!(mem.reencoded, original, "DefineBitsJpeg3 must round-trip");
}

#[test]
fn smoothing_shape_and_scale9_grid_roundtrip() {
    // Smoothing sprite body: bitmap-fill shape + PlaceObject in a
    // sprite; scale-9 adds a DefineScalingGrid splitter rect.
    let shape = bitmap_fill_shape(10, 3, 23, 23, true, 2);
    assert_eq!(shape.version, 2);
    let grid = Scale9Grid {
        x: 4.0,
        y: 4.0,
        width: 15.0,
        height: 15.0,
    };
    let rect = grid.to_splitter_rect(23, 23);
    assert_eq!(
        (
            rect.x_min.get(),
            rect.y_min.get(),
            rect.x_max.get(),
            rect.y_max.get()
        ),
        (80, 80, 380, 380)
    );
    let tags = vec![
        Tag::DefineBitsLossless(DefineBitsLossless {
            version: 2,
            id: 3,
            format: BitmapFormat::Rgb32,
            width: 23,
            height: 23,
            data: std::borrow::Cow::Borrowed(&[0u8; 23 * 23 * 4]),
        }),
        Tag::DefineShape(Box::new(shape)),
        Tag::DefineScalingGrid {
            id: 11,
            splitter_rect: rect,
        },
        Tag::ShowFrame,
    ];
    let original = encode(&test_header(Compression::None), &tags).unwrap();
    let mem = roundtrip_bytes(&original, &RoundTripOptions::default()).unwrap();
    assert_eq!(mem.reencoded, original, "shape + scaling grid round-trip");
    assert!(mem.tag_names.contains(&"DefineScalingGrid".to_string()));
}
