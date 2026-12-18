// SPDX-License-Identifier: LGPL-3.0-or-later
//! `assets.swf` synthesis (port of the tail of
//! `exportEmbeddedAssets`,
//! `AS3ScriptExporter.java:682-761`): sprite and
//! non-MP3 sound characters referenced by
//! `[Embed(source=".../assets.swf",
//! symbol="symbolN")]` headers ride in a
//! synthesized SWF holding their transitive
//! needed characters, an `ExportAssets` index
//! (`symbol<id>` per character), one `ShowFrame`
//! and `End`.
//!
//! Faithful-port notes:
//! - Companion tags per character come from the
//!   Java `SWF.parseCharacters` walk
//!   (SWF.java:1755): depth-first, first
//!   character definition registers the id,
//!   later non-character `CharacterIdTag`s attach
//!   to it. `PlaceObjectTypeTag` and `RemoveTag`
//!   companions are skipped at write time
//!   (AS3ScriptExporter.java:732-738) because
//!   placements already live inside the written
//!   sprite tags.
//! - A needed `DefineBits` converts to a
//!   standalone `DefineBitsJPEG2` whose payload
//!   is `JpegFixer`-fixed JpegTables+data
//!   (AS3ScriptExporter.java:723-733 via
//!   `DefineBitsTag.getOriginalImageData`);
//!   without a `JPEGTables` tag Java gets `null`
//!   and skips the character entirely (no symbol
//!   entry) — preserved here.
//! - Write failures drop the whole file (Java
//!   opens the retry dialog; the port's caller
//!   owns IO and skips, per the `embedded`
//!   module doc).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::helpers::jpeg_fixer::fix_jpeg;
use crate::flash::swf::Swf;
use crate::flash::swf_output_stream::SwfOutputStream;
use crate::flash::tags::define_bits_jpeg2_tag::DefineBitsJpeg2Tag;
use crate::flash::tags::export_assets_tag::ExportAssetsTag;
use crate::flash::tags::needed_characters::get_needed_characters_deep;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::tags::show_frame_tag::ShowFrameTag;

/// Character id + character-tag classification
/// (Java `CharacterTag` vs non-character
/// `CharacterIdTag`; `StartSound2Tag` is *not* a
/// `CharacterIdTag` upstream and stays out).
/// `None` for tags carrying no character id.
fn character_id_and_kind(tag: &ResolvedTag) -> Option<(i32, bool)> {
    Some(match tag {
        // CharacterTag subclasses.
        ResolvedTag::FreeCharacter(t) => (t.character_id, true),
        ResolvedTag::DefineBinaryData(t) => (t.character_id, true),
        ResolvedTag::DefineButton(t) => (t.button_id, true),
        ResolvedTag::DefineButton2(t) => (t.button_id, true),
        ResolvedTag::DefineEditText(t) => (t.character_id, true),
        ResolvedTag::DefineFont(t) => (t.font_id, true),
        ResolvedTag::DefineFont2(t) => (t.font_id, true),
        ResolvedTag::DefineFont3(t) => (t.font_id, true),
        ResolvedTag::DefineFont4(t) => (t.font_id, true),
        ResolvedTag::DefineMorphShape(t) => (t.character_id, true),
        ResolvedTag::DefineMorphShape2(t) => (t.character_id, true),
        ResolvedTag::DefineShape(t) => (t.shape_id, true),
        ResolvedTag::DefineShape2(t) => (t.shape_id, true),
        ResolvedTag::DefineShape3(t) => (t.shape_id, true),
        ResolvedTag::DefineShape4(t) => (t.shape_id, true),
        ResolvedTag::DefineSound(t) => (t.sound_id, true),
        ResolvedTag::DefineSprite(t) => (t.sprite_id, true),
        ResolvedTag::DefineText(t) => (t.character_id, true),
        ResolvedTag::DefineText2(t) => (t.character_id, true),
        ResolvedTag::DefineVideoStream(t) => (t.character_id, true),
        ResolvedTag::DefineBits(t) => (t.character_id, true),
        ResolvedTag::DefineBitsJpeg2(t) => (t.character_id, true),
        ResolvedTag::DefineBitsJpeg3(t) => (t.character_id, true),
        ResolvedTag::DefineBitsJpeg4(t) => (t.character_id, true),
        ResolvedTag::DefineBitsLossless(t) => (t.character_id, true),
        ResolvedTag::DefineBitsLossless2(t) => (t.character_id, true),
        ResolvedTag::DefineCompactedFont(t) => (t.font_id, true),
        ResolvedTag::DefineExternalImage(t) => (t.character_id, true),
        ResolvedTag::DefineExternalImage2(t) => (t.image_id, true),
        ResolvedTag::DefineExternalSound(t) => (t.character_id, true),
        ResolvedTag::DefineSubImage(t) => (t.character_id, true),
        // Non-character CharacterIdTags.
        ResolvedTag::RemoveObject(t) => (t.character_id, false),
        ResolvedTag::VideoFrame(t) => (t.stream_id, false),
        ResolvedTag::DefineFontName(t) => (t.font_id, false),
        ResolvedTag::DefineFontInfo(t) => (t.font_id, false),
        ResolvedTag::DefineFontInfo2(t) => (t.font_id, false),
        ResolvedTag::DefineFontAlignZones(t) => (t.font_id, false),
        ResolvedTag::CsmSettings(t) => (t.text_id, false),
        ResolvedTag::DefineScalingGrid(t) => (t.character_id, false),
        ResolvedTag::DefineButtonCxform(t) => (t.button_id, false),
        ResolvedTag::DefineButtonSound(t) => (t.button_id, false),
        ResolvedTag::DoInitAction(t) => (t.sprite_id, false),
        ResolvedTag::StartSound(t) => (t.sound_id, false),
        ResolvedTag::PlaceObject(t) => (t.character_id, false),
        ResolvedTag::PlaceObject2(t) => (t.character_id, false),
        ResolvedTag::PlaceObject3(t) => (t.character_id, false),
        ResolvedTag::PlaceObject4(t) => (t.character_id, false),
        ResolvedTag::NameCharacter(t) => (t.character_id, false),
        ResolvedTag::DefineTextFormat(t) => (t.text_id, false),
        _ => return None,
    })
}

/// Companion tags by character id (Java
/// `SWF.getCharacterIdTags` over the
/// `parseCharacters` walk, SWF.java:1755):
/// depth-first pre-order (sprite sub-tags right
/// after the sprite), first definition wins,
/// companions attach only after registration.
fn character_id_tags(swf: &Swf) -> HashMap<i32, Vec<&ResolvedTag>> {
    fn collect<'a>(
        tags: &'a [ResolvedTag],
        registered: &mut HashSet<i32>,
        out: &mut HashMap<i32, Vec<&'a ResolvedTag>>,
    ) {
        for tag in tags {
            if let Some((character_id, is_character)) = character_id_and_kind(tag)
                && character_id != -1
            {
                if is_character {
                    if registered.insert(character_id) {
                        out.entry(character_id).or_default();
                    }
                } else if let Some(list) = out.get_mut(&character_id) {
                    list.push(tag);
                }
            }
            if let ResolvedTag::DefineSprite(sprite) = tag {
                collect(&sprite.sub_tags, registered, out);
            }
        }
    }

    let mut registered: HashSet<i32> = HashSet::new();
    let mut out: HashMap<i32, Vec<&ResolvedTag>> = HashMap::new();
    collect(&swf.tags, &mut registered, &mut out);
    out
}

/// Whether a companion tag is written after its
/// character (Java skips `PlaceObjectTypeTag`
/// and `RemoveTag`, AS3ScriptExporter.java:732).
fn companion_written(tag: &ResolvedTag) -> bool {
    !matches!(
        tag,
        ResolvedTag::PlaceObject(_)
            | ResolvedTag::PlaceObject2(_)
            | ResolvedTag::PlaceObject3(_)
            | ResolvedTag::PlaceObject4(_)
            | ResolvedTag::RemoveObject(_)
            | ResolvedTag::RemoveObject2(_)
    )
}

/// Synthesize `assets.swf` bytes for the given
/// sprite / non-MP3 sound asset tags (any other
/// kinds are ignored beyond their dependency
/// closure). `None` on serialization failure.
#[must_use]
pub fn synthesize_assets_swf(swf: &Swf, asset_tags: &[&ResolvedTag]) -> Option<Vec<u8>> {
    let needed = collect_needed_ids(swf, asset_tags);

    // Body stream at its true file offset (the
    // 8-byte header is prepended below), mirroring
    // `Swf::save_to_byte_array` positioning.
    let mut sos = SwfOutputStream::with_absolute_offset(swf.version, "UTF-8", 8);
    write_movie_header(swf, &mut sos)?;
    let (symbol_ids, symbol_names) = write_needed_characters(swf, &needed, &mut sos)?;
    write_trailer(symbol_ids, symbol_names, &mut sos)?;

    let body = sos.finish();
    let mut out = Vec::with_capacity(body.len() + 8);
    out.extend_from_slice(b"FWS");
    out.push(u8::try_from(swf.version).unwrap_or(0));
    let file_size = u32::try_from(body.len() + 8).unwrap_or(u32::MAX);
    out.extend_from_slice(&file_size.to_le_bytes());
    out.extend_from_slice(&body);
    Some(out)
}

/// Needed character ids in write order (Java
/// AS3ScriptExporter.java:715-718): deep closure
/// per asset tag, then the tag's own id appended
/// (LinkedHashSet dedup keeps first position).
fn collect_needed_ids(swf: &Swf, asset_tags: &[&ResolvedTag]) -> Vec<i32> {
    let mut needed: Vec<i32> = Vec::new();
    for asset in asset_tags {
        for id in get_needed_characters_deep(asset, swf) {
            if !needed.contains(&id) {
                needed.push(id);
            }
        }
        if let Some((own_id, _)) = character_id_and_kind(asset)
            && !needed.contains(&own_id)
        {
            needed.push(own_id);
        }
    }
    needed
}

/// Movie header + frame count + optional
/// FileAttributes / SetBackgroundColor copied
/// from the source SWF (Java :691-702).
fn write_movie_header(swf: &Swf, sos: &mut SwfOutputStream) -> Option<()> {
    sos.write_rect(&swf.display_rect).ok()?;
    sos.write_ufixed8(swf.frame_rate).ok()?;
    sos.write_ui16(1).ok()?;
    for tag in &swf.tags {
        if matches!(tag, ResolvedTag::FileAttributes(_)) {
            tag.write_tag(sos).ok()?;
            break;
        }
    }
    for tag in &swf.tags {
        if matches!(tag, ResolvedTag::SetBackgroundColor(_)) {
            tag.write_tag(sos).ok()?;
            break;
        }
    }
    Some(())
}

/// Needed character defines + companions;
/// returns the `symbol<id>` index pairs
/// (Java :720-742).
fn write_needed_characters(
    swf: &Swf,
    needed: &[i32],
    sos: &mut SwfOutputStream,
) -> Option<(Vec<i32>, Vec<String>)> {
    let companions = character_id_tags(swf);
    let jpeg_tables = swf.tags.iter().find_map(|tag| match tag {
        ResolvedTag::JpegTables(tag) => Some(tag.jpeg_data.get_range_data()),
        _ => None,
    });

    let mut symbol_ids: Vec<i32> = Vec::new();
    let mut symbol_names: Vec<String> = Vec::new();
    for id in needed {
        let Some(character) = swf.get_character(*id) else {
            continue;
        };
        if let ResolvedTag::DefineBits(define_bits) = character {
            // Java `continue` on null original
            // data (no JPEGTables): no define,
            // no symbol entry.
            let Some(tables) = &jpeg_tables else {
                continue;
            };
            let mut payload = tables.clone();
            payload.extend_from_slice(&define_bits.jpeg_data.get_range_data());
            let mut converted = DefineBitsJpeg2Tag::new();
            converted.character_id = define_bits.character_id;
            converted.image_data = ByteArrayRange::new(Arc::from(fix_jpeg(&payload)));
            ResolvedTag::DefineBitsJpeg2(converted)
                .write_tag(sos)
                .ok()?;
        } else {
            character.write_tag(sos).ok()?;
        }
        symbol_ids.push(*id);
        symbol_names.push(format!("symbol{id}"));
        if let Some(list) = companions.get(id) {
            for companion in list {
                if companion_written(companion) {
                    companion.write_tag(sos).ok()?;
                }
            }
        }
    }
    Some((symbol_ids, symbol_names))
}

/// `ExportAssets` index + `ShowFrame` + `End`
/// (Java :744-760).
fn write_trailer(
    symbol_ids: Vec<i32>,
    symbol_names: Vec<String>,
    sos: &mut SwfOutputStream,
) -> Option<()> {
    let mut export_assets = ExportAssetsTag::new();
    export_assets.tags = symbol_ids;
    export_assets.names = symbol_names;
    ResolvedTag::ExportAssets(export_assets)
        .write_tag(sos)
        .ok()?;
    ResolvedTag::ShowFrame(ShowFrameTag::new())
        .write_tag(sos)
        .ok()?;
    sos.write_ui16(0).ok()
}
