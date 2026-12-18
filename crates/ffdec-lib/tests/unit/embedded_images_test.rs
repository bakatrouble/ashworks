// SPDX-License-Identifier: LGPL-3.0-or-later
//! Embedded image naming/fidelity tests
//! (FLEX-260 slice B): export-name/class-name
//! stems, routed embed-line extensions,
//! DefineBits table joining, all image kinds.

use abc::constant_pool::{ConstantPool, Multiname};
use abc::structured::{Abc, Class, Instance, Method, MethodBody};

use ffdec_lib::flash::abc::types::traits::trait_convert::embed_lines_by_class;
use ffdec_lib::flash::exporters::image_exporter::{ImageTagRef, export_image};
use ffdec_lib::flash::exporters::modes::image_export_mode::ImageExportMode;
use ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange;
use ffdec_lib::flash::tags::define_bits_jpeg2_tag::DefineBitsJpeg2Tag;
use ffdec_lib::flash::tags::define_bits_jpeg3_tag::DefineBitsJpeg3Tag;
use ffdec_lib::flash::tags::define_bits_jpeg4_tag::DefineBitsJpeg4Tag;
use ffdec_lib::flash::tags::define_bits_lossless_tag::DefineBitsLosslessTag;
use ffdec_lib::flash::tags::define_bits_lossless2_tag::DefineBitsLossless2Tag;
use ffdec_lib::flash::tags::define_bits_tag::DefineBitsTag;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;

use super::as3_script_exporter_test::{file_attributes_as3, swf_with_tags, tag_bytes};
use super::embedded_assets_test::{define_bits_jpeg2, symbol_class_tag};

#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn export_assets_tag(pairs: &[(u16, &str)]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&u16::try_from(pairs.len()).unwrap().to_le_bytes());
    for (id, name) in pairs {
        payload.extend_from_slice(&id.to_le_bytes());
        payload.extend_from_slice(name.as_bytes());
        payload.push(0);
    }
    tag_bytes(56, &payload)
}

#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn define_bits_jpeg3(id: u16, jpeg: &[u8], alpha: &[u8]) -> Vec<u8> {
    // CharacterID + UI32 alphaDataOffset (= JPEG
    // length, Java DefineBitsJPEG3Tag.readData)
    // + JPEG + zlib alpha.
    let mut payload = Vec::new();
    payload.extend_from_slice(&id.to_le_bytes());
    payload.extend_from_slice(&u32::try_from(jpeg.len()).unwrap().to_le_bytes());
    payload.extend_from_slice(jpeg);
    payload.extend_from_slice(alpha);
    tag_bytes(35, &payload)
}

#[test]
#[allow(clippy::expect_used, reason = "test fixture lookup")]
fn image_names_flow_from_swf_assignments() {
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        export_assets_tag(&[(3, "MyImg")]),
        symbol_class_tag(&[(3, "pack.Img")]),
        define_bits_jpeg2(3, &[0xFF, 0xD8, 0xFF, 0xD9]),
    ]);
    assert_eq!(swf.get_export_name(3), Some("MyImg".to_string()));
    let Some(ResolvedTag::DefineBitsJpeg2(tag)) = swf.get_character(3) else {
        panic!("expected DefineBitsJpeg2");
    };
    assert_eq!(tag.class_names, vec!["pack.Img".to_string()]);
    let image_ref = ImageTagRef::DefineBitsJpeg2(tag);
    let files = export_image(
        &image_ref,
        ImageExportMode::PngGifJpeg,
        None,
        image_ref.export_name(),
        image_ref.class_names(),
        false,
    )
    .expect("export");
    assert_eq!(files[0].file_name, "3_MyImg_pack.Img.jpg");
}

/// Strings: 0="" 1=pack 2=Img 3=ImgA 4=Object.
/// Multinames: 0=any 1=pack::Img 2=pack::ImgA
/// 3=pack::Object. Two instances, no scripts.
#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn image_abc() -> Abc {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"pack".to_vec(),
            b"Img".to_vec(),
            b"ImgA".to_vec(),
            b"Object".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
            Multiname::QName { ns: 1, name: 4 },
        ],
    };
    let instance = |name: u32| Instance {
        name,
        super_name: 3,
        flags: 0,
        protected_ns: 0,
        has_protected_ns: false,
        interfaces: vec![],
        init_method: 0,
        traits: vec![],
    };
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![Method {
            return_type: 0,
            params: vec![],
            name: 0,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        }],
        metadata: vec![],
        instances: vec![instance(1), instance(2)],
        classes: vec![
            Class {
                init_method: 0,
                traits: vec![],
            },
            Class {
                init_method: 0,
                traits: vec![],
            },
        ],
        scripts: vec![],
        bodies: vec![MethodBody {
            method: 0,
            max_stack: 2,
            max_locals: 2,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code: vec![0x47],
            exceptions: vec![],
            traits: vec![],
        }],
    }
}

#[test]
#[allow(clippy::expect_used, reason = "test fixture lookup")]
#[allow(clippy::unwrap_used, reason = "test fixture encode")]
fn embed_lines_use_export_names_and_routed_extension() {
    let abc_bytes = abc::structured::encode_abc(&image_abc()).unwrap();
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        symbol_class_tag(&[(3, "pack.Img"), (4, "pack.ImgA")]),
        export_assets_tag(&[(3, "MyImg"), (4, "AlphaImg")]),
        define_bits_jpeg2(3, &[0xFF, 0xD8, 0xFF, 0xD9]),
        define_bits_jpeg3(
            4,
            &[0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 1, 2, 0xFF, 0xD9],
            &[0x78, 0x9C, 1, 2, 3],
        ),
        tag_bytes(72, &abc_bytes),
    ]);
    let lines = embed_lines_by_class(&swf, &swf.abc_index(), "/_assets/", false);
    assert_eq!(
        lines.get("pack.Img").map(Vec::as_slice),
        Some(["[Embed(source=\"/_assets/3_MyImg_pack.Img.jpg\")]".to_string()].as_slice())
    );
    // JPEG3 with separate alpha routes to PNG
    // (Java getImageFormat), matching the file
    // the embedded exporter writes.
    assert_eq!(
        lines.get("pack.ImgA").map(Vec::as_slice),
        Some(["[Embed(source=\"/_assets/4_AlphaImg_pack.ImgA.png\")]".to_string()].as_slice())
    );
}

#[allow(clippy::expect_used, reason = "test fixture jpeg setup")]
fn tiny_jpeg() -> Vec<u8> {
    let mut buf = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new(&mut buf);
    let img = image::RgbImage::from_pixel(2, 1, image::Rgb([200, 10, 10]));
    enc.encode(img.as_raw(), 2, 1, image::ExtendedColorType::Rgb8)
        .expect("encode");
    buf
}

#[allow(clippy::expect_used, reason = "test fixture zlib setup")]
fn zlib_bytes(data: &[u8]) -> Vec<u8> {
    use std::io::Write as _;
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    enc.write_all(data).expect("write");
    enc.finish().expect("finish")
}

#[test]
#[allow(clippy::expect_used, reason = "test fixture export")]
fn definebits_passthrough_joins_external_jpeg_tables() {
    let jpeg = tiny_jpeg();
    let sos = jpeg
        .windows(2)
        .position(|w| w == [0xFF, 0xDA])
        .expect("SOS marker");
    let (tables, scan) = jpeg.split_at(sos);
    let mut tag = DefineBitsTag::new();
    tag.character_id = 9;
    tag.jpeg_data = ByteArrayRange::new(scan.to_vec().into());
    let reference = ImageTagRef::DefineBits(&tag);
    let files = export_image(
        &reference,
        ImageExportMode::PngGifJpeg,
        Some(tables),
        None,
        &[],
        false,
    )
    .expect("export");
    assert_eq!(files[0].file_name, "9.jpg");
    let decoded = image::load_from_memory(&files[0].data).expect("joined jpeg decodes");
    assert_eq!(image::GenericImageView::dimensions(&decoded), (2, 1));
}

#[test]
#[allow(clippy::expect_used, reason = "test fixture export")]
fn every_image_kind_exports_with_routed_extension() {
    let jpeg = tiny_jpeg();
    let alpha = zlib_bytes(&[255, 255]);

    let mut bits = DefineBitsTag::new();
    bits.character_id = 1;
    bits.jpeg_data = ByteArrayRange::new(jpeg.clone().into());

    let mut jpeg2 = DefineBitsJpeg2Tag::new();
    jpeg2.character_id = 2;
    jpeg2.image_data = ByteArrayRange::new(jpeg.clone().into());

    let mut jpeg3 = DefineBitsJpeg3Tag::new();
    jpeg3.character_id = 3;
    jpeg3.image_data = ByteArrayRange::new(jpeg.clone().into());
    jpeg3.bitmap_alpha_data = ByteArrayRange::new(alpha.clone().into());

    let mut jpeg4 = DefineBitsJpeg4Tag::new();
    jpeg4.character_id = 4;
    jpeg4.image_data = ByteArrayRange::new(jpeg.clone().into());
    jpeg4.bitmap_alpha_data = ByteArrayRange::new(alpha.clone().into());

    let mut lossless = DefineBitsLosslessTag::new();
    lossless.character_id = 5;
    lossless.bitmap_format = 5;
    lossless.bitmap_width = 1;
    lossless.bitmap_height = 1;
    lossless.zlib_bitmap_data = ByteArrayRange::new(zlib_bytes(&[10, 20, 30, 40]).into());

    let mut lossless2 = DefineBitsLossless2Tag::new();
    lossless2.character_id = 6;
    lossless2.bitmap_format = 5;
    lossless2.bitmap_width = 1;
    lossless2.bitmap_height = 1;
    lossless2.zlib_bitmap_data = ByteArrayRange::new(zlib_bytes(&[10, 20, 30, 40]).into());

    let cases: Vec<(ImageTagRef<'_>, &str, bool)> = vec![
        (ImageTagRef::DefineBits(&bits), "1.jpg", false),
        (ImageTagRef::DefineBitsJpeg2(&jpeg2), "2.jpg", false),
        (ImageTagRef::DefineBitsJpeg3(&jpeg3), "3.png", true),
        (ImageTagRef::DefineBitsJpeg4(&jpeg4), "4.png", true),
        (ImageTagRef::DefineBitsLossless(&lossless), "5.png", true),
        (ImageTagRef::DefineBitsLossless2(&lossless2), "6.png", true),
    ];
    for (image_ref, expected_name, is_png) in cases {
        let files = export_image(
            &image_ref,
            ImageExportMode::PngGifJpeg,
            None,
            None,
            &[],
            false,
        )
        .expect("export");
        assert_eq!(files[0].file_name, expected_name);
        assert!(!files[0].data.is_empty());
        if is_png {
            assert!(files[0].data.starts_with(&[0x89, b'P', b'N', b'G']));
        }
    }
}
