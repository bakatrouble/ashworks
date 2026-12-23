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

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Method, MethodBody, Script};
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::types::method_body::decompile_bodies_sequential;
use ffdec_lib::ir::final_process::process_if_gotos_phase2::contains_command_list;
use ffdec_lib::ir::final_process::process_if_gotos_phase2::process_if_gotos2;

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
fn goto_root() -> Vec<ffdec_lib::ir::Stmt> {
    use ffdec_lib::ir::{Expr, ExprKind, Lit, Stmt};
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
    let ffdec_lib::ir::Stmt::If { then_, .. } = &root[0] else {
        panic!("if kept at root[0]");
    };
    assert!(
        matches!(then_.first(), Some(ffdec_lib::ir::Stmt::Goto { .. })),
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
