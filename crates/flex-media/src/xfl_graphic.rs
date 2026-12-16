#![allow(
    clippy::cast_possible_truncation,
    reason = "frame counts are u16-bounded by timeline_tags before baking"
)]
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
//! (head per variant; MP3 re-probed follow-up 73).

use crate::xfl_blend::AuthoredGraphicLoop;
use crate::xfl_sprite::Lowerer;
use flex_xfl::SymbolItem;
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
            // for MP3 exactly as for PCM (follow-up 73
            // re-probe supersedes the f63 over-read claim,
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
