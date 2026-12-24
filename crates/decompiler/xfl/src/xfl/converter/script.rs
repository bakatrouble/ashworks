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
//!   and the script text is omitted instead. A
//!   conversion failing by panic (the graph
//!   engine's `ConvertException` signalling for
//!   malformed constructs) takes the same `None`
//!   channel, mirroring Java's per-script catch in
//!   `actionsToSource` (`Action.java:1030`).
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
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use ffdec_avm1::action::action_graph::translate::TranslateViaGraphParams;
use ffdec_avm1::action::action_graph::translate::translate_via_graph;
use ffdec_avm1::action::cleaners::clean_actions::actions_to_tree;
use ffdec_avm1::action::deobfuscation::ActionDeobfuscator;
use ffdec_avm1::action::reader::entry::{
    read_action_list_from_bytes, read_action_list_from_bytes_with_mode,
};
use ffdec_graph::ir::convert::finish_action_tree;
use ffdec_graph::ir::lower::indent_lines;
use ffdec_graph::ir::lower_as2::body_source;
use ffdec_graph::ir::names::PrintCtx;
use ffdec_graph::model::local_data::LocalDataParts;
use ffdec_swf::tags::do_action_tag::DoActionTag;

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
    append_actions(
        bytes,
        version,
        inside_do_init_action,
        needs_detection,
        path,
        deobfuscation_mode,
    )
}

/// Parses, cleans, translates and renders action
/// bytes to source text (Java `actionsToSource`
/// render step); `None` on conversion failure.
///
/// Java catches every failure of the conversion
/// callable per script (`Action.java:1030`), so one
/// malformed body becomes that script's error
/// comment and the rest of the file still converts.
/// The graph engine's remaining panic paths (e.g.
/// the wait-actions second-pass throw) map to the
/// same `None` channel here instead of aborting
/// the whole file conversion.
fn append_actions(
    bytes: &[u8],
    version: i32,
    inside_do_init_action: bool,
    needs_detection: bool,
    path: &str,
    deobfuscation_mode: i32,
) -> Option<String> {
    catch_unwind(AssertUnwindSafe(|| {
        append_actions_convert(
            bytes,
            version,
            inside_do_init_action,
            needs_detection,
            path,
            deobfuscation_mode,
        )
    }))
    .ok()
    .flatten()
}

/// Conversion proper for [`append_actions`].
fn append_actions_convert(
    bytes: &[u8],
    version: i32,
    inside_do_init_action: bool,
    needs_detection: bool,
    path: &str,
    deobfuscation_mode: i32,
) -> Option<String> {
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
    };
    let (mut tree, captured_final_data) = match actions_to_tree(&params) {
        Ok(pair) => pair,
        Err(failure) => {
            // Single retry with the collected payload,
            // mirroring the detector entry pattern.
            let mut retry = params.clone();
            retry.second_pass_data = Some(failure.data);
            match translate_via_graph(&retry) {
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
        ActionDeobfuscator::new().action_tree_created_stmt(&mut tree);
    }
    let mut local_data = LocalDataParts::new();
    local_data
        .state
        .used_deobfuscations
        .clone_from(&params.used_deobfuscations);
    let body = finish_action_tree(
        tree,
        &local_data.shared,
        &local_data.state,
        captured_final_data.as_ref(),
        version,
    );
    let print_ctx = PrintCtx::from_local_data(
        &local_data.shared,
        &local_data.state,
        ffdec_graph::ir::Dialect::As2,
    );
    Some(body_source(&print_ctx, &body))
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
    // Every body line indented one level (the leading newline
    // makes `indent_lines` prefix the first line too).
    let indented = indent_lines(&format!("\n{body}"), 1);
    Some(format!("{header}{{{indented}\n}}"))
}
