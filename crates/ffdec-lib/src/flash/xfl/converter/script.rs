// SPDX-License-Identifier: LGPL-3.0-or-later
//! Script-generation integration points
//! (Java `convertActionScript12`,
//! `XFLConverter.java:1936-1945`, and
//! `getFrameScriptsFromPack` :4077-4202).
//!
//! These call-sites are owned by sibling
//! lanes and are NOT landed on this branch's
//! base: AS1/2 action->source generation
//! (main ffdecport lane, AS1/2 action model)
//! and AS3 frame-script recovery from script
//! packs (`AbcIndexing`/ScriptPack frame
//! scripts, indexing + main lanes). Until
//! they land, the converter omits script text
//! at exactly these points (recorded in the
//! port map) — it never invents script text.

use std::collections::BTreeMap;

use crate::flash::tags::resolved_tag::ResolvedTag;

/// AS1/2 action bytes -> source text
/// integration point (owner: main ffdecport
/// lane). Returns `None` until the AS1/2
/// generator lands on this branch.
#[must_use]
pub fn action_script12(_actions: &[ResolvedTag]) -> Option<String> {
    None
}

/// AS1/2 raw action bytes -> source text
/// integration point (owner: main ffdecport
/// lane), for button/clip actions whose
/// records are kept raw in the port tags.
#[must_use]
pub fn action_bytes_to_script(_bytes: &[u8]) -> Option<String> {
    None
}

/// AS3 frame scripts by absolute frame index
/// integration point (owner: main lane via
/// `AbcIndexing.getFrameScriptsFromPack`).
/// Empty until frame-script recovery lands.
#[must_use]
pub fn frame_scripts_from_pack(_character_id: i32, _is_document: bool) -> BTreeMap<i32, String> {
    BTreeMap::new()
}
