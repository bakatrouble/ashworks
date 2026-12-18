// SPDX-License-Identifier: LGPL-3.0-or-later
//! Minimized regression tests for the corpus graph-builder
//! OOB cluster (FLEX-242..245): synthetic fixtures only.
//!
//! - goto_processing stale list paths (242/244): recorded
//!   `alreadyProcessedBlocks` index paths that no longer
//!   resolve must be skipped, not panic index-out-of-bounds.
//! - make_graph invalid jump targets (243): the port's
//!   `adr2pos` -1 sentinel becomes a typed ConvertException
//!   body failure (Java throws ConvertException), never a
//!   raw `visited[ip]` OOB panic.
//! - lookupswitch decode scan (243 timeout chain): a huge
//!   case_count must be rejected by the total-bytes bound
//!   without walking the hash map per claimed case byte.
//! - arg-count loops (243 timeout chain): a constructprop
//!   arg count above the body max_stack fails typed instead
//!   of looping unboundedly popping the operand stack.
//! - scope index (245): getscopeobject with an out-of-range
//!   index degrades to an undefined item instead of
//!   aborting the body.

use abc::constant_pool::ConstantPool;
use abc::structured::{Abc, Method, MethodBody, Script};
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::types::method_body::decompile_bodies_sequential;
use ffdec_lib::graph::graph::Graph;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::goto_item::GotoItem;
use ffdec_lib::graph::model::if_item::IfItem;
use ffdec_lib::graph::model::label_item::LabelItem;
use ffdec_lib::graph::model::script_end_item::ScriptEndItem;
use ffdec_lib::graph::model::true_item::TrueItem;

/// Encodes a u30 operand (little-endian 7-bit groups).
fn u30(mut value: u32) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
    out
}

/// One-body ABC over an empty-ish pool; `max_stack` is the
/// body's declared operand-stack bound.
fn single_body_abc(code: Vec<u8>, max_stack: u32) -> Abc {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![b"".to_vec(), b"void".to_vec()],
        namespaces: vec![(0, 0)],
        ns_sets: vec![vec![0]],
        multinames: vec![],
    };
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![Method {
            return_type: 1,
            params: vec![],
            name: 1,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        }],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![],
        }],
        bodies: vec![MethodBody {
            method: 0,
            max_stack,
            max_locals: 1,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code,
            exceptions: vec![],
            traits: vec![],
        }],
    }
}

fn decompile_single(code: Vec<u8>, max_stack: u32) -> String {
    let abc = single_body_abc(code, max_stack);
    let outcomes = decompile_bodies_sequential(&abc, &[0]);
    match &outcomes[0].failure {
        Some(failure) => failure.to_string(),
        None => format!("ok items={}", outcomes[0].item_count),
    }
}

fn true_box() -> Box<dyn GraphTargetItem> {
    Box::new(TrueItem::new(None, None, None))
}

/// Root list: [If(on_true=[Label a, ScriptEnd]), Goto a].
/// The blk at path [0,0] ends in an exit item, so a goto
/// targeting "a" moves blk[0..] after the goto (Java
/// `processIfGotos2`).
fn goto_root() -> Vec<Box<dyn GraphTargetItem>> {
    let ifi = IfItem::new(
        None,
        None,
        None,
        true_box(),
        vec![
            Box::new(LabelItem::new(None, None, None, "a".to_string())),
            Box::new(ScriptEndItem::new(None)),
        ],
        Vec::new(),
    );
    vec![
        Box::new(ifi),
        Box::new(GotoItem::new(None, None, None, Some("a".to_string()))),
    ]
}

#[test]
fn process_if_gotos2_skips_stale_recorded_paths() {
    let mut root = goto_root();
    // Stale paths first: item index OOB, sub index OOB, and
    // a path through the non-block GotoItem at root[1].
    // Pre-fix the first stale path panicked
    // `index out of bounds: the len is 2 but the index is 9`
    // at list resolution (goto_processing.rs:39).
    let mut already: Vec<Vec<usize>> = vec![vec![9, 0], vec![0, 9], vec![1, 0], vec![0, 0]];
    let mut all_gotos: Vec<GotoItem> = Vec::new();
    Graph::process_if_gotos2(&mut already, &mut all_gotos, &mut root);
    // The valid blk was still processed: the goto moved
    // into the if's on_true list.
    let ifi = root[0]
        .as_any()
        .downcast_ref::<IfItem>()
        .expect("if kept at root[0]");
    assert!(
        ifi.on_true
            .first()
            .is_some_and(|item| item.as_any().downcast_ref::<GotoItem>().is_some()),
        "goto moved into blk: {:?}",
        ifi.on_true
    );
}

#[test]
fn process_if_gotos2_stale_entries_before_recorded_blk() {
    // Only stale paths are preset; recursion into the if
    // subs records the blk path itself (Java adds each
    // processed list), appended after the stale entries.
    // The goto handling must skip the stale entries and
    // still find the recorded blk.
    let mut root = goto_root();
    let mut already: Vec<Vec<usize>> = vec![vec![9, 0], vec![0, 9]];
    let mut all_gotos: Vec<GotoItem> = Vec::new();
    Graph::process_if_gotos2(&mut already, &mut all_gotos, &mut root);
    let ifi = root[0]
        .as_any()
        .downcast_ref::<IfItem>()
        .expect("if kept at root[0]");
    assert!(
        ifi.on_true
            .first()
            .is_some_and(|item| item.as_any().downcast_ref::<GotoItem>().is_some()),
        "goto moved into recursion-recorded blk: {:?}",
        ifi.on_true
    );
}

#[test]
fn contains_command_list_tolerates_stale_paths() {
    let root = goto_root();
    assert!(
        !Graph::contains_command_list(&root, &[9, 0], 0, &[]),
        "stale start path contains nothing"
    );
    assert!(
        !Graph::contains_command_list(&root, &[0, 9], 0, &[0, 0]),
        "stale sub path contains nothing"
    );
    assert!(
        Graph::contains_command_list(&root, &[], 0, &[]),
        "root contains itself"
    );
}

#[test]
fn invalid_jump_target_is_typed_convert_exception() {
    // iftrue +2 (target address 6, past the 5-byte code end
    // and not an instruction boundary), returnvoid.
    let code = vec![0x11, 0x02, 0x00, 0x00, 0x47];
    let result = decompile_single(code, 2);
    assert!(
        result.contains("ConvertException: invalid jump target position -1"),
        "typed failure expected, got: {result}"
    );
    assert!(
        !result.contains("index out of bounds"),
        "no raw OOB panic text: {result}"
    );
}

#[test]
fn lookupswitch_huge_case_count_decodes_without_hang() {
    // lookupswitch default=0, case_count=100_000_000: the
    // claimed case table cannot fit the 10 code bytes, so
    // the switch is invalid and decoding finishes at once.
    // Pre-fix the occupied-position scan walked
    // ~3*case_count hash-map probes (effectively hanging).
    let mut code = vec![0x1b, 0x00, 0x00, 0x00];
    code.extend(u30(100_000_000));
    code.push(0x47);
    let decoded = Avm2Code::from_code_bytes(&code, None);
    assert!(
        decoded.code.iter().all(|ins| ins.definition.code != 0x1b),
        "garbage switch rejected (no lookupswitch instruction decoded): {:?}",
        decoded
            .code
            .iter()
            .map(|ins| ins.definition.code)
            .collect::<Vec<_>>()
    );
}

#[test]
fn constructprop_arg_count_above_max_stack_is_typed() {
    // constructprop multiname=0 arg_count=9999, returnvoid.
    // The body declares max_stack=2, so 9999 arguments can
    // never be on the operand stack: typed failure instead
    // of an unbounded pop loop.
    let mut code = vec![0x4a];
    code.extend(u30(0));
    code.extend(u30(9999));
    code.push(0x47);
    let result = decompile_single(code, 2);
    assert!(
        result.contains("ConvertException: arg count 9999 exceeds body max stack 2"),
        "typed failure expected, got: {result}"
    );
}

#[test]
fn getscopeobject_out_of_range_degrades_to_undefined() {
    // getscopeobject 5 (no scopes pushed), pop, returnvoid.
    // Pre-fix: body failure "scope object index in local
    // scope stack". Post-fix the operand is an undefined
    // item and the body decompiles.
    let result = decompile_single(vec![0x65, 0x05, 0x29, 0x47], 2);
    assert!(
        result.starts_with("ok"),
        "body decompiles with undefined scope operand, got: {result}"
    );
}
