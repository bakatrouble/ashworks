//! Java-derived SWF tag semantics (longtail probe adaptation for
//! `swf-tags-probe` and the encoder arm of `swf-encoder-probe`).
//! See `probe_longtail.rs` for the value-type half and the shared
//! Java equality rule: each tag's `equals` compares its payload
//! fields, asserted here at the wire level the Java `TagEncoder`
//! defines (equal tags encode identically; a differing field
//! changes the bytes; payloads round-trip byte-identically).

use flex_swf::roundtrip::{RoundTripOptions, encode, roundtrip_bytes, test_header};
use swf::{
    ButtonColorTransform, ColorTransform, Compression, DoAbc2, DoAbc2Flag, EditText, ExportedAsset,
    FileAttributes, Fixed8, Header, Rectangle, RemoveObject, Sprite, SwfStr, Tag, Twips,
    VideoFrame,
};

fn roundtrip(tags: &[Tag<'_>]) -> Vec<u8> {
    let header = test_header(Compression::None);
    let original = encode(&header, tags).unwrap();
    let mem = roundtrip_bytes(&original, &RoundTripOptions::default()).unwrap();
    assert_eq!(mem.reencoded, original, "byte-identical roundtrip");
    original
}

fn bytes_of(tags: &[Tag<'_>]) -> Vec<u8> {
    encode(&test_header(Compression::None), tags).unwrap()
}

#[test]
fn import_assets_variants_roundtrip_and_distinguish() {
    // ImportAssets.equals: url + downloadNow + SHA1 + records.
    // The v1/v2 codes stay distinct on the wire (probe ia1 vs a
    // stagImportAssets2 tag are unequal); the record list
    // (ImportRecord name arm) participates. downloadNow/SHA1
    // have no Rust fields — probe-adaptation.md.
    let url = SwfStr::from_bytes(b"lib.swf");
    let imports = vec![ExportedAsset {
        id: 1,
        name: SwfStr::from_bytes(b"symbol"),
    }];
    let v1 = Tag::ImportAssets {
        url,
        imports: imports.clone(),
    };
    let v2 = Tag::ImportAssets2 {
        url,
        imports: imports.clone(),
    };
    let b1 = roundtrip(&[v1, Tag::ShowFrame]);
    let b2 = roundtrip(&[v2, Tag::ShowFrame]);
    assert_ne!(b1, b2, "ImportAssets and ImportAssets2 are distinct codes");
    let bare = Tag::ImportAssets {
        url,
        imports: vec![],
    };
    assert_ne!(
        b1,
        bytes_of(&[bare, Tag::ShowFrame]),
        "record list distinguishes"
    );
    let renamed = Tag::ImportAssets {
        url: SwfStr::from_bytes(b"other.swf"),
        imports,
    };
    assert_ne!(
        b1,
        bytes_of(&[renamed, Tag::ShowFrame]),
        "url distinguishes"
    );
}

#[test]
fn edit_text_presence_flags_roundtrip() {
    // DefineEditText.equals presence arms: hasText, wordWrap,
    // hasFont, hasTextColor, hasMaxLength, hasLayout (probe sets
    // hasText/wordWrap/hasFont). The Rust builder setters toggle
    // the same wire flag bits.
    let edit = EditText::new()
        .with_id(7)
        .with_bounds(Rectangle {
            x_min: Twips::ZERO,
            x_max: Twips::from_pixels(50.0),
            y_min: Twips::ZERO,
            y_max: Twips::from_pixels(10.0),
        })
        .with_font_id(3, Twips::from_pixels(12.0))
        .with_is_word_wrap(true)
        .with_initial_text(Some(SwfStr::from_bytes(b"hi")));
    assert!(edit.font_id() == Some(3), "hasFont arm");
    assert!(edit.is_word_wrap(), "wordWrap arm");
    assert!(edit.initial_text().is_some(), "hasText arm");
    let flags = edit.flags();
    assert!(
        flags.contains(swf::EditTextFlag::HAS_FONT)
            && flags.contains(swf::EditTextFlag::WORD_WRAP)
            && flags.contains(swf::EditTextFlag::HAS_TEXT),
        "flags: {flags:?}"
    );
    let bytes = roundtrip(&[Tag::DefineEditText(Box::new(edit.clone())), Tag::ShowFrame]);
    let no_wrap = Tag::DefineEditText(Box::new(
        EditText::new()
            .with_id(7)
            .with_bounds(Rectangle {
                x_min: Twips::ZERO,
                x_max: Twips::from_pixels(50.0),
                y_min: Twips::ZERO,
                y_max: Twips::from_pixels(10.0),
            })
            .with_font_id(3, Twips::from_pixels(12.0))
            .with_initial_text(Some(SwfStr::from_bytes(b"hi"))),
    ));
    assert_ne!(
        bytes,
        bytes_of(&[no_wrap, Tag::ShowFrame]),
        "wordWrap distinguishes"
    );
}

#[test]
fn misc_tag_shapes_roundtrip_and_distinguish() {
    // Batch of the remaining swf-tags-probe tags at the wire
    // level (Java equals field lists in the module doc):
    // RemoveObject (depth + optional ref), VideoFrame
    // (stream + frameNum + data), DefineButtonCxform
    // (button + colorTransform), DoABC (name + flag + abc),
    // GenericTag (code + data — Rust `Unknown`), DefineSprite
    // (id + framecount + nested tag list).
    let remove2 = Tag::RemoveObject(RemoveObject {
        depth: 3,
        character_id: Some(9),
    });
    let remove1 = Tag::RemoveObject(RemoveObject {
        depth: 3,
        character_id: None,
    });
    let rb = roundtrip(&[remove2, Tag::ShowFrame]);
    assert_ne!(
        rb,
        bytes_of(&[remove1, Tag::ShowFrame]),
        "ref presence distinguishes"
    );
    let data = [1u8, 2, 3];
    let vf = Tag::VideoFrame(VideoFrame {
        stream_id: 6,
        frame_num: 1,
        data: &data,
    });
    let vb = roundtrip(&[vf, Tag::ShowFrame]);
    let vf2 = Tag::VideoFrame(VideoFrame {
        stream_id: 6,
        frame_num: 2,
        data: &data,
    });
    assert_ne!(
        vb,
        bytes_of(&[vf2, Tag::ShowFrame]),
        "frameNum distinguishes"
    );
    let bcx = Tag::DefineButtonColorTransform(ButtonColorTransform {
        id: 8,
        color_transforms: vec![ColorTransform::IDENTITY],
    });
    roundtrip(&[bcx, Tag::ShowFrame]);
    let abc_data = [0x10u8, 0x00, 0x2E, 0x00];
    let abc = |flags: DoAbc2Flag| {
        Tag::DoAbc2(DoAbc2 {
            flags,
            name: SwfStr::from_bytes(b"mod"),
            data: &abc_data,
        })
    };
    let ab = roundtrip(&[abc(DoAbc2Flag::empty()), Tag::ShowFrame]);
    let abc_lazy = abc(DoAbc2Flag::LAZY_INITIALIZE);
    assert_ne!(
        ab,
        bytes_of(&[abc_lazy, Tag::ShowFrame]),
        "flag distinguishes"
    );
    // GenericTag with an unhandled code is the fork's Unknown
    // (the probe's 9999 arm is object-level only — SWF tag codes
    // are 10-bit on the wire, and assigned codes have typed
    // readers, so use an unassigned in-range code).
    let unk = Tag::Unknown {
        tag_code: 1000,
        data: &data,
    };
    let ub = roundtrip(&[unk, Tag::ShowFrame]);
    let unk2 = Tag::Unknown {
        tag_code: 1000,
        data: &[9, 8, 7],
    };
    assert_ne!(
        ub,
        bytes_of(&[unk2, Tag::ShowFrame]),
        "payload distinguishes"
    );
    // DefineSprite: framecount participates in equals (probe
    // sp1.framecount = 2 vs sp3 default unequal).
    let sprite = |frames: u16| {
        Tag::DefineSprite(Sprite {
            id: 11,
            num_frames: frames,
            tags: vec![Tag::ShowFrame],
        })
    };
    let sb = roundtrip(&[sprite(2), Tag::ShowFrame]);
    assert_ne!(
        sb,
        bytes_of(&[sprite(0), Tag::ShowFrame]),
        "framecount distinguishes"
    );
}

#[test]
fn encoder_min_bits_governs_rectangle_widths() {
    // SwfEncoder.minBits(number, 1) (signed) drives the RECT
    // field widths (`Rect.nbits()` = minBits(maxNum(coords), 1),
    // floored at 1). Probe magnitudes 0/1/2/127/128/32767/65535
    // give signed widths 1/3/3/9/9/17/18 — note the Mersenne
    // bump at 127 and 32767 (an index equal to the count needs
    // the extra bit). The first RECT byte is the 5-bit width
    // followed by the x_min sign bit (0 here).
    let cases: &[(i32, u8)] = &[
        (0, 1 << 3),
        (1, 3 << 3),
        (2, 3 << 3),
        (127, 9 << 3),
        (128, 9 << 3),
        (255, 10 << 3),
        (32_767, 17 << 3),
        (65_535, 18 << 3),
    ];
    for &(magnitude, want_byte) in cases {
        let header = Header {
            compression: Compression::None,
            version: 10,
            stage_size: Rectangle {
                x_min: Twips::ZERO,
                x_max: Twips::new(magnitude),
                y_min: Twips::ZERO,
                y_max: Twips::ZERO,
            },
            frame_rate: Fixed8::from_f32(12.0),
            num_frames: 0,
        };
        let bytes = encode(&header, &[Tag::ShowFrame]).unwrap();
        assert_eq!(&bytes[..3], b"FWS");
        assert_eq!(
            bytes[8], want_byte,
            "magnitude {magnitude}: RECT width byte"
        );
    }
}

#[test]
fn movie_export_header_carries_version_rate_and_size() {
    // MovieEncoder.export writes the header (version, framerate,
    // stage size), FileAttributes, the optional tags, a ShowFrame
    // per frame, and End. The probe builds version 8 / rate 12 /
    // empty frames; the header fields must survive encode→parse
    // and the export must distinguish a different frame rate.
    let header = Header {
        compression: Compression::None,
        version: 8,
        stage_size: Rectangle {
            x_min: Twips::ZERO,
            x_max: Twips::from_pixels(275.0),
            y_min: Twips::ZERO,
            y_max: Twips::from_pixels(200.0),
        },
        frame_rate: Fixed8::from_f32(12.0),
        num_frames: 0,
    };
    let tags = vec![
        Tag::FileAttributes(FileAttributes::IS_ACTION_SCRIPT_3),
        Tag::ShowFrame,
    ];
    let bytes = encode(&header, &tags).unwrap();
    assert_eq!(&bytes[..3], b"FWS", "uncompressed export");
    assert_eq!(bytes[3], 8, "version byte");
    let parsed_header = flex_swf::limits::decompress_swf_checked(&bytes).unwrap();
    let movie = swf::parse_swf(&parsed_header).unwrap();
    assert_eq!(movie.header.version(), 8);
    assert_eq!(movie.header.frame_rate(), Fixed8::from_f32(12.0));
    assert_eq!(movie.header.num_frames(), 0, "empty frame loop");
    assert_eq!(movie.header.stage_size().x_max, Twips::from_pixels(275.0));
    let mut other = header.clone();
    other.frame_rate = Fixed8::from_f32(24.0);
    assert_ne!(
        bytes,
        encode(&other, &tags).unwrap(),
        "frame rate distinguishes"
    );
}
