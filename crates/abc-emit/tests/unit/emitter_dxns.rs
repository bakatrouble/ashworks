//! `default xml namespace` flags and ctor propagation: a directive
//! in a method sets `SET_DXNS` on that method; the last directive in
//! members declared before an explicit ctor also lands in the ctor
//! (flag + `dxnslate` sequence) unless the ctor body sets its own.

use super::emitter_fixtures::{op_sequence, ruffle_abc};
use ash_abc_emit::Emitter;

fn emit_debug(src: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

/// `(SET_DXNS?, dxnslate count)` for method `name` (`Main/f`) in `bytes`.
fn dxns_state(bytes: &[u8], name: &str) -> (bool, usize) {
    use swf::avm2::types::MethodFlags;
    let file = ruffle_abc(bytes);
    let pool = &file.constant_pool;
    let mi = file
        .methods
        .iter()
        .position(|m| {
            m.name.0 != 0 && String::from_utf8_lossy(&pool.strings[m.name.0 as usize - 1]) == name
        })
        .unwrap_or_else(|| panic!("method {name} present"));
    let flag = file.methods[mi].flags.contains(MethodFlags::SET_DXNS);
    let ops = op_sequence(bytes, name);
    let count = ops.iter().filter(|o| o.starts_with("DxnsLate")).count();
    (flag, count)
}

#[test]
fn dxns_directive_sets_method_flag_and_propagates_to_ctor() {
    let bytes = emit_debug(
        "package {\npublic class Main {\npublic function f():void { default xml namespace = new Namespace(\"a\"); }\npublic function Main() {}\n}\n}\n",
    );
    assert_eq!(
        dxns_state(&bytes, "Main/f"),
        (true, 1),
        "method flag + one seq"
    );
    assert_eq!(
        dxns_state(&bytes, "Main/Main"),
        (true, 1),
        "ctor inherits the accumulated directive"
    );
}

#[test]
fn dxns_after_ctor_does_not_propagate() {
    let bytes = emit_debug(
        "package {\npublic class Main {\npublic function Main() {}\npublic function f():void { default xml namespace = new Namespace(\"a\"); }\n}\n}\n",
    );
    assert_eq!(dxns_state(&bytes, "Main/f"), (true, 1));
    assert_eq!(
        dxns_state(&bytes, "Main/Main"),
        (false, 0),
        "directive after the ctor in source order stays out of it"
    );
}

#[test]
fn dxns_own_ctor_directive_suppresses_propagation() {
    let bytes = emit_debug(
        "package {\npublic class Main {\npublic function f():void { default xml namespace = new Namespace(\"a\"); }\npublic function Main() { default xml namespace = new Namespace(\"b\"); }\n}\n}\n",
    );
    assert_eq!(
        dxns_state(&bytes, "Main/Main"),
        (true, 1),
        "ctor's own directive emits once; no propagated duplicate"
    );
}
