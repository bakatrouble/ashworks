//! Graphic-instance loop baking: SWF has no per-instance
//! frame-sync, so loop/play-once/single-frame graphic
//! instances bake per parent frame to single-frame variant
//! sprites showing the synced graphic frame (Adobe
//! looping semantics: loop wraps from firstFrame through
//! the end back to frame 1; play once holds the last
//! frame; single frame holds firstFrame). Variants are
//! derived by simulating the symbol sprite's own tag
//! stream to per-frame placement snapshots — behavioral
//! equivalence, no timeline refactor. StartSounds (any
//! sync mode) ride their authored frame's snapshot
//! verbatim; PCM and MP3 stream chunks ride theirs
//! (head per variant; MP3 re-probed).

use crate::xfl_blend::AuthoredGraphicLoop;
use crate::xfl_sprite::Lowerer;
use ash_xfl::SymbolItem;
use std::collections::BTreeMap;

/// Graphic frame (0-based) shown at `elapsed` frames into
/// the instance span; `num_frames` is the symbol sprite's
/// frame count. `None` gates out-of-range firstFrame.
fn graphic_frame(
    spec: AuthoredGraphicLoop,
    span_start: usize,
    parent_frame: usize,
    num_frames: u32,
) -> Option<u32> {
    if num_frames == 0 {
        return None;
    }
    let elapsed = u32::try_from(parent_frame.checked_sub(span_start)?).ok()?;
    let first = match spec {
        AuthoredGraphicLoop::Loop { first }
        | AuthoredGraphicLoop::PlayOnce { first }
        | AuthoredGraphicLoop::SingleFrame { first } => first,
        AuthoredGraphicLoop::Plain | AuthoredGraphicLoop::Gated => return None,
    };
    if first >= num_frames {
        return None;
    }
    Some(match spec {
        AuthoredGraphicLoop::Loop { .. } => (first + elapsed) % num_frames,
        AuthoredGraphicLoop::PlayOnce { .. } => (first + elapsed).min(num_frames - 1),
        AuthoredGraphicLoop::SingleFrame { .. } => first,
        AuthoredGraphicLoop::Plain | AuthoredGraphicLoop::Gated => return None,
    })
}

/// Field-wise copy (`PlaceObject` has no `Clone` derive).
fn clone_place<'t>(place: &swf::PlaceObject<'t>) -> swf::PlaceObject<'t> {
    swf::PlaceObject {
        version: place.version,
        action: place.action,
        depth: place.depth,
        matrix: place.matrix,
        color_transform: place.color_transform,
        ratio: place.ratio,
        name: place.name,
        clip_depth: place.clip_depth,
        class_name: place.class_name,
        filters: place.filters.clone(),
        background_color: place.background_color,
        blend_mode: place.blend_mode,
        clip_actions: place.clip_actions.clone(),
        has_image: place.has_image,
        is_bitmap_cached: place.is_bitmap_cached,
        is_visible: place.is_visible,
        amf_data: place.amf_data,
    }
}

/// Per-frame placement snapshots of a sprite tag stream:
/// simulate PlaceObject/RemoveObject state, snapshot at
/// each ShowFrame. Snapshot tags are Place placements
/// (variant sprites start empty) followed by that frame's
/// stream blocks then StartSounds, in stream order
/// (player executes them on instantiation, as on
/// reaching the authored frame).
fn frame_snapshots<'t>(tags: &[swf::Tag<'t>]) -> Vec<Vec<swf::Tag<'t>>> {
    let mut active: BTreeMap<u16, swf::PlaceObject<'_>> = BTreeMap::new();
    let mut pending_blocks: Vec<swf::Tag<'t>> = Vec::new();
    let mut pending_sounds: Vec<swf::Tag<'t>> = Vec::new();
    let mut snapshots = Vec::new();
    for tag in tags {
        match tag {
            swf::Tag::PlaceObject(place) => {
                active.insert(place.depth, clone_place(place));
            }
            swf::Tag::RemoveObject(remove) => {
                active.remove(&remove.depth);
            }
            swf::Tag::StartSound(start) => {
                pending_sounds.push(swf::Tag::StartSound(start.clone()));
            }
            swf::Tag::SoundStreamBlock(data) => {
                pending_blocks.push(swf::Tag::SoundStreamBlock(data));
            }
            swf::Tag::ShowFrame => {
                let mut snapshot: Vec<swf::Tag<'t>> = active
                    .values()
                    .map(|place| {
                        let mut place = clone_place(place);
                        if let swf::PlaceObjectAction::Place(id)
                        | swf::PlaceObjectAction::Replace(id) = place.action
                        {
                            place.action = swf::PlaceObjectAction::Place(id);
                        }
                        swf::Tag::PlaceObject(Box::new(place))
                    })
                    .collect();
                snapshot.append(&mut pending_blocks);
                snapshot.append(&mut pending_sounds);
                snapshots.push(snapshot);
            }
            _ => {}
        }
    }
    snapshots
}

impl Lowerer<'_> {
    /// A snapshot that is exactly one plain placement of a shape
    /// character at identity with no other placement state: the
    /// instance can place the shape character directly (a Graphic
    /// display object, as Flash authoring emits for single-shape
    /// graphics) instead of a single-frame wrapper sprite.
    /// Wrapper sprites are MovieClips: timeline rewinds that swap
    /// characters at a depth then keep the wrong character, since
    /// player rewind survival checks the character id for Graphic
    /// children but not for MovieClip children (Ruffle
    /// `survives_rewind`). Direct shape placement needs no variant
    /// sprite in the first place.
    fn single_shape_in_snapshot(&self, snapshot: &[swf::Tag<'_>]) -> Option<u16> {
        let [swf::Tag::PlaceObject(place)] = snapshot else {
            return None;
        };
        let (swf::PlaceObjectAction::Place(id) | swf::PlaceObjectAction::Replace(id)) =
            place.action
        else {
            return None;
        };
        if place.matrix.is_some_and(|m| m != swf::Matrix::IDENTITY)
            || place.color_transform.is_some()
            || place.ratio.is_some()
            || place.name.is_some()
            || place.clip_depth.is_some()
            || place.class_name.is_some()
            || place.filters.as_ref().is_some_and(|f| !f.is_empty())
            || place.background_color.is_some()
            || place.blend_mode.is_some()
            || place.clip_actions.is_some()
            || place.has_image
            || place.is_bitmap_cached == Some(true)
            || place.is_visible == Some(false)
            || place.amf_data.is_some()
        {
            return None;
        }
        self.defs
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineShape(shape) if shape.id == id))
            .then_some(id)
    }

    /// Single-frame sprite (by character id) whose only frame is a
    /// [`single_shape_in_snapshot`] snapshot: its shape character.
    pub(crate) fn single_shape_sprite_char(&self, sprite_id: u16) -> Option<u16> {
        let sprite = self.defs.iter().find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id && s.num_frames == 1 => Some(s),
            _ => None,
        })?;
        let snapshots = frame_snapshots(&sprite.tags);
        let [snapshot] = snapshots.as_slice() else {
            return None;
        };
        self.single_shape_in_snapshot(snapshot)
    }

    /// Plain (non-baked) graphic placement character: single-shape
    /// graphic symbols place their shape directly (see
    /// [`Self::single_shape_in_snapshot`]); everything else keeps
    /// the symbol sprite.
    pub(crate) fn graphic_sprite_char(&self, symbol: &SymbolItem, sprite_id: u16) -> u16 {
        if symbol.symbol_type == ash_xfl::SymbolType::Graphic {
            self.single_shape_sprite_char(sprite_id)
                .unwrap_or(sprite_id)
        } else {
            sprite_id
        }
    }
}

fn collect_tag_refs(tags: &[swf::Tag<'_>], out: &mut std::collections::HashSet<u16>) {
    for tag in tags {
        match tag {
            swf::Tag::PlaceObject(place) => {
                if let swf::PlaceObjectAction::Place(id) | swf::PlaceObjectAction::Replace(id) =
                    place.action
                {
                    out.insert(id);
                }
            }
            swf::Tag::RemoveObject(remove) => {
                if let Some(id) = remove.character_id {
                    out.insert(id);
                }
            }
            swf::Tag::DefineSprite(sprite) => collect_tag_refs(&sprite.tags, out),
            swf::Tag::DefineButton(button) | swf::Tag::DefineButton2(button) => {
                for record in &button.records {
                    out.insert(record.id);
                }
            }
            swf::Tag::DefineScalingGrid { id, .. } | swf::Tag::DoInitAction { id, .. } => {
                out.insert(*id);
            }
            swf::Tag::DefineButtonColorTransform(transform) => {
                out.insert(transform.id);
            }
            swf::Tag::DefineButtonSound(sounds) => {
                out.insert(sounds.id);
            }
            _ => {}
        }
    }
}

impl<'a> Lowerer<'a> {
    /// Unreferenced single-shape Graphic wrapper sprites:
    /// single-shape graphics place their shape character directly
    /// (`single_shape_sprite_char`), so the wrapper DefineSprite
    /// is dead unless linkage or another tag references it.
    pub(crate) fn dead_graphic_wrappers(&self) -> std::collections::HashSet<u16> {
        self.sprite_ids
            .iter()
            .filter_map(|(name, id)| {
                let symbol = self.symbols.get(name.as_str())?;
                (symbol.symbol_type == ash_xfl::SymbolType::Graphic
                    && self.single_shape_sprite_char(*id).is_some())
                .then_some(*id)
            })
            .collect()
    }

    /// Drop dead Graphic wrapper sprites from the final tag list.
    pub(crate) fn prune_dead_graphic_wrappers(
        &self,
        tags: &mut Vec<swf::Tag<'a>>,
        wrappers: &std::collections::HashSet<u16>,
    ) {
        if wrappers.is_empty() {
            return;
        }
        let mut referenced = std::collections::HashSet::new();
        collect_tag_refs(tags, &mut referenced);
        for (_, id) in &self.linkage_bindings {
            referenced.insert(*id);
        }
        for (_, id, _) in &self.generated_classes {
            referenced.insert(*id);
        }
        tags.retain(|tag| match tag {
            swf::Tag::DefineSprite(sprite) => {
                !wrappers.contains(&sprite.id) || referenced.contains(&sprite.id)
            }
            _ => true,
        });
    }
}

impl<'a> Lowerer<'a> {
    /// Single-frame variant sprite of `symbol` showing
    /// graphic frame for the given loop spec at this parent
    /// frame; the full symbol sprite must already be lowered
    /// (`sprite_id`). Deduped per (symbol name, frame).
    pub(crate) fn graphic_variant_char(
        &mut self,
        symbol: &'a SymbolItem,
        sprite_id: u16,
        spec: AuthoredGraphicLoop,
        span_start: usize,
        parent_frame: usize,
    ) -> Option<u16> {
        let name = symbol.name.as_deref()?;
        let (num_frames, snapshots, head_tag) = {
            let sprite = self.defs.iter().find_map(|t| match t {
                swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
                _ => None,
            })?;
            // StartSounds of every sync mode ride their
            // frame's snapshot (see frame_snapshots):
            // Event/Start play on instantiation exactly
            // as on reaching the authored frame, and Stop
            // stops that sound's instances globally (no
            // owner dependence), so per-frame carry is
            // firing-equivalent. Stream chunks (PCM and
            // MP3) ride their frame's snapshot too (head
            // cloned into every block-carrying variant:
            // the player's preload scan registers stream
            // format per definition). The stream reader
            // runs over a slice bounded to the clip's own
            // tag stream and ends at slice EOF (Ruffle
            // movie_clip.rs sound_stream_block bounding +
            // decoders.rs StreamTagReader), so a 1-frame
            // variant's chunk plays once per instantiation
            // for MP3 exactly as for PCM (// re-probe supersedes the f63 over-read claim,
            // which assumed an unbounded file slice).
            // Other compressions never emitted by landed
            // lowering decline, as does a block with no
            // head. StartSound2 (class-name-keyed, never
            // emitted by landed lowering) is unevidenced:
            // decline.
            let has_block = sprite
                .tags
                .iter()
                .any(|t| matches!(t, swf::Tag::SoundStreamBlock(_)));
            let head_tag = sprite.tags.iter().find_map(|t| match t {
                swf::Tag::SoundStreamHead(h) => Some(swf::Tag::SoundStreamHead(h.clone())),
                swf::Tag::SoundStreamHead2(h) => Some(swf::Tag::SoundStreamHead2(h.clone())),
                _ => None,
            });
            let bad_stream = has_block
                && (head_tag.is_none()
                    || sprite.tags.iter().any(|t| match t {
                        swf::Tag::SoundStreamHead(h) | swf::Tag::SoundStreamHead2(h) => !matches!(
                            h.stream_format.compression,
                            swf::AudioCompression::Uncompressed | swf::AudioCompression::Mp3
                        ),
                        _ => false,
                    }));
            if bad_stream
                || sprite
                    .tags
                    .iter()
                    .any(|t| matches!(t, swf::Tag::StartSound2 { .. }))
            {
                return None;
            }
            (sprite.num_frames, frame_snapshots(&sprite.tags), head_tag)
        };
        let frame = graphic_frame(spec, span_start, parent_frame, u32::from(num_frames))?;
        let key = (name.to_string(), frame);
        if let Some(id) = self.graphic_variants.get(&key) {
            return Some(*id);
        }
        let mut snapshot = snapshots.into_iter().nth(usize::try_from(frame).ok()?)?;
        if let Some(at) = snapshot
            .iter()
            .position(|t| matches!(t, swf::Tag::SoundStreamBlock(_)))
            && let Some(head) = head_tag
        {
            snapshot.insert(at, head);
        }
        if let Some(shape_id) = self.single_shape_in_snapshot(&snapshot) {
            self.graphic_variants.insert(key, shape_id);
            return Some(shape_id);
        }
        let id = self.alloc()?;
        let mut tags: Vec<swf::Tag<'a>> = snapshot;
        tags.push(swf::Tag::ShowFrame);
        self.graphic_variants.insert(key, id);
        self.defs.push(swf::Tag::DefineSprite(swf::Sprite {
            id,
            num_frames: 1,
            tags,
        }));
        Some(id)
    }
}
