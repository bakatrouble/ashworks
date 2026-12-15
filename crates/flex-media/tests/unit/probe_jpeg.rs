//! Java-derived JPEG validation/dimension semantics (jpeg probe
//! adaptation).
//!
//! Java reference (`modules/swfutils/src/java/flash/util/
//! SwfImageUtils.java`):
//! - `JPEG.validate():195-249`: the data stream must iterate as a
//!   valid JPEG (SOI first, EOI last, `JPEGIterator.reset:78-90`),
//!   must contain a start-of-frame marker and a start-of-scan
//!   marker, and the width/height come from the first SOF record
//!   (height at marker bytes +5/+6, width at +7/+8, `:234-245`);
//!   `markerIsSOF:187-193` is the 0xC0..=0xCF range minus 0xC4
//!   (DHT) and 0xCC (DAC). A zero dimension rejects.
//! - Degenerate inputs (the probe's `{1,2,3}`, empty, and
//!   truncated arms) fail that validation.
//!
//! The Rust port (`flex_media::image::transcode_jpeg`, mirroring
//! `JPEGTranscoder.getImage`) validates the SOI marker, decodes
//! the stream for its dimensions, and keeps the bytes verbatim
//! as the `DefineBitsJpeg2` payload. The decode-backed dimension
//! read and the rejection of non-JPEG/degenerate inputs match
//! the Java validation outcomes asserted here. Recorded in
//! `docs/workflow/probe-adaptation.md`, not asserted: the
//! marker-walk `validate` itself (table-stream DB/C4-only rule,
//! SOS/SOF presence on a structurally-walked but undecodable
//! stream), the table/data `split` and SOS-interleaving `write`,
//! `markerIsSOF` as an API, and `jpegDebugSegments`.

use flex_media::image::{ImageError, transcode_jpeg};
use image::ImageEncoder as _;

/// Encode a solid RGB image as a decodable JPEG stream (the Rust
/// counterpart of the probe's crafted SOF0 32x32 record, with a
/// real scan payload behind the same SOF fields).
fn synthetic_jpeg(width: u32, height: u32) -> Vec<u8> {
    let img: image::RgbImage =
        image::ImageBuffer::from_pixel(width, height, image::Rgb([0x40, 0x80, 0xC0]));
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
        .write_image(img.as_raw(), width, height, image::ExtendedColorType::Rgb8)
        .expect("encode synthetic jpeg");
    out
}

#[test]
fn sof_dimensions_drive_width_and_height() {
    // Java reads the first SOF record's height/width fields
    // (probe: SOF0 carrying 32x32). Decoding the same SOF fields
    // gives the dimensions, and the payload stays verbatim.
    let raw = synthetic_jpeg(32, 32);
    assert_eq!(&raw[..2], &[0xFF, 0xD8], "SOI marker");
    let asset = transcode_jpeg(&raw).expect("transcode synthetic jpeg");
    assert_eq!((asset.width, asset.height), (32, 32));
    assert_eq!(asset.data, raw, "JPEG payload is the untouched stream");
}

#[test]
fn degenerate_jpeg_inputs_are_rejected() {
    // The probe's invalid arms: bytes without an SOI marker fail
    // the marker check (`NotJpeg`, mirroring the iterator's
    // SOI/EOI validity rule), and SOI-only / SOI+EOI streams with
    // no SOF/SOS frame data fail to decode (Java `validate`
    // returns false: foundSOS/foundSOF stay false).
    assert_eq!(transcode_jpeg(&[1, 2, 3]), Err(ImageError::NotJpeg));
    for bytes in [
        &[0xFF, 0xD8][..],
        &[0xFF, 0xD8, 0xFF, 0xD9][..],
        // SOI, then a DQT marker header claiming 16 bytes of
        // segment that are not there.
        &[0xFF, 0xD8, 0xFF, 0xDB, 0x00, 0x10, 0x00][..],
    ] {
        assert!(
            matches!(transcode_jpeg(bytes), Err(ImageError::Decode(_))),
            "degenerate stream {bytes:02X?} must not transcode"
        );
    }
}
