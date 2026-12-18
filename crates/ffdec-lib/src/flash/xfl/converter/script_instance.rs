// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS1/2 button/clip/initclip instance scripts
//! for XFL export (split from `script` for the
//! layout gate; FLEX-256): Java
//! `XFLConverter` convertSymbolInstance /
//! initclip / AS2-class-script conversions over
//! the `script::actions_to_script` seam.

use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::button_cond_action::ButtonCondAction;
use crate::flash::types::clip_actions::ClipActions;

use super::script::{actions_to_script, wrapped_actions_to_script};

/// DefineButton (v1) button actions (Java
/// `XFLConverter.java:1847-1855`: the writer
/// emits `on(press){\r\n` + converted
/// `ButtonAction` + `}`; ButtonAction's own
/// prefix/suffix are identity,
/// `ButtonAction.java:152-160`).
#[must_use]
pub fn button1_actionscript(bytes: &[u8], version: i32, deobfuscation_mode: i32) -> Option<String> {
    let script = actions_to_script(bytes, version, false, false, "-", deobfuscation_mode)?;
    Some(format!("on(press){{\r\n{script}}}"))
}

/// DefineButton2 cond actions (Java
/// `XFLConverter.java:1856-1869`: each
/// `BUTTONCONDACTION` converted in order,
/// prefix from its condition header).
#[must_use]
pub fn button2_actionscript(
    actions: &[ButtonCondAction],
    version: i32,
    deobfuscation_mode: i32,
) -> Option<String> {
    let mut out = String::new();
    for action in actions {
        let bytes = action.action_bytes.get_range_data();
        if let Some(script) =
            wrapped_actions_to_script(&bytes, version, &action.header(), deobfuscation_mode)
        {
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
pub fn clip_actionscript(
    clip_actions: &ClipActions,
    version: i32,
    deobfuscation_mode: i32,
) -> Option<String> {
    let mut out = String::new();
    for record in clip_actions.records(version) {
        if let Some(script) = wrapped_actions_to_script(
            &record.action_bytes.get_range_data(),
            version,
            &record
                .event_flags
                .get_header(record.key_code.unwrap_or(0), false),
            deobfuscation_mode,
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
pub fn initclip_script(swf: &Swf, sprite_id: i32, deobfuscation_mode: i32) -> String {
    let needs_detection = swf
        .get_export_name(sprite_id)
        .is_some_and(|name| name.starts_with("__Packages."));
    let mut out = String::new();
    for tag in &swf.tags {
        if let ResolvedTag::DoInitAction(dia) = tag
            && dia.sprite_id == sprite_id
        {
            let bytes = dia.action_bytes.get_range_data();
            if let Some(script) = actions_to_script(
                &bytes,
                swf.version,
                true,
                needs_detection,
                &dia.script_name,
                deobfuscation_mode,
            ) {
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
    deobfuscation_mode: i32,
) -> (Option<String>, Option<String>) {
    let button = match tag {
        ResolvedTag::DefineButton(button) => {
            let bytes = button.action_bytes.get_range_data();
            button1_actionscript(&bytes, version, deobfuscation_mode)
        }
        ResolvedTag::DefineButton2(button) => {
            button2_actionscript(&button.actions, version, deobfuscation_mode)
        }
        _ => None,
    };
    let clip =
        clip_actions.and_then(|actions| clip_actionscript(actions, version, deobfuscation_mode));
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
    deobfuscation_mode: i32,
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
        let Some(script) = actions_to_script(
            &bytes,
            swf.version,
            true,
            needs_detection,
            &dia.script_name,
            deobfuscation_mode,
        ) else {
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
