//! Synthetic check of the Java `DISP_ConstructProperty` rule for
//! `new <instance class member>()` (CodeGenerator.java:854,866,1082;
//! ActionBlockEmitter.java:4618): emit `constructprop dataClass,0`
//! instead of loading the member and emitting `construct`.

use super::emitter_fixtures::{emit_src, ruffle_abc};
use swf::avm2::types::{Op, TraitKind};

#[test]
fn new_instance_class_member_emits_constructprop() {
    let (bytes, _) = emit_src(
        r"package {
            public class C {
                public var dataClass:Class;
                public function make():* { return new dataClass(); }
            }
        }",
    );
    let abc = ruffle_abc(&bytes);
    let make = abc.instances[0]
        .traits
        .iter()
        .find_map(|t| match t.kind {
            TraitKind::Method { method, .. } => Some(method.0),
            _ => None,
        })
        .expect("make trait");
    let body = abc
        .method_bodies
        .iter()
        .find(|b| b.method.0 == make)
        .expect("make body");
    let mut reader = swf::avm2::read::Reader::new(&body.code);
    let mut ops = Vec::new();
    while let Ok(op) = reader.read_op() {
        ops.push(op);
    }
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::ConstructProp { num_args: 0, .. })),
        "expected constructprop dataClass,0: {ops:?}"
    );
    assert!(
        !ops.iter().any(|op| matches!(op, Op::Construct { .. })),
        "must not load-then-construct: {ops:?}"
    );
}
