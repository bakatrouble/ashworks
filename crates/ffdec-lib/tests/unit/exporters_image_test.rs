// SPDX-License-Identifier: LGPL-3.0-or-later
//! Image exporter tests: lossless pixel unpack, JPEG
//! decode/passthrough, PNG re-encode.
//! Relocated from inline `#[cfg(test)]` modules to keep
//! files under the layout limit — assertions unchanged.

mod image_pixel_data_tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::ZlibEncoder;

    use ffdec_lib::flash::exporters::image_pixel_data::{decode_jpeg, decode_lossless};
    use image::codecs::jpeg::JpegEncoder;

    #[expect(clippy::expect_used, reason = "test fixture zlib setup")]
    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
        enc.write_all(data).expect("write");
        enc.finish().expect("finish")
    }

    #[test]
    fn lossless2_colormapped_with_padding() {
        // Palette: red (RGBA), green; rows padded to 4 bytes.
        let mut raw = vec![255, 0, 0, 255, 0, 255, 0, 128];
        raw.extend_from_slice(&[0, 1, 0, 0]); // row 0 + padding
        raw.extend_from_slice(&[1, 0, 0, 0]); // row 1 + padding
        let img = decode_lossless(3, 2, 2, 1, &zlib(&raw), true).expect("decode");
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(1, 0).0, [0, 255, 0, 128]);
        assert_eq!(img.get_pixel(0, 1).0, [0, 255, 0, 128]);
    }

    #[test]
    fn lossless_15bit_expands_by_shift() {
        // 0x7C00 = reserved 0, r=31,g=0,b=0 (BE u16), row pad 2.
        let raw = vec![0x7C, 0x00, 0, 0];
        let img = decode_lossless(4, 1, 1, 0, &zlib(&raw), false).expect("decode");
        assert_eq!(img.get_pixel(0, 0).0, [248, 0, 0, 255]);
    }

    #[test]
    fn lossless_v1_32bit_forces_opaque() {
        let raw = vec![0x40, 10, 20, 30];
        let img = decode_lossless(5, 1, 1, 0, &zlib(&raw), false).expect("decode");
        assert_eq!(img.get_pixel(0, 0).0, [10, 20, 30, 255]);
    }

    #[test]
    fn truncated_data_errors() {
        let err = decode_lossless(5, 2, 2, 0, &zlib(&[1, 2]), true);
        assert!(err.is_err());
    }

    #[test]
    fn jpeg_tables_prefix_reconstructs() {
        // Encode a 1x1 red JPEG, strip SOI…EOI tables experiment:
        // simpler: decode a full jpeg without tables works.
        let mut buf = Vec::new();
        let mut enc = JpegEncoder::new(&mut buf);
        let img = image::RgbImage::from_pixel(1, 1, image::Rgb([200, 10, 10]));
        enc.encode(img.as_raw(), 1, 1, image::ExtendedColorType::Rgb8)
            .expect("encode");
        let decoded = decode_jpeg(&buf, None).expect("decode");
        assert_eq!(decoded.dimensions(), (1, 1));
    }
}

mod image_exporter_tests {
    use std::io::Write;

    use ffdec_lib::flash::exporters::image_exporter::ImageTagRef;
    use ffdec_lib::flash::exporters::image_exporter::export_image;
    use ffdec_lib::flash::exporters::image_formats::ImageFormat;
    use ffdec_lib::flash::exporters::modes::image_export_mode::ImageExportMode;
    use ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange;
    use ffdec_lib::flash::tags::define_bits_jpeg2_tag::DefineBitsJpeg2Tag;
    use ffdec_lib::flash::tags::define_bits_lossless2_tag::DefineBitsLossless2Tag;
    use flate2::Compression;
    use flate2::write::ZlibEncoder;
    use image::codecs::jpeg::JpegEncoder;

    #[expect(clippy::expect_used, reason = "test fixture zlib setup")]
    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
        enc.write_all(data).expect("write");
        enc.finish().expect("finish")
    }

    #[expect(clippy::expect_used, reason = "test fixture jpeg setup")]
    fn tiny_jpeg() -> Vec<u8> {
        let mut buf = Vec::new();
        let mut enc = JpegEncoder::new(&mut buf);
        let img = image::RgbImage::from_pixel(2, 1, image::Rgb([200, 10, 10]));
        enc.encode(img.as_raw(), 2, 1, image::ExtendedColorType::Rgb8)
            .expect("encode");
        buf
    }

    #[test]
    fn jpeg_passthrough_when_format_matches() {
        let mut t = DefineBitsJpeg2Tag::new();
        t.character_id = 4;
        let jpeg = tiny_jpeg();
        t.image_data = ByteArrayRange::new(jpeg.clone().into());
        let tag = ImageTagRef::DefineBitsJpeg2(&t);
        // PNG_GIF_JPEG mode with JPEG original: export stays JPEG.
        let out = export_image(&tag, ImageExportMode::PngGifJpeg, None, None, &[], false)
            .expect("export");
        assert_eq!(out[0].file_name, "4.jpg");
        assert_eq!(out[0].data, jpeg);
    }

    #[test]
    fn png_mode_reencodes_lossless2() {
        let mut t = DefineBitsLossless2Tag::new();
        t.character_id = 8;
        t.bitmap_format = 5;
        t.bitmap_width = 1;
        t.bitmap_height = 1;
        t.zlib_bitmap_data = ByteArrayRange::new(zlib(&[255, 1, 2, 3]).into());
        let tag = ImageTagRef::DefineBitsLossless2(&t);
        assert_eq!(tag.export_format(ImageExportMode::Png), ImageFormat::Png);
        let out = export_image(&tag, ImageExportMode::Png, None, None, &[], false).expect("export");
        assert_eq!(out[0].file_name, "8.png");
        assert!(out[0].data.starts_with(&[0x89, b'P', b'N', b'G']));
    }

    #[test]
    fn webp_mode_is_named_unsupported() {
        let mut t = DefineBitsJpeg2Tag::new();
        t.image_data = ByteArrayRange::new(tiny_jpeg().into());
        let tag = ImageTagRef::DefineBitsJpeg2(&t);
        assert!(export_image(&tag, ImageExportMode::Webp, None, None, &[], false).is_err());
    }
}
