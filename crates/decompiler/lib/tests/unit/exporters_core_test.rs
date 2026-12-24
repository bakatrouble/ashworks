// SPDX-License-Identifier: LGPL-3.0-or-later
//! Exporter core tests: file-name sanitization, binary
//! data, symbol class CSV, sound (extension routing, MP3
//! passthrough, PCM WAV, FLV wrap), plain text.
//! Relocated from inline `#[cfg(test)]` modules to keep
//! files under the layout limit — assertions unchanged.

mod exported_file_tests {
    use ffdec_swf::exporters::exported_file::{character_export_file_name, make_file_name};

    #[test]
    fn make_file_name_encodes_invalid_chars() {
        // Java: <32 plus \ /: * ? " < > | become %XX (Helper.java:989).
        assert_eq!(make_file_name("a/b:c"), "a%2Fb%3Ac");
        assert_eq!(make_file_name("a\tb"), "a%09b");
        assert_eq!(make_file_name("ok name.png"), "ok name.png");
    }

    #[test]
    fn make_file_name_trailing_and_empty() {
        assert_eq!(make_file_name("name "), "name%20");
        assert_eq!(make_file_name("name."), "name%2E");
        assert_eq!(make_file_name(""), "unnamed");
        assert_eq!(make_file_name("CON"), "_CON");
    }

    #[test]
    fn export_stem_from_id_export_and_class() {
        assert_eq!(character_export_file_name(5, None, &[]), "5");
        assert_eq!(character_export_file_name(5, Some("hero"), &[]), "5_hero");
        assert_eq!(
            character_export_file_name(5, None, &["com.example.Hero".into()]),
            "5_com.example.Hero"
        );
        // Two class names: no class suffix (Java size() == 1 gate).
        assert_eq!(
            character_export_file_name(5, None, &["a.A".into(), "b.B".into()]),
            "5"
        );
    }
}

mod binary_data_exporter_tests {
    use ffdec_swf::exporters::binary_data_exporter::export_binary_data;
    use ffdec_swf::numconv::byte_array_range::ByteArrayRange;
    use ffdec_swf::tags::define_binary_data_tag::DefineBinaryDataTag;

    fn tag(id: i32, bytes: &[u8]) -> DefineBinaryDataTag {
        let mut t = DefineBinaryDataTag::new();
        t.character_id = id;
        t.binary_data = ByteArrayRange::new(bytes.into());
        t
    }

    #[test]
    fn plain_payload_uses_bin_extension() {
        let t = tag(7, b"\x01\x02\x03");
        let out = export_binary_data(&[&t], false);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].file_name, "7.bin");
        assert_eq!(out[0].data, vec![1, 2, 3]);
    }

    #[test]
    fn swf_payload_uses_swf_extension() {
        let t = tag(9, b"FWS\x09rest");
        let out = export_binary_data(&[&t], false);
        assert_eq!(out[0].file_name, "9.swf");
    }

    #[test]
    fn class_names_only_replaces_main_file() {
        let mut t = tag(3, b"data");
        t.class_names = vec!["com.example.Alpha".into(), "com.example.Beta".into()];
        let out = export_binary_data(&[&t], true);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].file_name, "com.example.Alpha.bin");
        assert_eq!(out[1].file_name, "com.example.Beta.bin");
        // Without the flag the single-class suffix rule applies
        // only at exactly one class name (here: none, id only).
        let out = export_binary_data(&[&t], false);
        assert_eq!(out[0].file_name, "3.bin");
    }
}

mod symbol_class_exporter_tests {
    use ffdec_swf::exporters::symbol_class_exporter::{
        SYMBOL_CLASS_EXPORT_FILENAME, SymbolClassSource, export_symbol_class_csv,
    };
    use ffdec_swf::tags::export_assets_tag::ExportAssetsTag;
    use ffdec_swf::tags::symbol_class_tag::SymbolClassTag;

    #[test]
    fn empty_sources_write_nothing() {
        assert!(export_symbol_class_csv(&[]).is_none());
    }

    #[test]
    fn lines_follow_tag_order_and_escape_quotes() {
        let mut ea = ExportAssetsTag::new();
        ea.tags = vec![3];
        ea.names = vec!["hero".into()];
        let mut sc = SymbolClassTag::new();
        sc.tags = vec![9];
        sc.names = vec!["com.example.\"Odd\"".into()];
        let out = export_symbol_class_csv(&[
            SymbolClassSource::ExportAssets(&ea),
            SymbolClassSource::SymbolClass(&sc),
        ])
        .expect("csv");
        assert_eq!(out.file_name, SYMBOL_CLASS_EXPORT_FILENAME);
        let text = String::from_utf8(out.data).expect("utf8");
        assert!(text.starts_with("3;\"hero\"\n"), "got {text:?}");
        assert!(text.contains("9;\""), "got {text:?}");
    }
}

mod sound_exporter_tests {
    use ffdec_swf::exporters::modes::sound_export_mode::SoundExportMode;
    use ffdec_swf::exporters::sound_exporter::{
        SoundExportFormat, export_extension, export_sound, native_export_format, sound_rate_hz,
    };
    use ffdec_swf::numconv::byte_array_range::ByteArrayRange;
    use ffdec_swf::tags::define_sound_tag::DefineSoundTag;

    fn tag(format: i32, bytes: &[u8]) -> DefineSoundTag {
        let mut t = DefineSoundTag::new();
        t.sound_format = format;
        t.sound_data = ByteArrayRange::new(bytes.into());
        t
    }

    #[test]
    fn native_format_mapping() {
        assert_eq!(native_export_format(0), SoundExportFormat::Wav);
        assert_eq!(native_export_format(2), SoundExportFormat::Mp3);
        assert_eq!(native_export_format(1), SoundExportFormat::Flv);
        assert_eq!(native_export_format(99), SoundExportFormat::Flv);
        assert_eq!(sound_rate_hz(3), 44100);
    }

    #[test]
    fn extensions_follow_mode() {
        assert_eq!(export_extension(2, SoundExportMode::Mp3Wav), "mp3");
        assert_eq!(export_extension(2, SoundExportMode::Wav), "wav");
        assert_eq!(export_extension(1, SoundExportMode::Flv), "flv");
        assert_eq!(export_extension(0, SoundExportMode::Flv), "flv");
        assert_eq!(export_extension(0, SoundExportMode::Wav), "wav");
    }

    #[test]
    fn mp3_passthrough_strips_seek_prefix() {
        // Java getRawSoundData drops the 2-byte
        // seek header (DefineSoundTag.java:181-183).
        let t = tag(2, b"\x00\x00mp3bytes");
        assert_eq!(
            export_sound(&t, SoundExportMode::Mp3Wav).expect("mp3"),
            b"mp3bytes"
        );
    }

    #[test]
    fn pcm_wav_header_shape() {
        let mut t = tag(3, &[1, 2, 3, 4]);
        t.sound_rate = 3;
        t.sound_size = true;
        let wav = export_sound(&t, SoundExportMode::Wav).expect("wav");
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        // 44100 Hz at byte 24, 16-bit at 34, data payload at 44.
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 44100);
        assert_eq!(u16::from_le_bytes(wav[34..36].try_into().unwrap()), 16);
        assert_eq!(&wav[44..], &[1, 2, 3, 4]);
    }

    #[test]
    fn adpcm_to_wav_decodes_and_flv_wraps() {
        let t = tag(1, b"\x00");
        // FLV mode wraps it instead (native FLV + hasFlv).
        let flv = export_sound(&t, SoundExportMode::Mp3WavFlv).expect("flv");
        assert_eq!(&flv[0..3], b"FLV");
        // Truncated ADPCM decodes to header-only WAV
        // (Java keeps the samples decoded so far);
        // real payloads are pinned in
        // sound_decode_test.
        let wav = export_sound(&t, SoundExportMode::Wav).expect("wav");
        assert_eq!(wav.len(), 44);
    }
}

mod text_exporter_tests {
    use ffdec_swf::exporters::modes::text_export_mode::TextExportMode;
    use ffdec_swf::exporters::text_exporter::{StaticText, export_texts, get_texts, record_text};
    use ffdec_swf::tags::define_text_tag::DefineTextTag;
    use ffdec_swf::types::glyph_entry::GlyphEntry;
    use ffdec_swf::types::text_record::TextRecord;

    fn record(font: bool, font_id: i32, glyphs: &[i32]) -> TextRecord {
        TextRecord {
            style_flags_has_font: font,
            font_id,
            glyph_entries: glyphs
                .iter()
                .map(|&g| GlyphEntry {
                    glyph_index: g,
                    glyph_advance: 0,
                })
                .collect(),
            ..TextRecord::default()
        }
    }

    #[test]
    fn record_text_maps_through_code_table() {
        let r = record(true, 1, &[0, 1, 2]);
        assert_eq!(record_text(&r, &[72, 105, 33]), "Hi!");
    }

    #[test]
    fn font_persists_across_records_and_missing_font_reports() {
        let records = vec![record(true, 1, &[0]), record(false, 1, &[1])];
        let texts = get_texts(
            &records,
            |id| {
                if id == 1 { Some(vec![65, 66]) } else { None }
            },
        );
        assert_eq!(texts, vec!["A".to_string(), "B".to_string()]);

        let texts = get_texts(&[record(true, 42, &[0])], |_| None);
        assert_eq!(texts, vec!["Font with id=42 was not found.".to_string()]);
    }

    #[test]
    fn plain_single_file_layout() {
        let mut t = DefineTextTag::new();
        t.character_id = 4;
        t.text_records = vec![record(true, 1, &[0, 1])];
        let out = export_texts(
            &[("4".to_string(), StaticText::DefineText(&t))],
            TextExportMode::Plain,
            true,
            "---",
            "===",
            |_| Some(vec![72, 105]),
        )
        .expect("plain");
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].file_name, "textsplain.txt");
        assert_eq!(
            String::from_utf8(out[0].data.clone()).expect("utf8"),
            "ID: 4\nHi\n===\n"
        );
    }

    #[test]
    fn formatted_mode_is_named_unported() {
        let err = export_texts(&[], TextExportMode::Formatted, false, "", "", |_| None);
        assert!(err.is_err());
    }
}
