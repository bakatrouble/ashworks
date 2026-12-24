// SPDX-License-Identifier: LGPL-3.0-or-later
//! Media conversion (Java `convertMedia` /
//! `convertSoundMedia` / `writeLinkage` /
//! `convertSoundUsage`,
//! `XFLConverter.java:2288-2773,2779-2877`).
//!
//! Deviations (documented): Speex sound
//! decode is unported (Java `getDecoder`
//! returns null for Speex too) — WAV export
//! then carries the header with empty PCM and
//! no `soundDataHRef` dat file; FLV movie
//! export (`MovieExporter`) is unported, so
//! video items take the zero-length special
//! path; the BitmapData-subclass linkage
//! check (`AbcIndexing.isInstanceOf`,
//! indexing) is not consulted for bitmaps.

use ash_xfl::{MediaItem, MediaKind, RawAttrs};

use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_swf::types::fill_style::FillStyle;
use ffdec_swf::types::sound_info::SoundInfo;

use super::context::Converter;
use super::image_data::{ConvertedImage, convert_image};
use super::media_sound::{first_mp3_frame_bitrate, sound_format_bits};

pub use super::media_sound::{
    RATE_MAP, SoundMediaSource, convert_sound_media, define_sound_source,
};
use ffdec_swf::numconv::count_f64_i64;
use ffdec_swf::swf::Swf;
use ffdec_swf::types::shaperecords::shape_record::ShapeRecord;
use ffdec_swf::types::sound_envelope::SoundEnvelope;

fn jpeg_tables(swf: &Swf) -> Vec<u8> {
    swf.tags
        .iter()
        .find_map(|tag| match tag {
            ResolvedTag::JpegTables(t) => Some(t.jpeg_data.get_range_data()),
            _ => None,
        })
        .unwrap_or_default()
}

/// Whether any top-level shape uses this
/// bitmap with a smoothed fill (Java
/// `convertMedia` allowSmoothing scan,
/// `XFLConverter.java:2518-2548`).
#[must_use]
pub fn bitmap_allow_smoothing(swf: &Swf, bitmap_id: i32) -> bool {
    for tag in &swf.tags {
        let shapes = match tag {
            ResolvedTag::DefineShape(t) => Some(&t.shapes),
            ResolvedTag::DefineShape2(t) => Some(&t.shapes),
            ResolvedTag::DefineShape3(t) => Some(&t.shapes),
            ResolvedTag::DefineShape4(t) => Some(&t.shapes),
            _ => None,
        };
        let Some(shapes) = shapes else { continue };
        let mut fills: Vec<&FillStyle> = shapes.fill_styles.fill_styles.iter().collect();
        for record in &shapes.shape_records {
            if let ShapeRecord::StyleChange(scr) = record
                && scr.state_new_styles
                && let Some(new_fills) = &scr.fill_styles
            {
                fills.extend(new_fills.fill_styles.iter());
            }
        }
        for fill in fills {
            if fill.bitmap_id == bitmap_id {
                return matches!(
                    fill.fill_style_type,
                    FillStyle::REPEATING_BITMAP | FillStyle::CLIPPED_BITMAP
                );
            }
        }
    }
    false
}

/// Convert one bitmap character into a media
/// item plus its files (Java `convertMedia`
/// ImageTag branch).
pub fn convert_bitmap_media(
    converter: &mut Converter<'_>,
    character_id: i32,
    timestamp: i64,
) -> Option<MediaItem> {
    let tag = converter.swf.get_character(character_id)?.clone();
    if !super::character::is_image(&tag) {
        return None;
    }
    let tables = jpeg_tables(converter.swf);
    let image: ConvertedImage = convert_image(&tag, &tables)?;
    let allow_smoothing = bitmap_allow_smoothing(converter.swf, character_id);
    let symbol_file = format!(
        "{}{}",
        converter.symbol_name(character_id, "Bitmap"),
        image.extension
    );
    converter
        .files
        .push((symbol_file.clone(), image.bytes.clone()));
    let mut raw_attrs = RawAttrs::new();
    raw_attrs.insert("itemID".to_string(), converter.next_item_id());
    raw_attrs.insert("sourceLastImported".to_string(), timestamp.to_string());
    raw_attrs.insert(
        "externalFileSize".to_string(),
        image.bytes.len().to_string(),
    );
    if let Some(url) = converter.import_urls.get(&character_id).cloned() {
        raw_attrs.insert("linkageImportForRS".to_string(), "true".to_string());
        raw_attrs.insert("linkageURL".to_string(), url);
    }
    if allow_smoothing {
        raw_attrs.insert("allowSmoothing".to_string(), "true".to_string());
    }
    match image.extension {
        ".png" | ".gif" => {
            if !image.original_jpeg {
                raw_attrs.insert("useImportedJPEGData".to_string(), "false".to_string());
                raw_attrs.insert("compressionType".to_string(), "lossless".to_string());
            }
            raw_attrs.insert(
                "originalCompressionType".to_string(),
                "lossless".to_string(),
            );
        }
        _ => {
            raw_attrs.insert("isJPEG".to_string(), "true".to_string());
        }
    }
    // BitmapData-subclass linkage check needs
    // AbcIndexing (indexing) — skipped,
    // documented at module level.
    if converter.variables.contains_key(&character_id) {
        let variable = converter
            .variables
            .get(&character_id)
            .cloned()
            .unwrap_or_default();
        raw_attrs.insert("linkageIdentifier".to_string(), variable);
        if !converter.import_urls.contains_key(&character_id) {
            if !converter.exported_first_frame.contains(&character_id) {
                raw_attrs.insert("linkageExportInFirstFrame".to_string(), "false".to_string());
            }
            raw_attrs.insert("linkageExportForAS".to_string(), "true".to_string());
        }
    }
    raw_attrs.insert("quality".to_string(), "50".to_string());
    let dat_name = converter.dat_file_name(timestamp);
    raw_attrs.insert("bitmapDataHRef".to_string(), dat_name.clone());
    raw_attrs.insert("frameRight".to_string(), (image.width * 20).to_string());
    raw_attrs.insert("frameBottom".to_string(), (image.height * 20).to_string());
    let rgba = decode_image_rgba(&image);
    let dat = super::bin_data::generate_image_bin_data(
        &image.bytes,
        image.extension == ".jpg",
        image.width,
        image.height,
        rgba.as_deref(),
    );
    converter.dat_files.push((dat_name, dat));
    Some(MediaItem {
        kind: MediaKind::Bitmap,
        name: Some(symbol_file.clone()),
        href: Some(symbol_file),
        compression_type: raw_attrs.get("compressionType").cloned(),
        quality: Some(50.0),
        raw_attrs,
    })
}

fn decode_image_rgba(image: &ConvertedImage) -> Option<Vec<u8>> {
    if image.extension == ".jpg" {
        return None;
    }
    let img = image::load_from_memory(&image.bytes).ok()?;
    Some(img.to_rgba8().into_raw())
}

/// Video source name/type (Java
/// `convertMedia` DefineVideoStreamTag arm +
/// `getVideoName`).
pub fn convert_video_media(
    converter: &mut Converter<'_>,
    character_id: i32,
    timestamp: i64,
) -> Option<MediaItem> {
    let tag = converter.swf.get_character(character_id)?;
    let ResolvedTag::DefineVideoStream(video) = tag else {
        return None;
    };
    let video_type = match video.codec_id {
        2 => "h263 media",
        3 => "screen share media",
        4 => "vp6 media",
        5 => "vp6 alpha media",
        _ => "no media",
    };
    let symbol_file = converter.video_name(character_id);
    // FLV export (MovieExporter) is unported:
    // video items take Java's zero-length
    // special path (documented deviation).
    let dat_name = converter.dat_file_name(timestamp);
    let mut raw_attrs = RawAttrs::new();
    raw_attrs.insert(
        "sourceExternalFilepath".to_string(),
        format!("./LIBRARY/{symbol_file}"),
    );
    raw_attrs.insert("sourceLastImported".to_string(), timestamp.to_string());
    raw_attrs.insert("videoDataHRef".to_string(), dat_name.clone());
    raw_attrs.insert("channels".to_string(), "0".to_string());
    raw_attrs.insert("isSpecial".to_string(), "true".to_string());
    for (name, value) in converter.linkage_attrs(character_id) {
        raw_attrs.entry(name).or_insert(value);
    }
    let _ = video_type;
    converter
        .dat_files
        .push((dat_name, super::bin_data::generate_empty_movie_bin_data()));
    Some(MediaItem {
        kind: MediaKind::Unknown("DOMVideoItem".to_string()),
        name: Some(symbol_file.clone()),
        href: None,
        compression_type: None,
        quality: None,
        raw_attrs,
    })
}

/// Sound usage attributes for a frame
/// (Java `convertSoundUsage`,
/// `XFLConverter.java:2779-2876`): returns
/// (attrs, envelope points).
pub fn sound_usage_attrs(
    converter: &mut Converter<'_>,
    sound_id: i32,
    info: &SoundInfo,
) -> (RawAttrs, Vec<ash_xfl::SoundEnvelopePoint>) {
    let mut attrs = RawAttrs::new();
    // Java uses `sound.getExportFormat()` here
    // (`XFLConverter.java:2780`): seeked/high-bitrate
    // MP3 placements reference the WAV file, not MP3.
    let export_format = converter
        .swf
        .get_character(sound_id)
        .and_then(define_sound_source)
        .map_or("wav", |src| sound_format_bits(&src).0);
    let sound_name = format!(
        "{}.{}",
        converter.symbol_name(sound_id, "Sound"),
        export_format
    );
    attrs.insert("soundName".to_string(), sound_name);
    if info.has_in_point {
        attrs.insert("inPoint44".to_string(), info.in_point.to_string());
    }
    if info.has_out_point {
        attrs.insert("outPoint44".to_string(), info.out_point.to_string());
    }
    if info.has_loops {
        if info.loop_count == 32767 {
            attrs.insert("soundLoopMode".to_string(), "loop".to_string());
        }
        attrs.insert("soundLoop".to_string(), info.loop_count.to_string());
    }
    if info.sync_stop {
        attrs.insert("soundSync".to_string(), "stop".to_string());
    } else if info.sync_no_multiple {
        attrs.insert("soundSync".to_string(), "start".to_string());
    }
    let mut envelope = Vec::new();
    if info.has_envelope {
        let sample_count = converter
            .swf
            .get_character(sound_id)
            .and_then(define_sound_source)
            .map_or(0, |src| src.sample_count);
        let rate_code = converter
            .swf
            .get_character(sound_id)
            .and_then(define_sound_source)
            .map_or(3, |src| src.rate_code);
        let sound_length44 = match rate_code {
            0 => 8 * sample_count,
            1 => 4 * sample_count,
            2 => 2 * sample_count,
            _ => sample_count,
        };
        let effect = sound_effect(&info.envelope_records, sound_length44);
        attrs.insert("soundEffect".to_string(), effect);
        for record in &info.envelope_records {
            envelope.push(point(record.pos44, record.left_level, record.right_level));
        }
    } else {
        envelope.push(ash_xfl::SoundEnvelopePoint {
            mark44: None,
            level0: Some(32768.0),
            level1: Some(32768.0),
            raw_attrs: RawAttrs::new(),
        });
    }
    (attrs, envelope)
}

fn point(pos44: i64, level0: i32, level1: i32) -> ash_xfl::SoundEnvelopePoint {
    ash_xfl::SoundEnvelopePoint {
        mark44: Some(count_f64_i64(pos44)),
        level0: Some(f64::from(level0)),
        level1: Some(f64::from(level1)),
        raw_attrs: RawAttrs::new(),
    }
}

fn sound_effect(records: &[SoundEnvelope], sound_length44: i64) -> String {
    let matches_one = |l0: i32, p0: i64, l1: i32| -> bool {
        records.len() == 1
            && records[0].left_level == l0
            && records[0].pos44 == p0
            && records[0].right_level == l1
    };
    let matches_two = |a: (i32, i64, i32), b: (i32, i64, i32)| -> bool {
        records.len() == 2
            && records[0].left_level == a.0
            && records[0].pos44 == a.1
            && records[0].right_level == a.2
            && records[1].left_level == b.0
            && records[1].pos44 == b.1
            && records[1].right_level == b.2
    };
    if matches_one(32768, 0, 0) {
        "left channel".to_string()
    } else if matches_one(0, 0, 32768) {
        "right channel".to_string()
    } else if matches_two((32768, 0, 0), (0, sound_length44, 32768)) {
        "fade left to right".to_string()
    } else if matches_two((0, 0, 32768), (32768, sound_length44, 0)) {
        "fade right to left".to_string()
    } else if matches_two((0, 0, 0), (32768, sound_length44 / 4, 0)) {
        "fade in".to_string()
    } else if matches_two(
        (32768, sound_length44 * 3 / 4, 32768),
        (0, sound_length44, 0),
    ) {
        "fade out".to_string()
    } else {
        "custom".to_string()
    }
}

/// First MP3 frame bitrate (re-export for the
/// publish-settings stream fields).
#[must_use]
pub fn first_mp3_frame_bitrate_pub(data: &[u8]) -> Option<i32> {
    first_mp3_frame_bitrate(data)
}

/// First non-empty sound-stream head fields
/// (Java `getFirstNonEmptySoundStreamHead`,
/// `XFLConverter.java:5942-5980`): format,
/// rate code, stereo, first block data.
#[must_use]
pub fn stream_sound_fields(tags: &[ResolvedTag]) -> Option<(i32, i32, bool, Vec<u8>)> {
    for (index, tag) in tags.iter().enumerate() {
        let head = match tag {
            ResolvedTag::SoundStreamHead(h) => Some((
                h.fields.stream_sound_compression,
                h.fields.stream_sound_rate,
                h.fields.stream_sound_type,
            )),
            ResolvedTag::SoundStreamHead2(h) => Some((
                h.fields.stream_sound_compression,
                h.fields.stream_sound_rate,
                h.fields.stream_sound_type,
            )),
            _ => None,
        };
        if let Some((format, rate, stereo)) = head {
            for next in &tags[index + 1..] {
                if let ResolvedTag::SoundStreamBlock(block) = next {
                    let data = block.stream_sound_data.get_range_data();
                    if !data.is_empty() {
                        return Some((format, rate, stereo, data));
                    }
                }
            }
        }
    }
    None
}
