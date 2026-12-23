//! Synthetic check of the Java computed-member-call rule: a bracket
//! callee is a closure call with the base spilled to a temp, a runtime
//! name load, a `call`, a statement `pop` and a `kill`
//! (`CodeGenerator.java:800-807,942-947,1010,1086-1087,1100-1102`;
//! `ActionBlockEmitter.java:7103,7162,8443`).  It must not collapse to
//! `callproperty`/`callpropvoid`.

use super::emitter_fixtures::ruffle_abc;
use ash_abc_emit::Emitter;

fn emit_debug(src: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

fn body_ops(bytes: &[u8], method: &str) -> Vec<String> {
    let abc = ruffle_abc(bytes);
    let method_index = abc
        .methods
        .iter()
        .position(|m| {
            let idx = m.name.0 as usize;
            idx > 0
                && abc
                    .constant_pool
                    .strings
                    .get(idx - 1)
                    .is_some_and(|s| String::from_utf8_lossy(s) == method)
        })
        .unwrap_or_else(|| panic!("method present"));
    let body = abc
        .method_bodies
        .iter()
        .find(|b| b.method.0 as usize == method_index)
        .expect("method body");
    let mut r = swf::avm2::read::Reader::new(&body.code);
    let mut ops = Vec::new();
    while let Ok(op) = r.read_op() {
        ops.push(format!("{op:?}"));
    }
    ops
}

#[test]
fn computed_member_call_spills_receiver_and_kills_it() {
    let bytes = emit_debug(
        r"package {
            public class C {
                public function f(o:Object, k:String):void { o[k]('x'); }
            }
        }",
    );
    let dump = body_ops(&bytes, "C/f").join(" ");
    assert!(dump.contains("Dup"), "receiver dup: {dump}");
    assert!(dump.contains("SetLocal"), "receiver spill: {dump}");
    assert!(dump.contains("GetProperty"), "runtime-name load: {dump}");
    assert!(dump.contains("Call "), "closure call: {dump}");
    assert!(dump.contains("Pop"), "void result pop: {dump}");
    assert!(dump.contains("Kill"), "receiver kill: {dump}");
    assert!(
        !dump.contains("CallProperty"),
        "must not use callproperty: {dump}"
    );
}

#[test]
fn computed_member_call_value_position_keeps_result() {
    let bytes = emit_debug(
        r"package {
            public class C {
                public function g(o:Object, k:String):* { return o[k]('x'); }
            }
        }",
    );
    let dump = body_ops(&bytes, "C/g").join(" ");
    assert!(dump.contains("Call "), "closure call: {dump}");
    assert!(dump.contains("Kill"), "receiver temp killed: {dump}");
    assert!(!dump.contains("Pop"), "value position keeps result: {dump}");
}
