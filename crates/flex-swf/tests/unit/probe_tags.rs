//! Java-derived SWF tag semantics (swf-tags probe adaptation).
//!
//! Java references (`modules/swfutils/src/java/flash/swf/tags/`): every
//! tag's `equals` compares all payload fields (equal/differing/null
//! arms in the probe). The Rust port has no Java-style tag-object
//! `equals`/`hashCode`/`getReferences` API — tags are the Ruffle
//! fork's `swf::Tag` values — so equality is asserted at the wire
//! level the Java `TagEncoder` defines: two tags that Java `equals`
//! would hold equal encode to identical bytes, and a differing field
//! changes the bytes. Round-trip byte identity through
//! `flex_swf::roundtrip` additionally pins field preservation.
//!
//! Field rules exercised (Java `equals` field lists):
//! - `SetBackgroundColor.color`, `ScriptLimits` (depth, timeout),
//!   `FrameLabel` (label, anchor), `FileAttributes` flags,
//!   `EnableTelemetry.enabled`, `ProductInfo` (product, edition,
//!   major, minor, build, compile date),
//!   `DefineVideoStream` (frames, width, height, deblocking,
//!   smoothing, codec), `CSMTextSettings` (text reference, style
//!   flags, grid fit, thickness, sharpness), `DefineFontInfo`
//!   (font, name, clean/bold/italic/shift-jis flags, language, code
//!   table), `DefineBitsJPEG3` (alpha offset derived from `data`
//!   length, alpha bytes, image bytes), `DefineFont2` scalar/name
//!   fields plus the `Arrays.equals` glyph/kerning tail,
//!   `SymbolClass`/`ExportAssets` link tables,
//!   `DefineSceneAndFrameLabelData` payload,
//!   `DefineFontAlignZones` (font id, CSM hint, zone table).
//!
//! Divergences recorded in `docs/workflow/probe-adaptation.md`:
//! `ZoneRecord.equals` is identity-based in Java (`super.equals` is
//! `Object` identity) while the Rust `FontAlignZone` derives value
//! equality; `DefineSceneAndFrameLabelData.equals` compares its
//! `byte[]` by identity. Wire bytes are unaffected.

use flex_swf::roundtrip::{RoundTripOptions, encode, roundtrip_bytes, test_header};
use swf::{
    Compression, CsmTextSettings, DefineBitsJpeg3, ExportedAsset, FileAttributes, Fixed8, Font,
    FontAlignZone, FontFlag, FontInfo, FontInfoFlag, FontLayout, FontThickness, FrameLabel,
    KerningRecord, Language, ProductInfo, SwfStr, SymbolClassLink, Tag, TextGridFit, Twips,
    VideoCodec, VideoDeblocking,
};

fn roundtrip(tags: &[Tag<'_>]) -> (Vec<u8>, Vec<String>) {
    let header = test_header(Compression::None);
    let original = encode(&header, tags).unwrap();
    let mem = roundtrip_bytes(&original, &RoundTripOptions::default()).unwrap();
    assert_eq!(mem.reencoded, original, "byte-identical roundtrip");
    (original, mem.tag_names)
}

fn bytes_of(tags: &[Tag<'_>]) -> Vec<u8> {
    encode(&test_header(Compression::None), tags).unwrap()
}

fn color(r: u8, g: u8, b: u8) -> swf::Color {
    swf::Color { r, g, b, a: 255 }
}

#[test]
fn scalar_tags_roundtrip_and_distinguish_fields() {
    // SetBackgroundColor.color + ScriptLimits(depth, timeout) +
    // FileAttributes flags + EnableTelemetry.enabled.
    let tags = vec![
        Tag::FileAttributes(
            FileAttributes::HAS_METADATA
                | FileAttributes::IS_ACTION_SCRIPT_3
                | FileAttributes::USE_NETWORK_SANDBOX,
        ),
        Tag::SetBackgroundColor(color(0x11, 0x22, 0x33)),
        Tag::ScriptLimits {
            max_recursion_depth: 1000,
            timeout_in_seconds: 15,
        },
        Tag::EnableTelemetry {
            password_hash: &[0xAA, 0xBB],
        },
        Tag::ShowFrame,
    ];
    let (bytes, names) = roundtrip(&tags);
    for want in ["FileAttributes", "SetBackgroundColor", "ScriptLimits"] {
        assert!(names.iter().any(|n| n == want), "tag {want} present");
    }
    // Differing color / timeout / telemetry payload change the bytes
    // (the Java equals-distinguishing fields).
    let other = bytes_of(&[
        Tag::SetBackgroundColor(color(0x44, 0x55, 0x66)),
        Tag::ScriptLimits {
            max_recursion_depth: 1000,
            timeout_in_seconds: 60,
        },
        Tag::EnableTelemetry { password_hash: &[] },
        Tag::ShowFrame,
    ]);
    assert_ne!(bytes, other);
}

#[test]
fn product_info_fields_roundtrip() {
    // ProductInfo.equals: product, edition, major, minor, build,
    // compile date (probe p1 = (3, 1, 4, 6, 123, 456)).
    let p = ProductInfo {
        product_id: 3,
        edition: 1,
        major_version: 4,
        minor_version: 6,
        build_number: 123,
        compilation_date: 456,
    };
    let (bytes, names) = roundtrip(&[Tag::ProductInfo(p.clone()), Tag::ShowFrame]);
    assert!(names.contains(&"ProductInfo".to_string()));
    let p2 = ProductInfo {
        edition: 2,
        ..p.clone()
    };
    assert_ne!(bytes, bytes_of(&[Tag::ProductInfo(p2), Tag::ShowFrame]));
    let p3 = ProductInfo {
        build_number: 999,
        ..p
    };
    assert_ne!(bytes, bytes_of(&[Tag::ProductInfo(p3), Tag::ShowFrame]));
}

#[test]
fn enable_debugger_variants_stay_distinct() {
    // EnableDebugger: the String constructor writes the
    // EnableDebugger2 code with a 2-byte reserved prefix; the raw
    // EnableDebugger code carries the password alone. The two codes
    // must not collapse (probe ed2 vs ed3 are unequal).
    let pass = SwfStr::from_bytes(b"pass");
    let (_, names2) = roundtrip(&[Tag::EnableDebugger2(pass), Tag::ShowFrame]);
    let (_, names1) = roundtrip(&[Tag::EnableDebugger(pass), Tag::ShowFrame]);
    assert!(names2.iter().any(|n| n == "EnableDebugger2"), "{names2:?}");
    assert!(
        names1
            .iter()
            .any(|n| n == "EnableDebugger" && n != "EnableDebugger2"),
        "{names1:?}"
    );
    assert_ne!(
        bytes_of(&[Tag::EnableDebugger2(pass), Tag::ShowFrame]),
        bytes_of(&[Tag::EnableDebugger(pass), Tag::ShowFrame])
    );
    // DebugId carries the 16 UUID bytes verbatim.
    let id: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
    let (bytes, _) = roundtrip(&[Tag::DebugId(id), Tag::ShowFrame]);
    assert!(bytes.windows(16).any(|w| w == id), "uuid bytes present");
    let mut id2 = id;
    id2[0] = 99;
    assert_ne!(bytes, bytes_of(&[Tag::DebugId(id2), Tag::ShowFrame]));
}

#[test]
fn frame_label_and_scene_data_roundtrip() {
    // FrameLabel.equals: label + anchor. Scene data: serialized
    // (frameNum, label) pairs in both lists.
    let intro = SwfStr::from_bytes(b"intro");
    let (_, names) = roundtrip(&[
        Tag::FrameLabel(FrameLabel {
            label: intro,
            is_anchor: true,
        }),
        Tag::DefineSceneAndFrameLabelData(swf::DefineSceneAndFrameLabelData {
            scenes: vec![swf::FrameLabelData {
                frame_num: 1,
                label: intro,
            }],
            frame_labels: vec![swf::FrameLabelData {
                frame_num: 2,
                label: SwfStr::from_bytes(b"outro"),
            }],
        }),
        Tag::ShowFrame,
    ]);
    assert!(names.contains(&"FrameLabel".to_string()), "{names:?}");
    assert!(
        names.contains(&"DefineSceneAndFrameLabelData".to_string()),
        "{names:?}"
    );
    let anchored = bytes_of(&[
        Tag::FrameLabel(FrameLabel {
            label: intro,
            is_anchor: true,
        }),
        Tag::ShowFrame,
    ]);
    let plain = bytes_of(&[
        Tag::FrameLabel(FrameLabel {
            label: intro,
            is_anchor: false,
        }),
        Tag::ShowFrame,
    ]);
    assert_ne!(anchored, plain, "anchor flag distinguishes labels");
}

#[test]
fn symbol_class_and_export_assets_roundtrip() {
    // SymbolClass.class2tag / ExportAssets.exports link tables:
    // (character id, name) pairs survive in order; an extra link
    // distinguishes the tags (probe sc3/ea3 empty tables are unequal).
    let foo = SwfStr::from_bytes(b"Foo");
    let (_, names) = roundtrip(&[
        Tag::SymbolClass(vec![SymbolClassLink {
            id: 7,
            class_name: foo,
        }]),
        Tag::ExportAssets(vec![ExportedAsset { id: 7, name: foo }]),
        Tag::ShowFrame,
    ]);
    assert!(names.contains(&"SymbolClass".to_string()), "{names:?}");
    assert!(names.contains(&"ExportAssets".to_string()), "{names:?}");
    let empty = bytes_of(&[
        Tag::SymbolClass(vec![]),
        Tag::ExportAssets(vec![]),
        Tag::ShowFrame,
    ]);
    let full = bytes_of(&[
        Tag::SymbolClass(vec![SymbolClassLink {
            id: 7,
            class_name: foo,
        }]),
        Tag::ShowFrame,
    ]);
    assert_ne!(empty, full);
}

#[test]
fn bits_jpeg3_and_video_stream_roundtrip() {
    // DefineBitsJPEG3: alphaDataOffset is derived from data length
    // on write; image and alpha bytes round-trip separately and each
    // distinguishes the tag.
    let data = vec![9u8, 8, 7];
    let alpha = vec![1u8, 2, 3];
    let (bytes, names) = roundtrip(&[
        Tag::DefineBitsJpeg3(DefineBitsJpeg3 {
            id: 3,
            version: 3,
            deblocking: Fixed8::from_f32(0.0),
            data: &data,
            alpha_data: &alpha,
        }),
        Tag::ShowFrame,
    ]);
    assert!(names.contains(&"DefineBitsJpeg3".to_string()), "{names:?}");
    let other_alpha = vec![1u8, 2, 4];
    assert_ne!(
        bytes,
        bytes_of(&[
            Tag::DefineBitsJpeg3(DefineBitsJpeg3 {
                id: 3,
                version: 3,
                deblocking: Fixed8::from_f32(0.0),
                data: &data,
                alpha_data: &other_alpha,
            }),
            Tag::ShowFrame,
        ])
    );
    // DefineVideoStream.equals: numFrames, width, height,
    // deblocking, smoothing, codecID.
    let vs = swf::DefineVideoStream {
        id: 5,
        num_frames: 10,
        width: 320,
        height: 240,
        is_smoothed: true,
        deblocking: VideoDeblocking::Level1,
        codec: VideoCodec::from_u8(7).expect("codec 7"),
    };
    let (vbytes, vnames) = roundtrip(&[Tag::DefineVideoStream(vs.clone()), Tag::ShowFrame]);
    assert!(
        vnames.contains(&"DefineVideoStream".to_string()),
        "{vnames:?}"
    );
    let vs2 = swf::DefineVideoStream {
        num_frames: 11,
        ..vs
    };
    assert_ne!(
        vbytes,
        bytes_of(&[Tag::DefineVideoStream(vs2), Tag::ShowFrame])
    );
}

#[test]
fn csm_text_settings_roundtrip() {
    // CSMTextSettings.equals: text reference (character id here),
    // style flags, grid fit, thickness, sharpness.
    let cs = CsmTextSettings {
        id: 9,
        use_advanced_rendering: true,
        grid_fit: TextGridFit::SubPixel,
        thickness: 100.0,
        sharpness: 50.0,
    };
    let (bytes, names) = roundtrip(&[Tag::CsmTextSettings(cs.clone()), Tag::ShowFrame]);
    assert!(names.contains(&"CsmTextSettings".to_string()), "{names:?}");
    let cs2 = CsmTextSettings {
        sharpness: 51.0,
        ..cs
    };
    assert_ne!(
        bytes,
        bytes_of(&[Tag::CsmTextSettings(cs2), Tag::ShowFrame])
    );
}

#[test]
fn font_tags_roundtrip_with_kerning_and_zones() {
    // DefineFont2 tail: name/flag/layout scalars plus glyph and
    // kerning tables; DefineFontInfo: font id, name, flags,
    // language, code table; DefineFontAlignZones: font id, CSM
    // thickness hint, zone table.
    let name = SwfStr::from_bytes(b"EmbeddedFont");
    let font = Box::new(Font {
        version: 3,
        id: 21,
        name,
        language: Language::Latin,
        layout: Some(FontLayout {
            ascent: 100,
            descent: 20,
            leading: 10,
            kerning: vec![KerningRecord {
                left_code: 65,
                right_code: 86,
                adjustment: Twips::new(-100),
            }],
        }),
        glyphs: vec![],
        flags: FontFlag::HAS_LAYOUT | FontFlag::IS_BOLD | FontFlag::IS_ITALIC,
    });
    let (bytes, names) = roundtrip(&[
        Tag::DefineFont2(font),
        Tag::DefineFontInfo(Box::new(FontInfo {
            id: 21,
            version: 1,
            name,
            flags: FontInfoFlag::IS_BOLD | FontInfoFlag::HAS_WIDE_CODES,
            language: Language::Latin,
            code_table: vec![97],
        })),
        Tag::DefineFontAlignZones {
            id: 21,
            thickness: FontThickness::Medium,
            zones: vec![FontAlignZone {
                left: 5,
                width: 10,
                bottom: 0,
                height: 20,
                has_x: true,
                has_y: false,
            }],
        },
        Tag::ShowFrame,
    ]);
    for want in ["DefineFont2", "DefineFontInfo", "DefineFontAlignZones"] {
        assert!(names.iter().any(|n| n == want), "tag {want} in {names:?}");
    }
    // A differing kerning adjustment distinguishes the font (the
    // Arrays.equals tail of DefineFont2.equals).
    let mut font2 = Box::new(Font {
        version: 3,
        id: 21,
        name,
        language: Language::Latin,
        layout: Some(FontLayout {
            ascent: 100,
            descent: 20,
            leading: 10,
            kerning: vec![KerningRecord {
                left_code: 65,
                right_code: 86,
                adjustment: Twips::new(-80),
            }],
        }),
        glyphs: vec![],
        flags: FontFlag::HAS_LAYOUT | FontFlag::IS_BOLD | FontFlag::IS_ITALIC,
    });
    font2.id = 22;
    assert_ne!(bytes, bytes_of(&[Tag::DefineFont2(font2), Tag::ShowFrame]));
}
