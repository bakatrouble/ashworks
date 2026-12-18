// SPDX-License-Identifier: LGPL-3.0-or-later
//! SoundFormat registry + SoundTag export
//! accessors (FLEX-218 tags2 slice 10; Java
//! `SoundFormat.java:39-209`,
//! `SoundStreamHeadTag.getExportFormat/getSoundFormat`
//! SoundStreamHeadTag.java:156-177,254-257,
//! `DefineSoundTag` accessors :141-254).

use std::sync::Arc;

use ffdec_lib::flash::exporters::sound_exporter::SoundExportFormat;
use ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange;
use ffdec_lib::flash::tags::define_sound_tag::DefineSoundTag;
use ffdec_lib::flash::tags::sound_stream_head_tag::SoundStreamHeadTag;
use ffdec_lib::flash::types::sound::sound_format::{SoundFormat, format};

#[test]
fn sound_format_registry() {
    let default = SoundFormat::new();
    assert!(default.sample16bit);
    assert_eq!(default.format_id, 0);

    // Nellymoser rate forcing in the ctors.
    assert_eq!(
        SoundFormat::with_params(format::NELLYMOSER16KHZ, 44100, false).sampling_rate,
        16000
    );
    assert_eq!(
        SoundFormat::with_params(format::NELLYMOSER8KHZ, 44100, false).sampling_rate,
        8000
    );
    assert_eq!(
        SoundFormat::with_params(format::NELLYMOSER, 44100, true).sampling_rate,
        22050
    );
    assert_eq!(
        SoundFormat::with_params(format::MP3, 22050, true).sampling_rate,
        22050
    );

    let mp3 = SoundFormat::with_params(format::MP3, 44100, true);
    assert_eq!(mp3.get_format_name(), Some("MP3"));
    assert_eq!(mp3.get_native_export_format(), SoundExportFormat::Mp3);
    assert_eq!(
        SoundFormat::with_params(format::UNCOMPRESSED_LITTLE_ENDIAN, 44100, false)
            .get_native_export_format(),
        SoundExportFormat::Wav
    );
    assert_eq!(
        SoundFormat::with_params(format::ADPCM, 44100, false).get_native_export_format(),
        SoundExportFormat::Flv
    );
    assert_eq!(
        SoundFormat::with_params(99, 44100, false).get_format_name(),
        None
    );

    // Decoded-16bit rule (SoundFormat.java:135-138).
    assert!(
        !SoundFormat::with_params_16bit(format::UNCOMPRESSED_LITTLE_ENDIAN, 44100, false, false)
            .is_decoded_16bit()
    );
    assert!(SoundFormat::with_params_16bit(format::MP3, 44100, false, false).is_decoded_16bit());
}

fn head_tag(latency_seek: i16) -> SoundStreamHeadTag {
    let mut tag = SoundStreamHeadTag::new();
    tag.fields.stream_sound_compression = format::MP3;
    tag.fields.stream_sound_rate = 3;
    tag.fields.stream_sound_size = true;
    tag.fields.stream_sound_type = false;
    tag.fields.stream_sound_sample_count = 44100;
    tag.fields.latency_seek = i32::from(latency_seek);
    tag
}

#[test]
fn sound_stream_head_export_accessors() {
    let tag = head_tag(-5);
    let format = tag.get_sound_format();
    assert_eq!(format.format_id, format::MP3);
    assert_eq!(format.sampling_rate, 44100);
    assert!(format.sample16bit);
    assert!(!format.stereo);
    // Negative latency + deferred probe -> MP3.
    assert_eq!(tag.get_export_format(), SoundExportFormat::Mp3);
    assert_eq!(tag.get_initial_latency(), -5);
    assert_eq!(tag.get_fla_export_name(), "sound-1");
    assert!(tag.import_supported());

    // Positive latency flips MP3 export to WAV.
    let tag = head_tag(3);
    assert_eq!(tag.get_export_format(), SoundExportFormat::Wav);
}

#[test]
fn define_sound_export_accessors() {
    let mut tag = DefineSoundTag::new();
    tag.sound_id = 7;
    tag.sound_format = format::MP3;
    tag.sound_rate = 3;
    tag.sound_size = true;
    tag.sound_type = true;
    tag.sound_data = ByteArrayRange::new(Arc::from(vec![0x05, 0x00, 0xaa, 0xbb]));

    assert_eq!(tag.get_initial_latency(), 5);
    assert_eq!(tag.get_export_format(), SoundExportFormat::Wav);
    let format = tag.get_sound_format();
    assert_eq!(format.sampling_rate, 44100);
    assert!(format.stereo);

    // MP3 raw data strips the 2-byte seek header.
    let raw = tag.get_raw_sound_data();
    assert_eq!(raw.len(), 1);
    assert_eq!(raw[0].get_range_data(), vec![0xaa, 0xbb]);

    assert_eq!(tag.get_fla_export_name(), "sound7");
    tag.class_names = vec!["com.example.Snd".to_string()];
    assert_eq!(tag.get_fla_export_name(), "sound_com.example.Snd");
    assert!(tag.import_supported());

    // Non-MP3: zero latency, raw data verbatim.
    tag.sound_format = format::ADPCM;
    assert_eq!(tag.get_initial_latency(), 0);
    assert_eq!(tag.get_export_format(), SoundExportFormat::Wav);
    assert_eq!(
        tag.get_raw_sound_data()[0].get_range_data(),
        vec![0x05, 0x00, 0xaa, 0xbb]
    );
}
