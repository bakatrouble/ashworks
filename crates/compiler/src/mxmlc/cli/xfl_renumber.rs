//! Coherent character-id renumbering for lowered XFL tag
//! streams: sprite defines take dense ids from 101; non-sprite
//! defines keep their lowered ids unless displaced into the
//! sprite range, in which case they take the next free id above
//! it. Every reference (placements, button records, bitmap
//! fills, text/font/sound/video refs) is rewritten through the
//! same map so the stream stays consistent. `None` gates
//! id-space overflow instead of wrapping/clamping.

use std::collections::{HashMap, HashSet};

use swf::{CharacterId, FillStyle, PlaceObjectAction, Tag};

/// First id of the dense sprite range (synthetic root scheme;
/// document id 0 stays fixed outside the map).
const SPRITE_ID_BASE: u32 = 101;

/// Renumber `tags` in place; returns the old→new map for
/// registration records. `None` when the id space overflows.
pub(crate) fn renumber_tags(tags: &mut [Tag<'_>]) -> Option<HashMap<CharacterId, CharacterId>> {
    let mut sprites: Vec<CharacterId> = Vec::new();
    let mut others: Vec<CharacterId> = Vec::new();
    let mut seen: HashSet<CharacterId> = HashSet::new();
    for tag in &*tags {
        let Some((id, is_sprite)) = define_info(tag) else {
            continue;
        };
        if id == 0 || !seen.insert(id) {
            continue;
        }
        if is_sprite {
            sprites.push(id);
        } else {
            others.push(id);
        }
    }
    let sprite_end = SPRITE_ID_BASE.checked_add(u32::try_from(sprites.len()).ok()?)?;
    if sprite_end > u32::from(u16::MAX) + 1 {
        return None;
    }
    let in_sprite_range = |id: CharacterId| {
        let wide = u32::from(id);
        wide >= SPRITE_ID_BASE && wide < sprite_end
    };
    let mut map: HashMap<CharacterId, CharacterId> = HashMap::new();
    for (index, old) in sprites.iter().enumerate() {
        let new_id = u16::try_from(SPRITE_ID_BASE + u32::try_from(index).ok()?).ok()?;
        map.insert(*old, new_id);
    }
    let mut used: HashSet<CharacterId> = map.values().copied().collect();
    for old in &others {
        if !in_sprite_range(*old) {
            used.insert(*old);
        }
    }
    let mut next_free = sprite_end;
    for old in &others {
        if !in_sprite_range(*old) {
            continue;
        }
        loop {
            let candidate = u16::try_from(next_free).ok()?;
            next_free += 1;
            if used.insert(candidate) {
                map.insert(*old, candidate);
                break;
            }
        }
    }
    for tag in tags {
        rewrite_tag(tag, &map);
    }
    Some(map)
}

/// Highest character id defined in `tags`, recursing into sprite
/// timelines; `0` for a define-free stream. Link-time asset
/// emission seeds its allocator above this so staged `[Embed]`
/// defines (allocated from 1 by the linker) cannot collide with
/// pre-staged XFL `defs()` characters in the same frame.
pub(crate) fn max_define_id(tags: &[Tag<'_>]) -> CharacterId {
    fn visit(tag: &Tag<'_>, max: &mut CharacterId) {
        if let Some((id, _)) = define_info(tag) {
            *max = (*max).max(id);
        }
        if let Tag::DefineSprite(sprite) = tag {
            for nested in &sprite.tags {
                visit(nested, max);
            }
        }
    }
    let mut max = 0;
    for tag in tags {
        visit(tag, &mut max);
    }
    max
}

/// Character-defining tags: `(id, is_sprite)`. Auxiliary font
/// tags (info/name/zones), scaling grids and CSM settings carry
/// references, not definitions, and never appear here.
fn define_info(tag: &Tag<'_>) -> Option<(CharacterId, bool)> {
    let info = match tag {
        Tag::DefineBits { id, .. } | Tag::DefineBitsJpeg2 { id, .. } => (*id, false),
        Tag::DefineBitsJpeg3(bits) => (bits.id, false),
        Tag::DefineBitsLossless(bits) => (bits.id, false),
        Tag::DefineBinaryData(data) => (data.id, false),
        Tag::DefineButton(button) | Tag::DefineButton2(button) => (button.id, false),
        Tag::DefineEditText(text) => (text.id(), false),
        Tag::DefineFont(font) => (font.id, false),
        Tag::DefineFont2(font) => (font.id, false),
        Tag::DefineFont4(font) => (font.id, false),
        Tag::DefineMorphShape(shape) => (shape.id, false),
        Tag::DefineShape(shape) => (shape.id, false),
        Tag::DefineSound(sound) => (sound.id, false),
        Tag::DefineSprite(sprite) => (sprite.id, true),
        Tag::DefineText(text) | Tag::DefineText2(text) => (text.id, false),
        Tag::DefineVideoStream(stream) => (stream.id, false),
        _ => return None,
    };
    Some(info)
}

fn mapped(map: &HashMap<CharacterId, CharacterId>, id: CharacterId) -> CharacterId {
    map.get(&id).copied().unwrap_or(id)
}

/// Mutable character id of defines carrying no references of
/// their own (fonts, bitmaps, sounds, video streams, binary
/// data). Reference-carrying defines are handled by
/// [`rewrite_tag`]'s arms instead.
fn simple_define_id_mut<'t>(tag: &'t mut Tag<'_>) -> Option<&'t mut CharacterId> {
    let id = match tag {
        Tag::DefineBinaryData(data) => &mut data.id,
        Tag::DefineBitsJpeg3(bits) => &mut bits.id,
        Tag::DefineBitsLossless(bits) => &mut bits.id,
        Tag::DefineFont(font) => &mut font.id,
        Tag::DefineFont2(font) => &mut font.id,
        Tag::DefineFont4(font) => &mut font.id,
        Tag::DefineSound(sound) => &mut sound.id,
        Tag::DefineVideoStream(stream) => &mut stream.id,
        _ => return None,
    };
    Some(id)
}

fn rewrite_fills(map: &HashMap<CharacterId, CharacterId>, fills: &mut [FillStyle]) {
    for fill in fills {
        if let FillStyle::Bitmap { id, .. } = fill {
            *id = mapped(map, *id);
        }
    }
}

fn rewrite_button(map: &HashMap<CharacterId, CharacterId>, button: &mut swf::Button<'_>) {
    button.id = mapped(map, button.id);
    for record in &mut button.records {
        record.id = mapped(map, record.id);
    }
}

fn rewrite_text(map: &HashMap<CharacterId, CharacterId>, text: &mut swf::Text) {
    text.id = mapped(map, text.id);
    for record in &mut text.records {
        if let Some(font_id) = record.font_id {
            record.font_id = Some(mapped(map, font_id));
        }
    }
}

/// Rewrite one tag (recursing into sprite timelines).
fn rewrite_tag(tag: &mut Tag<'_>, map: &HashMap<CharacterId, CharacterId>) {
    match tag {
        Tag::ExportAssets(assets) => {
            for asset in &mut **assets {
                asset.id = mapped(map, asset.id);
            }
        }
        Tag::CsmTextSettings(settings) => settings.id = mapped(map, settings.id),
        Tag::DefineBits { id, .. } | Tag::DefineBitsJpeg2 { id, .. } => {
            *id = mapped(map, *id);
        }
        Tag::DefineButton(button) | Tag::DefineButton2(button) => {
            rewrite_button(map, button);
        }
        Tag::DefineButtonColorTransform(cxform) => cxform.id = mapped(map, cxform.id),
        Tag::DefineButtonSound(sounds) => {
            sounds.id = mapped(map, sounds.id);
            for sound in [
                &mut sounds.over_to_up_sound,
                &mut sounds.up_to_over_sound,
                &mut sounds.over_to_down_sound,
                &mut sounds.down_to_over_sound,
            ]
            .into_iter()
            .flatten()
            {
                sound.0 = mapped(map, sound.0);
            }
        }
        Tag::DefineEditText(text) => {
            let new_id = mapped(map, text.id());
            let new_font = text.font_id().map(|font| mapped(map, font));
            let font_changed = new_font.is_some_and(|font| Some(font) != text.font_id());
            if new_id != text.id() || font_changed {
                let mut rewritten = (**text).clone().with_id(new_id);
                if let (Some(font), Some(height)) = (new_font, text.height()) {
                    rewritten = rewritten.with_font_id(font, height);
                }
                **text = rewritten;
            }
        }
        Tag::DefineFontAlignZones { id, .. }
        | Tag::DefineFontName { id, .. }
        | Tag::DefineScalingGrid { id, .. }
        | Tag::DoInitAction { id, .. } => *id = mapped(map, *id),
        Tag::DefineFontInfo(info) => info.id = mapped(map, info.id),
        Tag::DefineMorphShape(shape) => {
            shape.id = mapped(map, shape.id);
            rewrite_fills(map, &mut shape.start.fill_styles);
            rewrite_fills(map, &mut shape.end.fill_styles);
        }
        Tag::DefineShape(shape) => {
            shape.id = mapped(map, shape.id);
            rewrite_fills(map, &mut shape.styles.fill_styles);
        }
        Tag::DefineSprite(sprite) => {
            sprite.id = mapped(map, sprite.id);
            for nested in &mut sprite.tags {
                rewrite_tag(nested, map);
            }
        }
        Tag::DefineText(text) | Tag::DefineText2(text) => rewrite_text(map, text),
        Tag::ImportAssets { imports, .. } => {
            for import in &mut **imports {
                import.id = mapped(map, import.id);
            }
        }
        Tag::NameCharacter(named) => named.id = mapped(map, named.id),
        Tag::PlaceObject(place) => match &mut place.action {
            PlaceObjectAction::Place(id) | PlaceObjectAction::Replace(id) => {
                *id = mapped(map, *id);
            }
            PlaceObjectAction::Modify | PlaceObjectAction::None => {}
        },
        Tag::RemoveObject(remove) => {
            if let Some(id) = remove.character_id {
                remove.character_id = Some(mapped(map, id));
            }
        }
        Tag::StartSound(sound) => sound.id = mapped(map, sound.id),
        Tag::SymbolClass(links) => {
            for link in links {
                link.id = mapped(map, link.id);
            }
        }
        Tag::VideoFrame(frame) => frame.stream_id = mapped(map, frame.stream_id),
        _ => {
            if let Some(id) = simple_define_id_mut(tag) {
                *id = mapped(map, *id);
            }
        }
    }
}
