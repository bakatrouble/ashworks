// SPDX-License-Identifier: LGPL-3.0-or-later
//! Minimized regression tests for the corpus graph-builder
//! OOB cluster (..245): synthetic fixtures only.
//!
//! - goto_processing stale list paths (242/244): recorded
//!   `alreadyProcessedBlocks` index paths that no longer
//!   resolve must be skipped, not panic index-out-of-bounds.
//! - make_graph invalid jump targets (243/): the
//!   batch seam runs Java's convert prelude, so `fixJumps`
//!   drops the offending branch before graph building and
//!   the body decompiles (Java `AVM2Code.fixJumps`); direct
//!   `makeGraph` callers still get the typed ConvertException
//!   from the port's `adr2pos` -1 sentinel guard, never a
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
//! - container-end miss: a `DefineFunction` whose declared
//!   body end is not an action boundary fails typed at the
//!   AVM1 translate seam and as `None` at the script seam,
//!   instead of panicking the whole file conversion.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Method, MethodBody, Script};
use ffdec_avm1::action::action::{Action, ActionBase};
use ffdec_avm1::action::action_graph::translate::TranslateViaGraphParams;
use ffdec_avm1::action::action_list::ActionList;
use ffdec_avm1::action::cleaners::actions_to_tree;
use ffdec_avm1::action::special::ActionEnd;
use ffdec_avm1::action::swf4::push::{ActionPush, PushValue};
use ffdec_avm1::action::swf5::field::ActionDefineFunction;
use ffdec_avm1::action::swf5::register::ActionReturn;
use ffdec_avm2::abc::avm2::avm2_code::Avm2Code;
use ffdec_avm2::abc::types::method_body::decompile_bodies_sequential;
use ffdec_graph::ir::final_process::process_if_gotos_phase2::contains_command_list;
use ffdec_graph::ir::final_process::process_if_gotos_phase2::process_if_gotos2;
use ffdec_xfl::xfl::converter::script::actions_to_script;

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
        // Index 0 valid so `markInvalidMultinameOperands`
        // leaves the arg-count fixture's constructprop live
        // (prelude); the arg-count guard test below
        // needs the instruction translated, not prelude-marked.
        multinames: vec![Multiname::QName { ns: 0, name: 0 }],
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

/// Root list: [If(then_=[Label a, ScriptEnd]), Goto a].
/// The blk at path [0,0] ends in an exit item, so a goto
/// targeting "a" moves blk[0..] after the goto (Java
/// `processIfGotos2`).
///  step 6d: IR form (`ir::final_process::process_if_gotos_phase2`).
fn goto_root() -> Vec<ffdec_graph::ir::Stmt> {
    use ffdec_graph::ir::{Expr, ExprKind, Lit, Stmt};
    vec![
        Stmt::If {
            cond: Expr::new(ExprKind::Lit(Lit::Bool(true))),
            then_: vec![Stmt::Label("a".into()), Stmt::ScriptEnd("".into())],
            els: Vec::new(),
            decision_part: None,
            on_true_part: None,
            on_false_part: None,
        },
        Stmt::Goto {
            label: Some("a".into()),
            body: None,
        },
    ]
}

#[test]
fn process_if_gotos2_moves_goto_into_recorded_blk() {
    // Recursion records the blk path itself (Java adds
    // each processed list); the goto handling finds the
    // recorded blk and moves the label tail out after
    // the goto, the goto into the blk. Stale recorded
    // paths (index shifts mid-walk) resolve to `None`
    // and are skipped instead of panicking OOB — the
    // public entry records paths from the live tree, so
    // the stale-preset shape of the legacy test cannot
    // be reproduced through it.
    let mut root = goto_root();
    process_if_gotos2(&mut root);
    let ffdec_graph::ir::Stmt::If { then_, .. } = &root[0] else {
        panic!("if kept at root[0]");
    };
    assert!(
        matches!(then_.first(), Some(ffdec_graph::ir::Stmt::Goto { .. })),
        "goto moved into recursion-recorded blk: {then_:?}"
    );
}

#[test]
fn contains_command_list_tolerates_stale_paths() {
    let root = goto_root();
    assert!(
        !contains_command_list(&root, &[9, 0], 0, &[]),
        "stale start path contains nothing"
    );
    assert!(
        !contains_command_list(&root, &[0, 9], 0, &[0, 0]),
        "stale sub path contains nothing"
    );
    assert!(
        contains_command_list(&root, &[], 0, &[]),
        "root contains itself"
    );
}

#[test]
fn invalid_jump_target_dropped_by_fixjumps() {
    // iftrue +2 (target address 6, past the 5-byte code end
    // and not an instruction boundary), returnvoid. Java's
    // `fixJumps` (AVM2Code.java:3438) ignores/removes the
    // branch in the convert prelude, so the body decompiles
    //; pre-prelude the seam failed it whole with
    // "invalid jump target position -1".
    let code = vec![0x11, 0x02, 0x00, 0x00, 0x47];
    let result = decompile_single(code, 2);
    assert!(
        result.starts_with("ok"),
        "invalid-target branch dropped by fixJumps, body decompiles, got: {result}"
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

/// `Push "<text>"` action (content length per the
/// push-register cleaner test helper shape).
fn str_push(text: &str) -> Box<dyn Action> {
    let values = vec![PushValue::Str(text.to_string())];
    let content: i32 = values.iter().map(PushValue::content_bytes_length).sum();
    Box::new(ActionPush {
        base: ActionBase::new(0x96, content, "UTF-8"),
        values: Rc::from(values),
        replacement: None,
        constant_pool: None,
    })
}

/// `DefineFunction "f"(code_size) { Push "in"; Return }
/// Push "o"; End` with cumulative addresses (DF header
/// 9 bytes: opcode + length + "f" content of 6).
fn df_shape(code_size: i32) -> ActionList {
    let mut df = ActionDefineFunction::new("f", Vec::new(), code_size, "UTF-8");
    df.base.action_length = 6;
    let mut actions: Vec<Box<dyn Action>> = vec![
        Box::new(df),
        str_push("in"),
        Box::new(ActionReturn::new()),
        str_push("o"),
        Box::new(ActionEnd::new()),
    ];
    let mut address: i64 = 0;
    for action in &mut actions {
        action.set_address(address);
        address += i64::from(action.get_total_action_length());
    }
    ActionList {
        actions,
        charset: "UTF-8".to_string(),
        version: 5,
        deobfuscation_mode: 0,
        file_data: Vec::new(),
    }
}

fn translate_params(list: ActionList) -> TranslateViaGraphParams {
    TranslateViaGraphParams {
        used_deobfuscations: HashSet::new(),
        needs_uninitialized_class_fields_detection: false,
        uninitialized_class_traits: HashMap::new(),
        second_pass_data: None,
        inside_do_init_action: false,
        inside_function: false,
        register_names: Rc::new(RefCell::new(HashMap::new())),
        variables: Rc::new(RefCell::new(HashMap::new())),
        functions: Rc::new(RefCell::new(HashMap::new())),
        code: Rc::new(RefCell::new(list.actions)),
        version: 5,
        static_operation: 0,
        path: "test".to_string(),
        charset: "UTF-8".to_string(),
        start_ip: 0,
        register_usage: None,
        complete_code: None,
    }
}

#[test]
fn define_function_bad_container_size_is_typed_failure() {
    // The DF declares a 1-byte body, but the body's first
    // action (Push "in", 7 bytes at body start 9) spans past
    // the declared end (10): no action starts at 10, so the
    // graph builder's container-end `adr2pos` lookup misses
    // and the graph engine panics with its typed
    // `ConvertException:` signal. The AVM1 translate
    // boundary maps that panic to the typed failure result
    // instead of aborting the conversion. The well-formed
    // twin (codeSize = Push 7 + Return 1 = 8, end 17 = the
    // following Push) still translates.
    let bad = df_shape(1);
    assert!(
        actions_to_tree(&translate_params(bad)).is_err(),
        "malformed container size must fail typed, not panic"
    );
    let good = df_shape(8);
    assert!(
        actions_to_tree(&translate_params(good)).is_ok(),
        "well-formed container still translates"
    );
}

#[test]
fn actions_to_script_malformed_container_returns_none() {
    // Minimized corpus body (reader list ends with a
    // DefineFunction of header 13 and declared body size 1
    // whose body is a lone End renumbered to a 5-byte
    // deobfuscate jump, so the container end lands inside
    // that jump). The script seam must fail this script
    // typed (`None`) instead of panicking, and a following
    // well-formed script still converts.
    let bad: [u8; 70] = [
        0x89, 0x06, 0x00, 0xd5, 0x48, 0x8f, 0x02, 0x03, 0x00, 0x96, 0x02, 0x00, 0x05, 0x00, 0x9d,
        0x02, 0x00, 0x05, 0x00, 0x88, 0x01, 0x02, 0x03, 0x00, 0x96, 0x02, 0x00, 0x05, 0x00, 0x9d,
        0x05, 0x00, 0x96, 0x02, 0x00, 0x05, 0x00, 0x9d, 0x02, 0x00, 0x05, 0x00, 0x99, 0x02, 0x00,
        0x0e, 0x00, 0x88, 0x07, 0x00, 0x01, 0x00, 0x02, 0x01, 0x00, 0x01, 0x00, 0x9b, 0x9d, 0x02,
        0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00,
    ];
    assert!(
        actions_to_script(&bad, 8, false, false, "-", 0).is_none(),
        "malformed container body must fail typed (None), not panic"
    );
    let good: [u8; 7] = [0x96, 0x03, 0x00, 0x00, b'o', 0x00, 0x00];
    assert!(
        actions_to_script(&good, 8, false, false, "-", 0).is_some(),
        "well-formed script still converts after a malformed one"
    );
}
