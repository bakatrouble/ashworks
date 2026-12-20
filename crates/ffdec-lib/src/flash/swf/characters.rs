// SPDX-License-Identifier: LGPL-3.0-or-later
//! Character-index collection for the `Swf`
//! container (split of `container` for the
//! layout limit; Java `parseCharacters`).

use std::collections::HashMap;

use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::has_character_id::HasCharacterId;

/// Character id for `CharacterTag` variants (Java
/// `parseCharacters` `instanceof CharacterTag`
/// branch); `-1` ids are skipped like upstream.
fn character_tag_id(tag: &ResolvedTag) -> Option<i32> {
    let id = match tag {
        ResolvedTag::DefineBinaryData(t) => t.get_character_id(),
        ResolvedTag::DefineBits(t) => t.get_character_id(),
        ResolvedTag::DefineBitsLossless(t) => t.get_character_id(),
        ResolvedTag::DefineBitsLossless2(t) => t.get_character_id(),
        ResolvedTag::DefineBitsJpeg2(t) => t.get_character_id(),
        ResolvedTag::DefineBitsJpeg3(t) => t.get_character_id(),
        ResolvedTag::DefineBitsJpeg4(t) => t.get_character_id(),
        ResolvedTag::DefineButton(t) => t.get_character_id(),
        ResolvedTag::DefineButton2(t) => t.get_character_id(),
        ResolvedTag::DefineEditText(t) => t.get_character_id(),
        ResolvedTag::DefineFont(t) => t.get_character_id(),
        ResolvedTag::DefineFont2(t) => t.get_character_id(),
        ResolvedTag::DefineFont3(t) => t.get_character_id(),
        ResolvedTag::DefineFont4(t) => t.get_character_id(),
        ResolvedTag::DefineMorphShape(t) => t.get_character_id(),
        ResolvedTag::DefineMorphShape2(t) => t.get_character_id(),
        ResolvedTag::DefineShape(t) => t.get_character_id(),
        ResolvedTag::DefineShape2(t) => t.get_character_id(),
        ResolvedTag::DefineShape3(t) => t.get_character_id(),
        ResolvedTag::DefineShape4(t) => t.get_character_id(),
        ResolvedTag::DefineSound(t) => t.get_character_id(),
        ResolvedTag::DefineSprite(t) => t.get_character_id(),
        ResolvedTag::DefineText(t) => t.get_character_id(),
        ResolvedTag::DefineText2(t) => t.get_character_id(),
        ResolvedTag::DefineVideoStream(t) => t.character_id,
        ResolvedTag::DefineExternalImage(t) => t.get_character_id(),
        ResolvedTag::DefineExternalImage2(t) => t.get_character_id(),
        ResolvedTag::DefineExternalSound(t) => t.get_character_id(),
        ResolvedTag::DefineSubImage(t) => t.get_character_id(),
        ResolvedTag::DefineCompactedFont(t) => t.get_character_id(),
        _ => return None,
    };
    if id == -1 { None } else { Some(id) }
}

/// Walks tags (recursing into sprites) collecting
/// the first index path per character id (Java
/// `parseCharacters`: duplicates keep the first
/// entry; the SEVERE log is skipped).
pub(crate) fn collect_characters(
    tags: &[ResolvedTag],
    prefix: &mut Vec<usize>,
    characters: &mut HashMap<i32, Vec<usize>>,
) {
    for (index, tag) in tags.iter().enumerate() {
        if let Some(id) = character_tag_id(tag) {
            characters.entry(id).or_insert_with(|| {
                let mut path = prefix.clone();
                path.push(index);
                path
            });
        }
        if let ResolvedTag::DefineSprite(sprite) = tag {
            prefix.push(index);
            collect_characters(&sprite.sub_tags, prefix, characters);
            prefix.pop();
        }
    }
}
