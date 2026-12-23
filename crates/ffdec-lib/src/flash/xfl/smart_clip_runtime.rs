// SPDX-License-Identifier: LGPL-3.0-or-later
//! Smart Clip recognition signatures (Java
//! `SmartClipRuntime`, `SmartClipRuntime.java:32-108`):
//! digest of frame scripts, nested sprite
//! signatures, and clip-action records
//! (`frame:depth:eventHeader:` + action bytes,
//! :75-81) parsed via the landed
//! `ClipActions::records`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use sha2::{Digest, Sha256};

use crate::flash::swf::Swf;
use crate::flash::tags::define_sprite_tag::DefineSpriteTag;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::clip_actions::ClipActions;

/// Signature computer with per-sprite cache
/// (Java `SmartClipRuntime`).
pub struct SmartClipRuntime<'a> {
    swf: &'a Swf,
    cache: RefCell<HashMap<i32, String>>,
}

impl<'a> SmartClipRuntime<'a> {
    /// New runtime over a SWF.
    #[must_use]
    pub fn new(swf: &'a Swf) -> Self {
        Self {
            swf,
            cache: RefCell::new(HashMap::new()),
        }
    }

    /// Signature for one sprite (Java
    /// `signature`).
    #[must_use]
    pub fn signature(&self, sprite: &DefineSpriteTag) -> String {
        self.signature_with_visiting(sprite, &mut HashSet::new())
    }

    fn signature_with_visiting(
        &self,
        sprite: &DefineSpriteTag,
        visiting: &mut HashSet<i32>,
    ) -> String {
        if let Some(cached) = self.cache.borrow().get(&sprite.sprite_id) {
            return cached.clone();
        }
        if !visiting.insert(sprite.sprite_id) {
            return "cycle".to_string();
        }
        let mut scripts = String::new();
        let mut frame = 0_i32;
        for tag in &sprite.sub_tags {
            match tag {
                ResolvedTag::ShowFrame(_) => frame += 1,
                ResolvedTag::DoAction(action) => {
                    let _ = write!(scripts, "{frame}:frame:");
                    append_bytes(&mut scripts, &action.action_bytes.get_range_data());
                }
                ResolvedTag::PlaceObject(place) => {
                    self.append_place(
                        &mut scripts,
                        frame,
                        place.depth,
                        place.character_id,
                        visiting,
                    );
                }
                ResolvedTag::PlaceObject2(place) => {
                    self.append_place(
                        &mut scripts,
                        frame,
                        place.depth,
                        place.character_id,
                        visiting,
                    );
                    self.append_clip_actions(
                        &mut scripts,
                        frame,
                        place.depth,
                        place.clip_actions.as_ref(),
                    );
                }
                ResolvedTag::PlaceObject3(place) => {
                    self.append_place(
                        &mut scripts,
                        frame,
                        place.depth,
                        place.character_id,
                        visiting,
                    );
                    self.append_clip_actions(
                        &mut scripts,
                        frame,
                        place.depth,
                        place.clip_actions.as_ref(),
                    );
                }
                ResolvedTag::PlaceObject4(place) => {
                    self.append_place(
                        &mut scripts,
                        frame,
                        place.depth,
                        place.character_id,
                        visiting,
                    );
                    self.append_clip_actions(
                        &mut scripts,
                        frame,
                        place.depth,
                        place.clip_actions.as_ref(),
                    );
                }
                _ => {}
            }
        }
        visiting.remove(&sprite.sprite_id);
        let result = if scripts.is_empty() {
            String::new()
        } else {
            digest(&scripts)
        };
        self.cache
            .borrow_mut()
            .insert(sprite.sprite_id, result.clone());
        result
    }

    /// Clip-action records of one placement
    /// (Java :75-81): `frame:depth:header:`
    /// plus hex action bytes per record.
    fn append_clip_actions(
        &self,
        scripts: &mut String,
        frame: i32,
        depth: i32,
        clip_actions: Option<&ClipActions>,
    ) {
        let Some(clip_actions) = clip_actions else {
            return;
        };
        for record in clip_actions.records(self.swf.version) {
            let header = record
                .event_flags
                .get_header(record.key_code.unwrap_or(0), false);
            let _ = write!(scripts, "{frame}:{depth}:{header}:");
            append_bytes(scripts, &record.action_bytes.get_range_data());
        }
    }

    fn append_place(
        &self,
        scripts: &mut String,
        frame: i32,
        depth: i32,
        character_id: i32,
        visiting: &mut HashSet<i32>,
    ) {
        if character_id >= 0
            && let Some(ResolvedTag::DefineSprite(child)) = self.swf.get_character(character_id)
        {
            let child_signature = self.signature_with_visiting(child, visiting);
            if !child_signature.is_empty() {
                let _ = write!(scripts, "{frame}:{depth}:child:{child_signature};");
            }
        }
    }
}

fn append_bytes(text: &mut String, bytes: &[u8]) {
    for byte in bytes {
        let _ = write!(text, "{:x}{:x}", byte >> 4, byte & 0xF);
    }
    text.push(';');
}

fn digest(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    let mut out = String::new();
    append_bytes(&mut out, &hasher.finalize());
    // Java strips the trailing separator via substring.
    out.strip_suffix(';').unwrap_or(&out).to_string()
}
