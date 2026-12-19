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
use crate::flash::action::deobfuscation::ActionDeobfuscator;
use crate::flash::action::reader::entry::{
    read_action_list_from_bytes, read_action_list_from_bytes_with_mode,
};
use crate::flash::tags::do_action_tag::DoActionTag;
use crate::graph::model::local_data::LocalData;
use crate::ir::names::PrintCtx;
use crate::ir::tokens::{as2_body_tokens, as2_tokens_to_string};
use genco::quote;
use genco_as2::Tokens;

/// AS1/2 frame action tags -> source text
/// (Java `convertActionScript12(da)` per
/// `DoActionTag`, concatenated in tag order by
/// the caller-visible result here).
/// `deobfuscation_mode` is the Java
/// `ActionListReader` mode (1 when
/// `Configuration.autoDeobfuscate`, SWF.java
/// `getCachedActionList` :5037); 0 = off.
#[must_use]
pub fn action_script12(
    actions: &[DoActionTag],
    version: i32,
    deobfuscation_mode: i32,
) -> Option<String> {
    let mut out = String::new();
    for tag in actions {
        let bytes = tag.action_bytes.get_range_data();
        let script = actions_to_script(
            &bytes,
            version,
            false,
            false,
            &tag.script_name,
            deobfuscation_mode,
        )?;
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
    deobfuscation_mode: i32,
) -> Option<String> {
    actions_to_script(
        bytes,
        version,
        inside_do_init_action,
        false,
        "-",
        deobfuscation_mode,
    )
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
    deobfuscation_mode: i32,
) -> Option<String> {
    let tokens = append_actions(
        bytes,
        version,
        inside_do_init_action,
        needs_detection,
        path,
        deobfuscation_mode,
    )?;
    Some(as2_tokens_to_string(&tokens))
}

/// Parses, cleans, translates and renders action
/// bytes into an existing writer (Java
/// `actionsToSource` render step); `false` on
/// conversion failure.
fn append_actions(
    bytes: &[u8],
    version: i32,
    inside_do_init_action: bool,
    needs_detection: bool,
    path: &str,
    deobfuscation_mode: i32,
) -> Option<Tokens> {
    // Java: SWF.getCachedActionList feeds
    // `deobfuscationMode` (1 under
    // autoDeobfuscate) into the reader, which
    // runs the boolean-context read +
    // ActionDeobfuscator.actionListParsed.
    let list = if deobfuscation_mode == 1 {
        read_action_list_from_bytes_with_mode(bytes, version, 1)
    } else {
        read_action_list_from_bytes(bytes, version)
    };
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
        // FLEX-282 AS2 seam: DoInitAction translations
        // keep the legacy in-translate final_process
        // until the class detector runs on the IR path
        // (detector input order); all other scripts skip
        // it and run the IR AS2 final process at the
        // conversion boundary.
        skip_final_process: !inside_do_init_action,
    };
    let (mut tree, captured_final_data) = match actions_to_tree(&params) {
        Ok(pair) => pair,
        Err(failure) => {
            // Single retry with the collected payload,
            // mirroring the detector entry pattern.
            let mut retry = params.clone();
            retry.second_pass_data = Some(failure.data);
            match crate::flash::action::action_graph::translate::translate_via_graph(&retry) {
                Ok(pair) => pair,
                Err(_) => return None,
            }
        }
    };
    // Java Action.actionsToSource:1020-1022:
    // under autoDeobfuscate the tree hook
    // (leading-false-push strip) runs after
    // actionsToTree. The upstream plugin fire
    // just before it is a no-op in the port
    // (no listeners registered).
    if deobfuscation_mode == 1 {
        ActionDeobfuscator::new().action_tree_created(&mut tree);
    }
    let mut local_data = LocalData::new();
    local_data
        .used_deobfuscations
        .clone_from(&params.used_deobfuscations);
    let body = crate::ir::convert::convert_actions_body(
        &tree,
        &local_data,
        captured_final_data.as_ref(),
        version,
    );
    let print_ctx = PrintCtx::from_local_data(&local_data, crate::ir::Dialect::As2);
    Some(as2_body_tokens(&print_ctx, &body))
}

/// `header { ... }` wrapped conversion (Java
/// `getActionSourcePrefix`/`Suffix` of
/// `BUTTONCONDACTION`/`CLIPACTIONRECORD`:
/// header + `{` + newline + indent, body,
/// unindent + `}` + newline).
pub(super) fn wrapped_actions_to_script(
    bytes: &[u8],
    version: i32,
    header: &str,
    deobfuscation_mode: i32,
) -> Option<String> {
    let body = append_actions(bytes, version, false, false, "-", deobfuscation_mode)?;
    let mut out = Tokens::new();
    out.append(quote!($header));
    out.append("{");
    out.indent();
    out.append(body);
    out.unindent();
    out.append("}");
    out.push();
    Some(as2_tokens_to_string(&out))
}
