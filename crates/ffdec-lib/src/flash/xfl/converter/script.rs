// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS1/2 script generation for XFL export
//! (Java `convertActionScript12`,
//! `XFLConverter.java:1936-1945`, delegating to
//! `Action.actionsToSource`,
//! `Action.java:1001-1068`): action bytes are
//! parsed (`read_action_list_from_bytes`),
//! cleaned and translated to a graph tree
//! (`actions_to_tree`, with the second-pass
//! retry the detector entry uses), then rendered
//! through `Graph::graph_to_string` — the same
//! machinery the AS1/2 exporters use, no parallel
//! generator here.
//!
//! Documented deviations from `actionsToSource`:
//! - Decompilation timeout/error comments
//!   (`Helper.appendErrorComment`) are not
//!   emitted: a failed conversion returns `None`
//!   and the script text is omitted instead.
//! - The warm-up `graphToString` pass into a null
//!   writer (Java cache priming) is skipped; it
//!   has no output effect.
//! - `IdentifiersDeobfuscation` script-replacement
//!   footer is omitted (the `used_deobfuscations`
//!   set is still threaded into `LocalData`).
//! - Button/clip-action `on(...)` wrappers and
//!   AS3 frame-script recovery land in follow-up
//!   slices of this seam (see port map).

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use crate::flash::action::action_graph::translate::TranslateViaGraphParams;
use crate::flash::action::cleaners::clean_actions::actions_to_tree;
use crate::flash::action::reader::entry::read_action_list_from_bytes;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::swf::Swf;
use crate::flash::tags::do_action_tag::DoActionTag;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::graph::graph::Graph;
use crate::graph::model::local_data::LocalData;

/// AS1/2 frame action tags -> source text
/// (Java `convertActionScript12(da)` per
/// `DoActionTag`, concatenated in tag order by
/// the caller-visible result here).
#[must_use]
pub fn action_script12(actions: &[DoActionTag], version: i32) -> Option<String> {
    let mut out = String::new();
    for tag in actions {
        let bytes = tag.action_bytes.get_range_data();
        let script = actions_to_script(&bytes, version, false, false, &tag.script_name)?;
        out.push_str(&script);
    }
    Some(out)
}

/// AS1/2 raw action bytes -> source text
/// (Java `convertActionScript12` over an
/// `ASMSource`; DoAction/DoInitAction sources
/// have identity prefix/suffix upstream,
/// `DoActionTag.java:222-229`,
/// `DoInitActionTag.java:262-269`).
///
/// `inside_do_init_action` mirrors Java
/// `asm instanceof DoInitActionTag`; `needs_detection`
/// mirrors `SWF.needsCalculatingAS2UninitializeClassTraits`
/// (SWF.java:6649-6660: AS2 `__Packages.` sprites).
#[must_use]
pub fn action_bytes_to_script(
    bytes: &[u8],
    version: i32,
    inside_do_init_action: bool,
) -> Option<String> {
    actions_to_script(bytes, version, inside_do_init_action, false, "-")
}

/// Full bytes -> source conversion with the
/// Java `actionsToSource` parameters that differ
/// per call site.
#[must_use]
pub fn actions_to_script(
    bytes: &[u8],
    version: i32,
    inside_do_init_action: bool,
    needs_detection: bool,
    path: &str,
) -> Option<String> {
    let list = read_action_list_from_bytes(bytes, version);
    let params = TranslateViaGraphParams {
        used_deobfuscations: HashSet::new(),
        needs_uninitialized_class_fields_detection: needs_detection,
        uninitialized_class_traits: HashMap::new(),
        second_pass_data: None,
        inside_do_init_action,
        inside_function: false,
        register_names: Rc::new(RefCell::new(HashMap::new())),
        variables: Rc::new(RefCell::new(HashMap::new())),
        functions: Rc::new(RefCell::new(HashMap::new())),
        code: Rc::new(RefCell::new(list.actions)),
        version,
        static_operation: 0,
        path: path.to_string(),
        charset: list.charset.clone(),
        start_ip: 0,
        register_usage: None,
        complete_code: None,
    };
    let tree = match actions_to_tree(&params) {
        Ok(tree) => tree,
        Err(failure) => {
            // Single retry with the collected payload,
            // mirroring the detector entry pattern.
            let mut retry = params.clone();
            retry.second_pass_data = Some(failure.data);
            crate::flash::action::action_graph::translate::translate_via_graph(&retry).ok()?
        }
    };
    let mut writer = GraphTextWriter::new();
    let mut local_data = LocalData::new();
    local_data
        .used_deobfuscations
        .clone_from(&params.used_deobfuscations);
    Graph::graph_to_string(&tree, &mut writer, &local_data);
    Some(writer.as_str().to_string())
}

/// AS3 frame scripts by absolute frame index
/// (Java `getFrameScriptsFromPack`,
/// `XFLConverter.java:4077-4202`). AS3 recovery
/// lands in a follow-up slice of this seam; the
/// empty map keeps the AS1/2-only behavior until
/// then (documented in the port map).
#[must_use]
pub fn frame_scripts_from_pack(_character_id: i32, _is_document: bool) -> BTreeMap<i32, String> {
    BTreeMap::new()
}

/// Sprite `#initclip` script text (Java
/// DoInitAction collection,
/// `XFLConverter.java:4954-4957`, wrapped at
/// `:4208-4212`): converted initialization
/// scripts for one sprite id. The registerClass
/// tree-op filtering (`:4942-4948`) belongs to
/// the AS2-analyze seam and is not applied.
#[must_use]
pub fn initclip_script(swf: &Swf, sprite_id: i32) -> String {
    let needs_detection = swf
        .get_export_name(sprite_id)
        .is_some_and(|name| name.starts_with("__Packages."));
    let mut out = String::new();
    for tag in &swf.tags {
        if let ResolvedTag::DoInitAction(dia) = tag
            && dia.sprite_id == sprite_id
        {
            let bytes = dia.action_bytes.get_range_data();
            if let Some(script) =
                actions_to_script(&bytes, swf.version, true, needs_detection, &dia.script_name)
            {
                out.push_str(&script);
            }
        }
    }
    if out.is_empty() {
        return out;
    }
    format!("#initclip\r\n{out}#endinitclip\r\n")
}
