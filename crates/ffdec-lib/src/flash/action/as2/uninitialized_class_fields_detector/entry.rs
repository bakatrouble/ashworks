// SPDX-License-Identifier: LGPL-3.0-or-later
//! SWF entry of `UninitializedClassFieldsDetector`
//! (Java `calculateAs2UninitializedClassTraits`): script
//! enumeration is narrowed to top-level DoInitAction /
//! DoAction tags (see the module doc); trees are produced
//! through the same translate path as the decompiler.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::flash::action::action_graph::translate::{TranslateViaGraphParams, translate_via_graph};
use crate::flash::action::action_local_data::UninitializedClassTraits;
use crate::flash::action::as2::action_script2_classes::ActionScript2Classes;
use crate::flash::action::as2::trait_::Trait;
use crate::flash::action::reader::read_action_list_from_bytes;
use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;

use super::scan::{register_packages_tree, scan_static_assignments, scan_this_assignments};
use super::{ClassInheritanceMap, ClassTraitsMap, TraitAccumulator, natural_compare};

struct ScriptEntry {
    is_do_init: bool,
    export_name: Option<String>,
    tree: Option<Vec<crate::ir::Stmt>>,
}

/// Whether the SWF is AS3 (Java `SWF.isAS3` evaluated over
/// the ported tag data: FileAttributes.as3 flag, else any
/// ABC tag).
fn swf_is_as3(swf: &Swf) -> bool {
    let mut has_file_attributes = false;
    let mut as3_flag = false;
    let mut has_abc = false;
    for tag in &swf.tags {
        match tag {
            ResolvedTag::FileAttributes(attrs) => {
                has_file_attributes = true;
                as3_flag = attrs.action_script3;
            }
            ResolvedTag::DoAbc(_) | ResolvedTag::DoAbc2(_) => {
                has_abc = true;
            }
            _ => {}
        }
    }
    (has_file_attributes && as3_flag) || (!has_file_attributes && has_abc)
}

/// Character id to export (class) name from SymbolClass
/// tags, first registration winning (Java
/// `getCharacter(id).getExportName()` source).
fn export_names_by_character(swf: &Swf) -> HashMap<i32, String> {
    let mut result: HashMap<i32, String> = HashMap::new();
    for tag in &swf.tags {
        if let ResolvedTag::SymbolClass(symbol) = tag {
            for (id, name) in symbol.tags.iter().zip(&symbol.names) {
                result.entry(*id).or_insert_with(|| name.clone());
            }
        }
    }
    result
}

fn enumerate_scripts(swf: &Swf) -> Vec<ScriptEntry> {
    let export_names = export_names_by_character(swf);
    let mut scripts: Vec<ScriptEntry> = Vec::new();
    for tag in &swf.tags {
        match tag {
            ResolvedTag::DoInitAction(doi) => {
                scripts.push(ScriptEntry {
                    is_do_init: true,
                    export_name: export_names.get(&doi.sprite_id).cloned(),
                    tree: None,
                });
            }
            ResolvedTag::DoAction(_) => {
                scripts.push(ScriptEntry {
                    is_do_init: false,
                    export_name: None,
                    tree: None,
                });
            }
            _ => {}
        }
    }
    scripts
}

/// Translates one script's actions to a tree (Java
/// `ASMSource.getActionsToTree`; failures yield an empty
/// tree as upstream's catch-all).
fn script_tree(swf: &Swf, entry: &ScriptEntry, tag_index: usize) -> Vec<crate::ir::Stmt> {
    let actions = match &swf.tags[tag_index] {
        ResolvedTag::DoInitAction(doi) => {
            read_action_list_from_bytes(&doi.action_bytes.get_range_data(), swf.version)
        }
        ResolvedTag::DoAction(doa) => {
            read_action_list_from_bytes(&doa.action_bytes.get_range_data(), swf.version)
        }
        _ => return Vec::new(),
    };
    let params = TranslateViaGraphParams {
        used_deobfuscations: HashSet::new(),
        needs_uninitialized_class_fields_detection: false,
        uninitialized_class_traits: HashMap::new(),
        second_pass_data: None,
        inside_do_init_action: entry.is_do_init,
        inside_function: false,
        register_names: Rc::new(RefCell::new(HashMap::new())),
        variables: Rc::new(RefCell::new(HashMap::new())),
        functions: Rc::new(RefCell::new(HashMap::new())),
        code: Rc::new(RefCell::new(actions.actions)),
        version: swf.version,
        static_operation: 0,
        path: String::new(),
        charset: actions.charset.clone(),
        start_ip: 0,
        register_usage: None,
        complete_code: None,
    };
    match translate_via_graph(&params) {
        Ok((ret, _captured)) => ret,
        Err(failure) => {
            let mut retry = params.clone();
            retry.second_pass_data = Some(failure.data);
            translate_via_graph(&retry)
                .ok()
                .map_or_else(Vec::new, |(ret, _captured)| ret)
        }
    }
}

/// Tag index of the n-th enumerated script (scripts are
/// enumerated in tag order).
fn script_tag_indices(swf: &Swf) -> Vec<usize> {
    swf.tags
        .iter()
        .enumerate()
        .filter_map(|(index, tag)| match tag {
            ResolvedTag::DoInitAction(_) | ResolvedTag::DoAction(_) => Some(index),
            _ => None,
        })
        .collect()
}

/// Calculation driver (Java
/// `calculateAs2UninitializedClassTraits` body without
/// the parallel-stream/cancellation plumbing).
pub(super) fn calculate(swf: &Swf) -> UninitializedClassTraits {
    if swf_is_as3(swf) {
        return HashMap::new();
    }
    let tag_indices = script_tag_indices(swf);
    let mut scripts = enumerate_scripts(swf);

    let mut class_traits: ClassTraitsMap = ActionScript2Classes::get_class_to_traits()
        .into_iter()
        .map(|(class_name, traits)| (class_name, traits.into_iter().collect()))
        .collect();
    let mut class_inheritance: ClassInheritanceMap = ActionScript2Classes::get_class_inheritance();
    let mut result_instance: TraitAccumulator = HashMap::new();
    let mut result_static: TraitAccumulator = HashMap::new();

    // Phase 1: register __Packages.* DoInitAction scripts.
    for (script_pos, script) in scripts.iter_mut().enumerate() {
        let is_package = script.is_do_init
            && script
                .export_name
                .as_deref()
                .is_some_and(|name| name.starts_with("__Packages."));
        if !is_package {
            continue;
        }
        let tree = script_tree(swf, script, tag_indices[script_pos]);
        register_packages_tree(&tree, &mut class_traits, &mut class_inheritance);
        script.tree = Some(tree);
    }
    // Phase 1: this.x assignments inside class bodies.
    for script in &scripts {
        if let Some(tree) = &script.tree {
            scan_this_assignments(
                tree,
                &class_traits,
                &class_inheritance,
                &mut result_instance,
            );
        }
    }

    complete_inheritance(&mut class_inheritance);

    // Phase 2: static ClassName.x usages in every script
    // (phase-1 trees are reused from the cache, as
    // upstream).
    for (script_pos, script) in scripts.iter_mut().enumerate() {
        if script.tree.is_none() {
            script.tree = Some(script_tree(swf, script, tag_indices[script_pos]));
        }
        if let Some(tree) = &script.tree {
            scan_static_assignments(
                tree,
                &class_traits,
                &class_inheritance,
                &result_instance,
                &mut result_static,
            );
        }
    }

    // Merge instance then static (Java LinkedHashMap
    // order; per-class entries natural-order sorted).
    let mut result: UninitializedClassTraits = HashMap::new();
    for (class_name, traits) in &result_instance {
        insert_sorted(&mut result, class_name, traits);
    }
    for (class_name, traits) in &result_static {
        insert_sorted(&mut result, class_name, traits);
    }
    result
}

fn insert_sorted(
    result: &mut UninitializedClassTraits,
    class_name: &str,
    traits: &[(String, Rc<dyn Trait>)],
) {
    let entry = result.entry(class_name.to_string()).or_default();
    let mut sorted: Vec<&(String, Rc<dyn Trait>)> = traits.iter().collect();
    sorted.sort_by(|a, b| natural_compare(&a.0, &b.0));
    for (name, trait_) in sorted {
        entry.insert(name.clone(), trait_.clone());
    }
}

/// Completes the inheritance tree (Java live-index loop:
/// appended grandparents are visited too).
fn complete_inheritance(class_inheritance: &mut ClassInheritanceMap) {
    let class_names: Vec<String> = class_inheritance.keys().cloned().collect();
    for class_name in class_names {
        let mut i = 0;
        while i < class_inheritance.get(&class_name).map_or(0, Vec::len) {
            let parent = class_inheritance[&class_name][i].clone();
            if let Some(grandparents) = class_inheritance.get(&parent).cloned() {
                let parents = class_inheritance.entry(class_name.clone()).or_default();
                for grandparent in grandparents {
                    if !parents.contains(&grandparent) {
                        parents.push(grandparent);
                    }
                }
            }
            i += 1;
        }
    }
}
