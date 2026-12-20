//! Java-derived frame/control tag and decoder semantics
//! (swfmodel probe adaptation, taghandler-probe +
//! swfdecoder-probe slices).
//!
//! Java references: `MovieDecoder.java` frame/control callbacks
//! and singleton arms, `TagHandler.java:298-300` (the no-op
//! `error`), and `SwfDecoder.java:84-100,122-171,266-340`
//! (EOF rules and version-dependent string decoding). The Rust
//! tag stream defines the wire-level behavior asserted here; the
//! visitor/movie-model surface is in the gap ledger.

use flex_swf::roundtrip::{RoundTripOptions, encode, roundtrip_bytes, test_header};
use swf::{
    AudioCompression, ColorTransform, Compression, Fixed8, Matrix, PlaceObject, PlaceObjectAction,
    SoundEvent, SoundFormat, SwfStr, Tag,
};

use super::probe_swfmodel::{bytes_of, color, sound_info, with_parsed};

/// Frame/control callbacks the taghandler probe drives through
/// `MovieDecoder` (`MovieDecoder.java:126-304`: place/remove,
/// tab index, sound head/block, start sound, video frame,
/// button cxform/sound collectors, import assets, unknown) at
/// the wire level: every tag survives encode→parse→encode in
/// stream order. (Tags the earlier slices already pin — exports,
/// symbol class, metadata, do-action/abc — are not repeated.)
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one tag stream carrying every frame/control case in order"
)]
fn frame_and_control_tags_roundtrip_in_stream_order() {
    let fmt = SoundFormat {
        compression: AudioCompression::Mp3,
        sample_rate: 22050,
        is_stereo: true,
        is_16_bit: false,
    };
    let head = swf::SoundStreamHead {
        stream_format: fmt.clone(),
        playback_format: fmt,
        num_samples_per_block: 1024,
        latency_seek: -5,
    };
    let tags: Vec<Tag<'static>> = vec![
        Tag::PlaceObject(Box::new(PlaceObject {
            version: 1,
            action: PlaceObjectAction::Place(7),
            depth: 2,
            matrix: Some(Matrix::default()),
            color_transform: None,
            ratio: None,
            name: None,
            clip_depth: None,
            class_name: None,
            filters: None,
            background_color: None,
            blend_mode: None,
            clip_actions: None,
            has_image: false,
            is_bitmap_cached: None,
            is_visible: None,
            amf_data: None,
        })),
        Tag::RemoveObject(swf::RemoveObject {
            depth: 3,
            character_id: Some(9),
        }),
        Tag::RemoveObject(swf::RemoveObject {
            depth: 4,
            character_id: None,
        }),
        Tag::SetTabIndex {
            depth: 2,
            tab_index: 5,
        },
        Tag::StartSound(swf::StartSound {
            id: 11,
            sound_info: Box::new(sound_info(SoundEvent::Start, 2)),
        }),
        Tag::SoundStreamHead2(head.clone()),
        Tag::SoundStreamBlock(&[1, 2, 3, 4]),
        Tag::VideoFrame(swf::VideoFrame {
            stream_id: 8,
            frame_num: 42,
            data: &[1, 2, 3],
        }),
        Tag::DefineButtonColorTransform(swf::ButtonColorTransform {
            id: 7,
            color_transforms: vec![
                ColorTransform::IDENTITY,
                ColorTransform {
                    r_multiply: Fixed8::from_f32(0.5),
                    ..ColorTransform::IDENTITY
                },
            ],
        }),
        Tag::DefineFontName {
            id: 21,
            name: SwfStr::from_bytes(b"Arial"),
            copyright_info: SwfStr::from_bytes(b"copy"),
        },
        Tag::ImportAssets {
            url: SwfStr::from_bytes(b"lib.swf"),
            imports: vec![swf::ExportedAsset {
                id: 5,
                name: SwfStr::from_bytes(b"Thing"),
            }],
        },
        Tag::ImportAssets2 {
            url: SwfStr::from_bytes(b"lib2.swf"),
            imports: vec![swf::ExportedAsset {
                id: 6,
                name: SwfStr::from_bytes(b"Other"),
            }],
        },
        Tag::Unknown {
            tag_code: 999,
            data: &[9, 8, 7],
        },
        Tag::ShowFrame,
    ];
    with_parsed(&tags, |parsed| {
        let names: Vec<String> = parsed.iter().map(flex_swf::roundtrip::tag_name).collect();
        assert_eq!(
            names,
            [
                "PlaceObject",
                "RemoveObject",
                "RemoveObject",
                "SetTabIndex",
                "StartSound",
                "SoundStreamHead2",
                "SoundStreamBlock",
                "VideoFrame",
                "DefineButtonColorTransform",
                "DefineFontName",
                "ImportAssets",
                "ImportAssets2",
                "Unknown",
                "ShowFrame",
            ]
        );
        // Spot-check the fields the Java equals lists compare.
        match &parsed[1] {
            Tag::RemoveObject(r) => assert_eq!((r.depth, r.character_id), (3, Some(9))),
            other => panic!("expected RemoveObject, got {other:?}"),
        }
        match &parsed[2] {
            Tag::RemoveObject(r) => assert_eq!((r.depth, r.character_id), (4, None)),
            other => panic!("expected RemoveObject, got {other:?}"),
        }
        match &parsed[3] {
            Tag::SetTabIndex { depth, tab_index } => {
                assert_eq!((depth, tab_index), (&2, &5));
            }
            other => panic!("expected SetTabIndex, got {other:?}"),
        }
        match &parsed[5] {
            Tag::SoundStreamHead2(h) => assert_eq!(h.latency_seek, -5),
            other => panic!("expected SoundStreamHead2, got {other:?}"),
        }
        match &parsed[7] {
            Tag::VideoFrame(f) => assert_eq!((f.stream_id, f.frame_num), (8, 42)),
            other => panic!("expected VideoFrame, got {other:?}"),
        }
        match &parsed[12] {
            Tag::Unknown { tag_code, data } => {
                assert_eq!((tag_code, *data), (&999, &[9, 8, 7][..]));
            }
            other => panic!("expected Unknown, got {other:?}"),
        }
    });
    let bytes = bytes_of(&tags);
    let mem = roundtrip_bytes(&bytes, &RoundTripOptions::default()).expect("roundtrip");
    assert_eq!(mem.reencoded, bytes, "control tags byte-identical");
    // SoundStreamHead (code 13) and SoundStreamHead2 (code 45) are
    // distinct callbacks in Java (`soundStreamHead` /
    // `soundStreamHead2`, `MovieDecoder.java:239-247`); the wire
    // codes likewise differ.
    let head1 = bytes_of(&[Tag::SoundStreamHead(head.clone()), Tag::ShowFrame]);
    let head2 = bytes_of(&[Tag::SoundStreamHead2(head), Tag::ShowFrame]);
    assert_ne!(head1, head2);
}

/// Singleton tags (`MovieDecoder.java:56-228`: uuid, debugger,
/// frame label, protect, script limits, background, file
/// attributes, telemetry) error-and-overwrite in the Java movie
/// model. The Rust tag stream has no movie-level singleton
/// fields, so at the wire level both copies survive in order and
/// round-trip byte-identically; the movie-model collapse is
/// recorded in the gap ledger, not asserted here.
#[test]
fn duplicate_singleton_tags_survive_the_tag_stream() {
    let tags: Vec<Tag<'static>> = vec![
        Tag::SetBackgroundColor(color(1, 2, 3)),
        Tag::SetBackgroundColor(color(9, 9, 9)),
        Tag::ScriptLimits {
            max_recursion_depth: 10,
            timeout_in_seconds: 1,
        },
        Tag::ScriptLimits {
            max_recursion_depth: 20,
            timeout_in_seconds: 2,
        },
        Tag::FileAttributes(swf::FileAttributes::HAS_METADATA),
        Tag::FileAttributes(swf::FileAttributes::IS_ACTION_SCRIPT_3),
        Tag::FrameLabel(swf::FrameLabel {
            label: SwfStr::from_bytes(b"one"),
            is_anchor: false,
        }),
        Tag::FrameLabel(swf::FrameLabel {
            label: SwfStr::from_bytes(b"two"),
            is_anchor: false,
        }),
        // Java carries Protect as a GenericTag (stagProtect);
        // the Rust model types the optional password string.
        Tag::Protect(None),
        Tag::Protect(Some(SwfStr::from_bytes(b"pw"))),
        Tag::ShowFrame,
    ];
    with_parsed(&tags, |parsed| {
        assert_eq!(parsed.len(), tags.len());
        match (&parsed[0], &parsed[1]) {
            (Tag::SetBackgroundColor(first), Tag::SetBackgroundColor(second)) => {
                assert_eq!((first.r, first.g, first.b), (1, 2, 3));
                assert_eq!((second.r, second.g, second.b), (9, 9, 9));
            }
            other => panic!("expected duplicate backgrounds, got {other:?}"),
        }
    });
    let bytes = bytes_of(&tags);
    let mem = roundtrip_bytes(&bytes, &RoundTripOptions::default()).expect("roundtrip");
    assert_eq!(mem.reencoded, bytes);
}

/// `SwfDecoder.readString` (`SwfDecoder.java:266-340`): at
/// version >= 6 strings decode as UTF-8 (1-byte ASCII, 2-byte
/// `é` = C3 A9, 3-byte `€` = E2 82 AC); below that the Java
/// reader uses platform bytes. The Rust `SwfStr` model carries
/// the string bytes version-independently, so both headers
/// preserve the exact bytes and decode as UTF-8.
#[test]
fn swf_utf8_string_bytes_roundtrip_at_v5_and_v10() {
    let label: &[u8] = b"A\xC3\xA9E\xE2\x82\xAC";
    for version in [5u8, 10] {
        let mut header = test_header(Compression::None);
        header.version = version;
        let tags = [
            Tag::FrameLabel(swf::FrameLabel {
                label: SwfStr::from_bytes(label),
                is_anchor: false,
            }),
            Tag::ShowFrame,
        ];
        let bytes = encode(&header, &tags).expect("encode");
        let buf = flex_swf::limits::decompress_swf_checked(&bytes).expect("decompress");
        let movie = swf::parse_swf(&buf).expect("parse");
        match &movie.tags[0] {
            Tag::FrameLabel(parsed) => {
                assert_eq!(parsed.label.to_string_lossy(swf::UTF_8), "AéE€");
            }
            other => panic!("expected FrameLabel, got {other:?}"),
        }
        let mem = roundtrip_bytes(&bytes, &RoundTripOptions::default()).expect("roundtrip");
        assert_eq!(mem.reencoded, bytes, "v{version} string bytes identical");
    }
}

/// The Java byte[] decoder reports EOF as a `-1` sentinel from
/// some reads and throws `SwfFormatException` from `readFully`
/// (`SwfDecoder.java:84-100,122-171`). The Rust pipeline instead
/// fails the whole parse with an error at every truncation point
/// (header, tag header, payload) — never a partial tag stream.
#[test]
fn truncated_swf_is_an_error_not_a_partial_stream() {
    let bytes = bytes_of(&[
        Tag::FrameLabel(swf::FrameLabel {
            label: SwfStr::from_bytes(b"hello"),
            is_anchor: false,
        }),
        Tag::ShowFrame,
    ]);
    for cut in [5usize, 10, 15, bytes.len() - 1] {
        let trunc = &bytes[..cut];
        assert!(
            roundtrip_bytes(trunc, &RoundTripOptions::default()).is_err(),
            "cut at {cut} must error"
        );
    }
    // The untruncated stream parses (control).
    assert!(roundtrip_bytes(&bytes, &RoundTripOptions::default()).is_ok());
}
