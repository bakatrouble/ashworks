//! Synthetic SWF round-trips through Ruffle `swf`.

use std::collections::HashSet;

use flex_swf::roundtrip::{
    collect_swf_files, encode, roundtrip_bytes, roundtrip_corpus, test_header, RoundTripOptions,
};
use swf::{
    AudioCompression, BitmapFormat, Color, Compression, DefineBinaryData, DefineBitsJpeg3,
    DefineBitsLossless, DoAbc2, DoAbc2Flag, FileAttributes, Fixed8, Font, Font4, FontFlag,
    FontInfo, FontInfoFlag, FontV1, Header, Language, ProductInfo, Rectangle, Sound, SoundFormat,
    SoundStreamHead, SwfStr, SymbolClassLink, Tag, Twips,
};

/// Minimal ABC payload (opaque to the SWF layer): minor + major version.
const FAKE_ABC: &[u8] = &[
    0x10, 0x00, 0x2E, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
/// Minimal JPEG payload (SOI + EOI); opaque to the SWF layer.
const FAKE_JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xD9];

#[test]
fn synthetic_hot_emit_set_is_byte_identical() {
    let abc = FAKE_ABC.to_vec();
    let tags = vec![
        Tag::FileAttributes(
            FileAttributes::IS_ACTION_SCRIPT_3
                | FileAttributes::HAS_METADATA
                | FileAttributes::USE_NETWORK_SANDBOX,
        ),
        Tag::SetBackgroundColor(Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        }),
        Tag::Metadata(SwfStr::from_bytes(b"<xmp/>")),
        Tag::ProductInfo(ProductInfo {
            product_id: 1,
            edition: 1,
            major_version: 4,
            minor_version: 16,
            build_number: 12345,
            compilation_date: 0,
        }),
        Tag::SymbolClass(vec![SymbolClassLink {
            id: 1,
            class_name: SwfStr::from_bytes(b"Main"),
        }]),
        Tag::DoAbc2(DoAbc2 {
            flags: DoAbc2Flag::empty(),
            name: SwfStr::from_bytes(b"frame1"),
            data: &abc,
        }),
        Tag::DoAbc(&abc),
        Tag::ShowFrame,
    ];
    let header = test_header(Compression::None);
    let original = encode(&header, &tags).unwrap();
    let mem = roundtrip_bytes(&original, &RoundTripOptions::default()).unwrap();
    assert_eq!(mem.num_tags, tags.len(), "all hot-emit tags parse");
    assert_eq!(mem.reencoded, original, "hot-emit set is byte-identical");
    for want in [
        "FileAttributes",
        "Metadata",
        "ProductInfo",
        "SymbolClass",
        "DoAbc2",
        "DoAbc",
        "ShowFrame",
    ] {
        assert!(
            mem.tag_names.iter().any(|t| t == want),
            "tag {want} present"
        );
    }
}

#[test]
fn synthetic_bitmap_tags_roundtrip() {
    let jpeg = FAKE_JPEG.to_vec();
    let alpha = vec![0x78, 0x9C, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01];
    let lossless_data = vec![0x11, 0x22, 0x33, 0xFF, 0x44, 0x55, 0x66, 0xFF];
    let tags = vec![
        Tag::JpegTables(&jpeg),
        Tag::DefineBits {
            id: 1,
            jpeg_data: &jpeg,
        },
        Tag::DefineBitsJpeg2 {
            id: 2,
            jpeg_data: &jpeg,
        },
        Tag::DefineBitsJpeg3(DefineBitsJpeg3 {
            id: 3,
            version: 3,
            deblocking: Fixed8::ZERO,
            data: &jpeg,
            alpha_data: &alpha,
        }),
        Tag::DefineBitsLossless(DefineBitsLossless {
            version: 1,
            id: 4,
            format: BitmapFormat::Rgb32,
            width: 2,
            height: 1,
            data: std::borrow::Cow::Borrowed(&lossless_data),
        }),
        Tag::DefineBitsLossless(DefineBitsLossless {
            version: 2,
            id: 5,
            format: BitmapFormat::Rgb32,
            width: 2,
            height: 1,
            data: std::borrow::Cow::Borrowed(&lossless_data),
        }),
        Tag::DefineBinaryData(DefineBinaryData { id: 6, data: &jpeg }),
        Tag::ShowFrame,
    ];
    let header = test_header(Compression::None);
    let original = encode(&header, &tags).unwrap();
    let mem = roundtrip_bytes(&original, &RoundTripOptions::default()).unwrap();
    assert_eq!(mem.reencoded, original, "bitmap tags are byte-identical");
    // Lossless v1 vs v2 stay distinct codes.
    let lossless = mem
        .tag_names
        .iter()
        .filter(|t| *t == "DefineBitsLossless")
        .count();
    assert_eq!(lossless, 2);
}

#[test]
fn synthetic_sound_and_font_tags_roundtrip() {
    let mp3 = vec![0xFF, 0xFB, 0x90, 0x00, 0x01, 0x02, 0x03, 0x04];
    let sound_format = SoundFormat {
        compression: AudioCompression::Mp3,
        sample_rate: 44100,
        is_stereo: false,
        is_16_bit: true,
    };
    let tags = vec![
        Tag::DefineSound(Sound {
            id: 10,
            format: sound_format.clone(),
            num_samples: 1152,
            data: &mp3,
        }),
        Tag::SoundStreamHead(SoundStreamHead {
            stream_format: sound_format.clone(),
            playback_format: sound_format.clone(),
            num_samples_per_block: 1152,
            latency_seek: 0,
        }),
        Tag::SoundStreamBlock(&mp3),
        Tag::DefineFont(FontV1 {
            id: 20,
            // DefineFont v1 has no glyph-count field: the reader derives
            // the count from the offset table, so zero glyphs is not
            // representable (writer emits id-only, reader hits EOF).
            glyphs: vec![vec![]],
        }),
        Tag::DefineFont2(Box::new(Font {
            version: 3,
            id: 21,
            name: SwfStr::from_bytes(b"Arial"),
            language: Language::Latin,
            layout: None,
            glyphs: vec![],
            flags: FontFlag::empty(),
        })),
        Tag::DefineFontInfo(Box::new(FontInfo {
            id: 21,
            version: 1,
            name: SwfStr::from_bytes(b"Arial"),
            flags: FontInfoFlag::HAS_WIDE_CODES,
            language: Language::Unknown,
            code_table: vec![],
        })),
        Tag::DefineFont4(Font4 {
            id: 22,
            is_italic: false,
            is_bold: false,
            name: SwfStr::from_bytes(b"CFFFont"),
            data: None,
        }),
        Tag::DoAction(&mp3),
        Tag::DoInitAction {
            id: 1,
            action_data: &mp3,
        },
        Tag::ShowFrame,
    ];
    let header = test_header(Compression::None);
    let original = encode(&header, &tags).unwrap();
    let mem = roundtrip_bytes(&original, &RoundTripOptions::default()).unwrap();
    assert_eq!(
        mem.reencoded, original,
        "sound/font/AVM1 tags are byte-identical"
    );
    for want in [
        "DefineSound",
        "DefineFont",
        "DefineFont2",
        "DefineFont4",
        "DoAction",
        "DoInitAction",
    ] {
        assert!(
            mem.tag_names.iter().any(|t| t == want),
            "tag {want} present"
        );
    }
}

#[test]
fn synthetic_compressed_inputs_roundtrip() {
    let tags = vec![
        Tag::FileAttributes(FileAttributes::IS_ACTION_SCRIPT_3),
        Tag::SymbolClass(vec![SymbolClassLink {
            id: 1,
            class_name: SwfStr::from_bytes(b"Main"),
        }]),
        Tag::ShowFrame,
    ];
    for compression in [Compression::None, Compression::Zlib, Compression::Lzma] {
        let header = test_header(compression);
        let original = encode(&header, &tags).unwrap();
        let mem = roundtrip_bytes(&original, &RoundTripOptions::default()).unwrap();
        assert_eq!(mem.source_compression, compression);
        assert_eq!(
            mem.reencoded, original,
            "self-encoded {compression:?} is byte-identical"
        );
    }
}

#[test]
fn recompress_gate_changes_bytes_but_preserves_tags() {
    let tags = vec![
        Tag::FileAttributes(FileAttributes::IS_ACTION_SCRIPT_3),
        Tag::ShowFrame,
    ];
    let original = encode(&test_header(Compression::None), &tags).unwrap();
    assert!(original.starts_with(b"FWS"));

    // Default: preserve compression → identical.
    let mem = roundtrip_bytes(&original, &RoundTripOptions::default()).unwrap();
    assert_eq!(mem.reencoded, original);

    // Opt-in lossy gate: recompress to zlib → bytes differ at magic.
    let gated = RoundTripOptions {
        recompress: Some(Compression::Zlib),
    };
    let lossy = roundtrip_bytes(&original, &gated).unwrap();
    assert!(lossy.reencoded.starts_with(b"CWS"));
    assert_ne!(lossy.reencoded, original);
    assert_eq!(lossy.tag_names, mem.tag_names, "tag stream preserved");
}

#[test]
fn corpus_collect_and_report_over_fixture_dir() {
    let dir = std::env::temp_dir().join(format!("flex-swf-spike-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let tags = vec![
        Tag::FileAttributes(FileAttributes::IS_ACTION_SCRIPT_3),
        Tag::ShowFrame,
    ];
    let bytes = encode(&test_header(Compression::None), &tags).unwrap();
    std::fs::write(dir.join("a.swf"), &bytes).unwrap();
    std::fs::write(dir.join("B.SWF"), &bytes).unwrap();
    std::fs::write(dir.join("ignore.txt"), b"not a swf").unwrap();

    let files = collect_swf_files(&[dir.as_path()]);
    assert_eq!(files.len(), 2, "case-insensitive *.swf collection");

    let report = roundtrip_corpus(&[dir.as_path()], &RoundTripOptions::default());
    assert_eq!(report.total_files(), 2);
    assert_eq!(report.parsed_ok(), 2);
    assert_eq!(report.parse_failures(), 0);
    assert_eq!(report.byte_identical(), 2);
    assert_eq!(report.identical_rate(), Some(1.0));
    assert_eq!(report.total_tags, 4);
    let names: HashSet<&str> = report.tag_histogram.keys().map(String::as_str).collect();
    assert!(names.contains("FileAttributes") && names.contains("ShowFrame"));

    let _ = std::fs::remove_dir_all(&dir);
}

/// Minimal `Header` shape check: the unit file drives the same constructor
/// the library exposes for synthetic fixtures.
#[test]
fn test_header_shape_matches_library() {
    let header: Header = test_header(Compression::Zlib);
    assert_eq!(header.version, 10);
    assert_eq!(header.num_frames, 1);
    assert_eq!(header.stage_size.x_max, Twips::from_pixels(550.0));
    assert_eq!(header.stage_size.y_max, Twips::from_pixels(400.0));
    let _: Rectangle<Twips> = header.stage_size;
}
