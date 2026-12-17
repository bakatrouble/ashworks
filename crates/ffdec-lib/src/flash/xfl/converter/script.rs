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
//! - Button/clip-action `on(...)` wrappers render
//!   through the same writer (Java
//!   `getActionSourcePrefix`/`Suffix`).
//! - AS3 frame-script recovery lives in
//!   `super::script_as3` (`frame_scripts_from_pack`),
//!   porting Java `getFrameScriptsFromPack` onto the
//!   landed ScriptPack/MethodBody conversion machinery.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::flash::action::action_graph::translate::TranslateViaGraphParams;
use crate::flash::action::cleaners::clean_actions::actions_to_tree;
use crate::flash::action::reader::entry::read_action_list_from_bytes;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::swf::Swf;
use crate::flash::tags::do_action_tag::DoActionTag;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::button_cond_action::ButtonCondAction;
use crate::flash::types::clip_actions::ClipActions;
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
    let mut writer = GraphTextWriter::new();
    if append_actions(
        &mut writer,
        bytes,
        version,
        inside_do_init_action,
        needs_detection,
        path,
    ) {
        Some(writer.as_str().to_string())
    } else {
        None
    }
}

/// Parses, cleans, translates and renders action
/// bytes into an existing writer (Java
/// `actionsToSource` render step); `false` on
/// conversion failure.
fn append_actions(
    writer: &mut GraphTextWriter,
    bytes: &[u8],
    version: i32,
    inside_do_init_action: bool,
    needs_detection: bool,
    path: &str,
) -> bool {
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
            match crate::flash::action::action_graph::translate::translate_via_graph(&retry) {
                Ok(tree) => tree,
                Err(_) => return false,
            }
        }
    };
    let mut local_data = LocalData::new();
    local_data
        .used_deobfuscations
        .clone_from(&params.used_deobfuscations);
    Graph::graph_to_string(&tree, writer, &local_data);
    true
}

/// `header { ... }` wrapped conversion (Java
/// `getActionSourcePrefix`/`Suffix` of
/// `BUTTONCONDACTION`/`CLIPACTIONRECORD`:
/// header + `{` + newline + indent, body,
/// unindent + `}` + newline).
fn wrapped_actions_to_script(bytes: &[u8], version: i32, header: &str) -> Option<String> {
    let mut writer = GraphTextWriter::new();
    writer.append(header);
    writer.append("{");
    writer.new_line();
    writer.indent();
    if !append_actions(&mut writer, bytes, version, false, false, "-") {
        return None;
    }
    writer.unindent();
    writer.append("}");
    writer.new_line();
    Some(writer.as_str().to_string())
}

/// DefineButton (v1) button actions (Java
/// `XFLConverter.java:1847-1855`: the writer
/// emits `on(press){\r\n` + converted
/// `ButtonAction` + `}`; ButtonAction's own
/// prefix/suffix are identity,
/// `ButtonAction.java:152-160`).
#[must_use]
pub fn button1_actionscript(bytes: &[u8], version: i32) -> Option<String> {
    let script = actions_to_script(bytes, version, false, false, "-")?;
    Some(format!("on(press){{\r\n{script}}}"))
}

/// DefineButton2 cond actions (Java
/// `XFLConverter.java:1856-1869`: each
/// `BUTTONCONDACTION` converted in order,
/// prefix from its condition header).
#[must_use]
pub fn button2_actionscript(actions: &[ButtonCondAction], version: i32) -> Option<String> {
    let mut out = String::new();
    for action in actions {
        let bytes = action.action_bytes.get_range_data();
        if let Some(script) = wrapped_actions_to_script(&bytes, version, &action.header()) {
            out.push_str(&script);
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

/// Placement clip actions (Java
/// `XFLConverter.java:1871-1885`: each
/// `CLIPACTIONRECORD` converted with its
/// event-flags header; records consumed by AS2
/// component analysis are skipped upstream —
/// that analysis is the documented sibling seam,
/// so no record is consumed here).
#[must_use]
pub fn clip_actionscript(clip_actions: &ClipActions, version: i32) -> Option<String> {
    let mut out = String::new();
    for record in clip_actions.records(version) {
        if let Some(script) = wrapped_actions_to_script(
            &record.action_bytes.get_range_data(),
            version,
            &record
                .event_flags
                .get_header(record.key_code.unwrap_or(0), false),
        ) {
            out.push_str(&script);
        }
    }
    if out.is_empty() { None } else { Some(out) }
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

/// Button + clip instance scripts for one placed
/// character (Java convertSymbolInstance
/// `<Actionscript>` children,
/// `XFLConverter.java:1847-1885`): button actions
/// from the placed button tag, clip-event actions
/// from the placement's clip actions when present.
#[must_use]
pub fn instance_actionscripts(
    tag: &ResolvedTag,
    clip_actions: Option<&ClipActions>,
    version: i32,
) -> (Option<String>, Option<String>) {
    let button = match tag {
        ResolvedTag::DefineButton(button) => {
            let bytes = button.action_bytes.get_range_data();
            button1_actionscript(&bytes, version)
        }
        ResolvedTag::DefineButton2(button) => button2_actionscript(&button.actions, version),
        _ => None,
    };
    let clip = clip_actions.and_then(|actions| clip_actionscript(actions, version));
    (button, clip)
}

/// AS1/2 class script files for empty sprites
/// (Java `XFLConverter.java:6325-6360`: for each
/// `DoInitAction` whose sprite has no tags,
/// convert and write `scripts/<path>.as` under
/// the stripped `__Packages.` export-name path).
/// Bundled AS2 characters are skipped upstream;
/// the port bundled set is empty until AS2
/// registration matching lands (documented seam).
/// Repeated tags for one path overwrite, as the
/// Java `writeFile` per tag does.
#[must_use]
pub fn as2_class_scripts<S: std::hash::BuildHasher>(
    swf: &Swf,
    bundled: &std::collections::HashSet<i32, S>,
) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    for tag in &swf.tags {
        let ResolvedTag::DoInitAction(dia) = tag else {
            continue;
        };
        if bundled.contains(&dia.sprite_id) {
            continue;
        }
        let Some(ResolvedTag::DefineSprite(sprite)) = swf.get_character(dia.sprite_id) else {
            continue;
        };
        if !sprite.sub_tags.is_empty() {
            continue;
        }
        let export_name = swf
            .get_export_name(dia.sprite_id)
            .unwrap_or_else(|| "_unk_".to_string());
        let needs_detection = export_name.starts_with("__Packages.");
        let bytes = dia.action_bytes.get_range_data();
        let Some(script) =
            actions_to_script(&bytes, swf.version, true, needs_detection, &dia.script_name)
        else {
            continue;
        };
        let exp_path = export_name
            .strip_prefix("__Packages.")
            .unwrap_or(&export_name)
            .replace('.', "/");
        let rel = format!("scripts/{exp_path}.as");
        if let Some(existing) = out.iter_mut().find(|(path, _)| *path == rel) {
            existing.1 = script.into_bytes();
        } else {
            out.push((rel, script.into_bytes()));
        }
    }
    out
}
