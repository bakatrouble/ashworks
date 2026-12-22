// SPDX-License-Identifier: LGPL-3.0-or-later
//! Timeline sound placement round-trip: SWF
//! `DefineSound` + `StartSound`
//! (event/start sync with envelope, Java
//! `convertSoundUsage` XFLConverter.java:2779-2876) ->
//! XFL package (sound media file + frame
//! `soundName`/`soundSync` attrs + `<SoundEnvelope>`)
//! -> repo compiler XFL entry (`open_package` +
//! `lower_document`) -> assembled SWF carrying the
//! `DefineSound` char + `StartSound` placement.

use ash_driver::adapters::xfl::lower_document;
use ash_driver::adapters::xfl::open_package;
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
use ffdec_lib::flash::xfl::FlaVersion;
use ffdec_lib::flash::xfl::XflExportSettings;
use ffdec_lib::flash::xfl::export::export_package_with;

fn fixture_swf() -> Result<Vec<u8>, swf::error::Error> {
    // 2205 mono 16-bit samples at 22050 Hz (0.1 s).
    let data: Vec<u8> = (0..2205u32)
        .flat_map(|i| ((i % 32) as i16 * 500).to_le_bytes())
        .collect();
    let header = swf::Header {
        compression: swf::Compression::None,
        version: 10,
        stage_size: swf::Rectangle {
            x_min: swf::Twips::new(0),
            x_max: swf::Twips::new(11000),
            y_min: swf::Twips::new(0),
            y_max: swf::Twips::new(8000),
        },
        frame_rate: swf::Fixed8::from_f32(24.0),
        num_frames: 2,
    };
    let tags = vec![
        swf::Tag::FileAttributes(swf::FileAttributes::IS_ACTION_SCRIPT_3),
        swf::Tag::DefineSound(swf::Sound {
            id: 7,
            format: swf::SoundFormat {
                compression: swf::AudioCompression::Uncompressed,
                sample_rate: 22050,
                is_stereo: false,
                is_16_bit: true,
            },
            num_samples: 2205,
            data: &data,
        }),
        swf::Tag::StartSound(swf::StartSound {
            id: 7,
            sound_info: Box::new(swf::SoundInfo {
                event: swf::SoundEvent::Start,
                in_sample: None,
                out_sample: None,
                num_loops: 1,
                envelope: Some(vec![
                    swf::SoundEnvelopePoint {
                        sample: 0,
                        left_volume: 1.0,
                        right_volume: 1.0,
                    },
                    swf::SoundEnvelopePoint {
                        sample: 1102,
                        left_volume: 0.5,
                        right_volume: 0.5,
                    },
                ]),
            }),
        }),
        swf::Tag::ShowFrame,
        swf::Tag::ShowFrame,
    ];
    let mut out = Vec::new();
    swf::write_swf(&header, &tags, &mut out)?;
    Ok(out)
}

fn attr_value(xml: &str, name: &str) -> Option<String> {
    let start = xml.find(&format!("{name}=\""))? + name.len() + 2;
    let rest = &xml[start..];
    Some(rest[..rest.find('"')?].to_string())
}

#[test]
fn timeline_sound_placement_round_trips() {
    let bytes = fixture_swf().expect("fixture swf");
    let orig = Swf::from_bytes(&bytes).expect("fixture parses");

    let dir = std::env::temp_dir().join(format!("ffdec-xfl-sound-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let export = export_package_with(
        &orig,
        &dir,
        XflExportSettings::default(),
        FlaVersion::Cs6,
        "SoundFixture",
    )
    .expect("XFL export succeeds");
    assert!(
        export
            .document
            .media
            .iter()
            .any(|m| m.kind == ash_xfl::MediaKind::Sound),
        "sound media item exported"
    );

    // Package carriage: media file + placement attrs + envelope.
    let xml = std::fs::read_to_string(dir.join("DOMDocument.xml")).expect("document xml");
    let sound_name = attr_value(&xml, "soundName").expect("frame carries soundName");
    assert!(
        dir.join("LIBRARY").join(&sound_name).exists(),
        "sound media file present for {sound_name}"
    );
    assert_eq!(attr_value(&xml, "soundSync").as_deref(), Some("start"));
    assert!(xml.contains("<SoundEnvelope>"), "envelope element emitted");
    assert!(xml.contains("mark44="), "envelope points emitted");

    // Recompile through the repo compiler XFL entry.
    let (package, document, symbols) = open_package(&dir).expect("package opens");
    let (tags, classes) = lower_document(
        &document,
        &symbols,
        &package,
        &ash_resolve::abc_emit::EmitOptions::default(),
        None,
    )
    .expect("sound placement lowers");
    assert!(classes.is_empty(), "no frame scripts in fixture");

    let header = swf::Header {
        compression: swf::Compression::None,
        version: u8::try_from(orig.version).unwrap_or(10),
        stage_size: swf::Rectangle {
            x_min: swf::Twips::new(orig.display_rect.x_min),
            x_max: swf::Twips::new(orig.display_rect.x_max),
            y_min: swf::Twips::new(orig.display_rect.y_min),
            y_max: swf::Twips::new(orig.display_rect.y_max),
        },
        frame_rate: swf::Fixed8::from_f32(orig.frame_rate),
        num_frames: u16::try_from(orig.frame_count).unwrap_or(1),
    };
    let mut out = Vec::new();
    swf::write_swf(&header, &tags, &mut out).expect("assemble swf");
    let re = Swf::from_bytes(&out).expect("recompiled parses");

    let sound_ids: Vec<i32> = re
        .character_ids()
        .iter()
        .copied()
        .filter(|id| matches!(re.get_character(*id), Some(ResolvedTag::DefineSound(_))))
        .collect();
    assert_eq!(sound_ids.len(), 1, "recompiled carries one DefineSound");
    assert!(
        re.tags.iter().any(|t| matches!(
            t,
            ResolvedTag::StartSound(s) if s.sound_id == sound_ids[0]
        )),
        "recompiled carries the StartSound placement"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
