// SPDX-License-Identifier: LGPL-3.0-or-later
//! Needed-character collection (Java
//! `Tag.getNeededCharacters`,
//! `tags/Tag.java:962` caller-side per-tag
//! overrides, and `getNeededCharactersDeep`,
//! `Tag.java:962-1001`).
//!
//! The per-tag collectors landed with their tag
//! ports (inherent `get_needed_characters`
//! methods); this module is the `ResolvedTag`
//! dispatcher plus the deep closure walk the
//! `assets.swf` synthesis (Java
//! `AS3ScriptExporter.java:715-718`) drives.
//!
//! Documented deviations:
//! - Java threads an insertion-ordered
//!   `LinkedHashSet` through the walk; the Rust
//!   per-tag collectors fill `HashSet`s, so each
//!   tag's direct needs merge in sorted order
//!   (see `sorted_direct_needs`). Define order
//!   inside `assets.swf` is not load-bearing
//!   (every define precedes the single
//!   `ShowFrame`), so this is a deterministic
//!   semantic equivalent, never a divergent one.
//! - Java skips expansion of cyclic and imported
//!   characters (`Tag.java:972,978`); the port
//!   SWF model has no cyclic/imported tracking,
//!   so every character expands (the worklist
//!   visited check still terminates).
//! - `needed_classes` is collected for parity
//!   with the Java signature but the deep walk's
//!   only in-tree caller ignores it (Java
//!   `AS3ScriptExporter` carries the same `TODO:
//!   handle neededCharacterClasses?`).

use std::collections::{BTreeSet, HashSet};

use crate::flash::swf::Swf;

use super::resolved_tag::ResolvedTag;

/// Direct needed characters of one tag (Java
/// `getNeededCharacters` dispatch): per-tag
/// collector calls for the variants that
/// override the empty base implementation;
/// `DefineSprite` walks its placement-like
/// sub-tags only (Java `DefineSpriteTag.java:486`:
/// `PlaceObjectTypeTag`, `StartSoundTag`,
/// `StartSound2Tag`, `VideoFrameTag`).
#[expect(
    clippy::implicit_hasher,
    reason = "HashSet is the collector currency of every per-tag port; callers pass std HashSets"
)]
pub fn get_needed_characters(
    tag: &ResolvedTag,
    swf: &Swf,
    needed: &mut HashSet<i32>,
    needed_classes: &mut HashSet<String>,
) {
    match tag {
        ResolvedTag::DefineShape(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineShape2(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineShape3(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineShape4(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineMorphShape(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineMorphShape2(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineText(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineText2(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineButton(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineButton2(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineButtonCxform(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineButtonSound(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineEditText(t) => t.get_needed_characters(needed, needed_classes),
        ResolvedTag::DefineFontInfo(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineFontInfo2(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineFontName(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineSound(t) => t.get_needed_characters(needed),
        ResolvedTag::DefineSprite(sprite) => {
            for sub in &sprite.sub_tags {
                if matches!(
                    sub,
                    ResolvedTag::PlaceObject(_)
                        | ResolvedTag::PlaceObject2(_)
                        | ResolvedTag::PlaceObject3(_)
                        | ResolvedTag::PlaceObject4(_)
                        | ResolvedTag::StartSound(_)
                        | ResolvedTag::StartSound2(_)
                        | ResolvedTag::VideoFrame(_)
                ) {
                    get_needed_characters(sub, swf, needed, needed_classes);
                }
            }
        }
        ResolvedTag::FreeCharacter(t) => t.get_needed_characters(needed),
        ResolvedTag::PlaceObject(t) => t.get_needed_characters(needed),
        ResolvedTag::PlaceObject2(t) => t.get_needed_characters(needed),
        ResolvedTag::PlaceObject3(t) => t.get_needed_characters(needed, needed_classes),
        ResolvedTag::PlaceObject4(t) => t.get_needed_characters(needed, needed_classes),
        ResolvedTag::RemoveObject(t) => t.get_needed_characters(needed),
        // RemoveObject2 carries no character id
        // (depth only); the Java base collects
        // nothing for it.
        ResolvedTag::StartSound(t) => t.get_needed_characters(needed),
        ResolvedTag::StartSound2(t) => t.get_needed_characters(needed, swf),
        ResolvedTag::VideoFrame(t) => t.get_needed_characters(needed),
        _ => {}
    }
}

/// One tag's direct needs merged in sorted
/// order (determinism deviation, module doc).
fn sorted_direct_needs(
    tag: &ResolvedTag,
    swf: &Swf,
    needed_classes: &mut HashSet<String>,
) -> Vec<i32> {
    let mut directs: HashSet<i32> = HashSet::new();
    get_needed_characters(tag, swf, &mut directs, needed_classes);
    directs
        .into_iter()
        .collect::<BTreeSet<i32>>()
        .into_iter()
        .collect()
}

/// Transitive needed-character closure (Java
/// `getNeededCharactersDeep`, Tag.java:962):
/// worklist expansion where a dependency found
/// later than the scan index is moved before
/// the current dependent (`index > i` removal),
/// new items spliced in at the scan index, and
/// the result filtered to characters the SWF
/// actually defines.
#[must_use]
pub fn get_needed_characters_deep(root: &ResolvedTag, swf: &Swf) -> Vec<i32> {
    let mut needed_classes: HashSet<String> = HashSet::new();
    let mut worklist: Vec<i32> = sorted_direct_needs(root, swf, &mut needed_classes);

    let mut i: usize = 0;
    while i < worklist.len() {
        let character_id = worklist[i];
        let Some(character) = swf.get_character(character_id) else {
            i += 1;
            continue;
        };
        let direct = sorted_direct_needs(character, swf, &mut needed_classes);
        let mut new_items: Vec<i32> = Vec::new();
        for n in direct {
            if let Some(index) = worklist.iter().position(|&x| x == n)
                && index > i
            {
                worklist.remove(index);
            }
            if !worklist.contains(&n) && !new_items.contains(&n) {
                new_items.push(n);
            }
        }
        if new_items.is_empty() {
            i += 1;
        } else {
            for (offset, item) in new_items.iter().enumerate() {
                worklist.insert(i + offset, *item);
            }
            // Java `i--` + loop `i++` reprocesses
            // the index now holding the first
            // inserted item; holding `i` is the
            // same step.
        }
    }

    worklist
        .into_iter()
        .filter(|id| swf.get_character(*id).is_some())
        .collect()
}
