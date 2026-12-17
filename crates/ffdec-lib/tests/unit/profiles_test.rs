// SPDX-License-Identifier: LGPL-3.0-or-later
//! Profile image tag tests: DXT1/DXT5 decode, Bioshock / Pixl / IggyExternalImage parse+write round-trips. FLEX-157 lane=exporters; relocated from inline `#[cfg(test)]` modules per the layout gate — assertions unchanged.

mod dxt_tests {
    use ffdec_lib::flash::tags::profiles::dxt::{decode_dxt1, decode_dxt5};

    #[test]
    fn dxt1_solid_block() {
        // c0 = 0xFFFF (white), c1 = 0; all indices 0 -> white.
        let data: Vec<u8> = vec![0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        let px = decode_dxt1(4, 4, &data).expect("decode");
        assert!(px.iter().all(|&p| p == 0xFFFF_FFFF));
    }

    #[test]
    fn dxt1_interpolated_when_c0_gt_c1() {
        // c0 red 0xF800, c1 blue 0x001F; index 2 bytes: 0b10_10_10_10 = 0xAA.
        let data: Vec<u8> = vec![0x00, 0xF8, 0x1F, 0x00, 0xAA, 0xAA, 0xAA, 0xAA];
        let px = decode_dxt1(4, 4, &data).expect("decode");
        // (2*red + blue)/3: r = 2*255/3 = 170, b = 255/3 = 85.
        assert_eq!(px[0], 0xFFAA_0055);
    }

    #[test]
    fn dxt5_alpha_endpoints() {
        // a0=255, a1=0, indices all 0 -> alpha 255; color white.
        let mut data: Vec<u8> = vec![255, 0];
        data.extend_from_slice(&[0u8; 6]);
        data.extend_from_slice(&[0xFF, 0xFF, 0x00, 0x00]);
        data.extend_from_slice(&[0u8; 4]);
        let px = decode_dxt5(4, 4, &data).expect("decode");
        assert!(px.iter().all(|&p| p == 0xFFFF_FFFF));
    }

    #[test]
    fn truncated_block_returns_none() {
        assert!(decode_dxt1(4, 4, &[0xFF]).is_none());
        assert!(decode_dxt5(4, 4, &[0xFF]).is_none());
    }
}

mod bioshock_image_tests {
    use ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange;
    use ffdec_lib::flash::tags::profiles::bioshock_image::BioshockImage;

    #[test]
    fn dxt1_pixels_decode_via_tag() {
        let mut t = BioshockImage::new();
        t.width = 4;
        t.height = 4;
        t.format_id = BioshockImage::FORMAT_DXT1;
        t.image_data = ByteArrayRange::new(vec![0xFF, 0xFF, 0, 0, 0, 0, 0, 0].into());
        let px = t.pixels().expect("pixels");
        assert!(px.iter().all(|&p| p == 0xFFFF_FFFF));
    }

    #[test]
    fn unknown_format_is_failed_image() {
        let mut t = BioshockImage::new();
        t.width = 4;
        t.height = 4;
        t.format_id = 99;
        assert!(t.pixels().is_none());
    }
}

mod pixl_image_tests {
    use ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange;
    use ffdec_lib::flash::swf_input_stream::SwfInputStream;
    use ffdec_lib::flash::tags::profiles::pixl_image::PixlImage;

    fn le32(v: u32) -> [u8; 4] {
        v.to_le_bytes()
    }

    #[test]
    fn premultiplied_bgra_uncalibrates() {
        // imageDataOffset 96 -> pixelOffset 0; BGRA premult.
        let mut t = PixlImage::new();
        t.width = 1;
        t.height = 1;
        t.format_id = PixlImage::FORMAT_ARGB;
        t.image_data_offset = 96;
        // b=64,g=32,r=128 premult by a=128 -> r=255? (128*255+64)/128=255
        t.image_data = ByteArrayRange::new(vec![64, 32, 128, 128].into());
        let px = t.pixels().expect("pixels");
        assert_eq!(px, vec![255, 64, 128, 128]);
    }

    #[test]
    fn round_trip_parse_write() {
        // Build a payload: 20-byte prefix, LIXP at 20, then header.
        let mut payload: Vec<u8> = Vec::new();
        payload.extend(le32(7)); // characterID+reserved packed wrongly; use API below
        payload.clear();
        payload.extend(7u16.to_le_bytes()); // characterID
        payload.extend(0u16.to_le_bytes()); // reserved
        for v in [0i32, 10, 0, 10] {
            payload.extend(v.to_le_bytes());
        }
        payload.extend_from_slice(b"LIXP"); // header at 20
        payload.extend_from_slice(&[0u8; 12]); // rest of 16-byte slot
        payload.extend(le32(2)); // width
        payload.extend(le32(1)); // height
        payload.extend(le32(u32::try_from(PixlImage::FORMAT_ARGB).unwrap_or(0)));
        payload.extend_from_slice(&[0u8; 8]); // bitmapInfo
        payload.extend(le32(96)); // imageDataOffset
        payload.extend_from_slice(&[0u8; 8]); // textureInfo
        payload.extend(le32(0)); // texturePointer
        payload.extend_from_slice(&[0u8; 28]); // imageInfo
        payload.extend(le32(0)); // imageIdentifier
        payload.extend_from_slice(&[0u8; 12]); // reservedData
        payload.extend_from_slice(&[10, 20, 30, 255, 40, 50, 60, 255]); // pixels
        payload.extend(le32(0)); // relocationCount=0 -> footer 4
        let data = ByteArrayRange::new(payload.clone().into());
        let mut sis = SwfInputStream::new(&payload);
        let parsed = PixlImage::from_data(&mut sis, data).expect("parse");
        assert_eq!(parsed.character_id, 7);
        assert_eq!(parsed.width, 2);
        assert_eq!(parsed.pixels().expect("px").len(), 8);
    }
}

mod iggy_external_image_tests {
    use ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange;
    use ffdec_lib::flash::swf_input_stream::SwfInputStream;
    use ffdec_lib::flash::swf_output_stream::SwfOutputStream;
    use ffdec_lib::flash::tags::profiles::iggy_external_image::IggyExternalImage;

    #[test]
    fn round_trip_parse_write() {
        let mut t = IggyExternalImage::new();
        t.character_id = 12;
        t.width = 64;
        t.height = 32;
        t.file_name = "tex.dds".into();
        t.replacement_image = ByteArrayRange::new(vec![9, 8, 7].into());
        let mut sos = SwfOutputStream::new(8, "UTF-8");
        t.write_data(&mut sos).expect("write");
        let bytes = sos.finish();
        let data = ByteArrayRange::new(bytes.clone().into());
        let mut sis = SwfInputStream::new(&bytes);
        let parsed = IggyExternalImage::from_data(&mut sis, data).expect("parse");
        assert_eq!(parsed.character_id, 12);
        assert_eq!(parsed.width, 64);
        assert_eq!(parsed.file_name, "tex.dds");
        assert_eq!(parsed.resource_offset, -1);
        assert_eq!(parsed.replacement_image.get_range_data(), vec![9, 8, 7]);
        assert_eq!(parsed.original_tag, 36);
    }

    #[test]
    fn bad_version_rejected() {
        let bytes = vec![2u8, 0, 0];
        let data = ByteArrayRange::new(bytes.clone().into());
        let mut sis = SwfInputStream::new(&bytes);
        assert!(IggyExternalImage::from_data(&mut sis, data).is_err());
    }
}
