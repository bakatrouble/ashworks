// SPDX-License-Identifier: LGPL-3.0-or-later
//! `DefineBitsJPEG3` image data that carries a leading
//! `FFD9 FFD8` pair (Flash-authored concatenated stream) is
//! repaired through `JpegFixer` before decoding, so the bitmap
//! is exported instead of dropped
//! (`DefineBitsJPEG3Tag.java:188-216`, `JpegFixer.java:36-171`).

use ffdec_swf::numconv::byte_array_range::ByteArrayRange;
use ffdec_swf::tags::define_bits_jpeg3_tag::DefineBitsJpeg3Tag;
use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_xfl::xfl::converter::image_data::convert_image;
use image::codecs::jpeg::JpegEncoder;

fn tiny_jpeg() -> Vec<u8> {
    let mut buf = Vec::new();
    let img = image::RgbImage::from_pixel(2, 1, image::Rgb([200, 10, 10]));
    JpegEncoder::new(&mut buf)
        .encode(img.as_raw(), 2, 1, image::ExtendedColorType::Rgb8)
        .expect("encode");
    buf
}

fn zlib_bytes(data: &[u8]) -> Vec<u8> {
    use std::io::Write as _;
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    enc.write_all(data).expect("write");
    enc.finish().expect("finish")
}

fn concatenated_jpeg3(alpha: &[u8]) -> ResolvedTag {
    let mut data = vec![0xFF, 0xD9, 0xFF, 0xD8];
    data.extend_from_slice(&tiny_jpeg());
    let mut tag = DefineBitsJpeg3Tag::new();
    tag.character_id = 3;
    tag.image_data = ByteArrayRange::new(data.into());
    tag.bitmap_alpha_data = ByteArrayRange::new(alpha.to_vec().into());
    ResolvedTag::DefineBitsJpeg3(tag)
}

#[test]
fn jpeg3_with_alpha_decodes_after_fixing_concatenated_stream() {
    let tag = concatenated_jpeg3(&zlib_bytes(&[255, 128]));
    let image = convert_image(&tag, &[]).expect("bitmap is exported, not dropped");
    assert_eq!(image.extension, ".png");
    assert_eq!((image.width, image.height), (2, 1));
}

#[test]
fn jpeg3_without_alpha_passes_fixed_jpeg_through() {
    let tag = concatenated_jpeg3(&[]);
    let image = convert_image(&tag, &[]).expect("bitmap is exported");
    assert_eq!(image.extension, ".jpg");
    assert_eq!(&image.bytes[..2], &[0xFF, 0xD8]);
    assert_eq!((image.width, image.height), (2, 1));
}
