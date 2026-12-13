//! Synthetic check of the Java `is_cinit_ref` rule for `new <enclosing
//! class>()` in a static member (`CodeGenerator.java:830,5049`;
//! `LoadThis()` at `ActionBlockEmitter.java:4940`, closure construct at
//! 4540). The instance-method counterpart must keep the property-search
//! shape because `isClassInitializerReference` sees an `InstanceBuilder`
//! scope there (`CodeGenerator.java:5059`).

use super::emitter_helpers::{emit_src, ruffle_abc};
use swf::avm2::types::{Op, TraitKind};

fn body_ops(bytes: &[u8], static_method: bool) -> Vec<Op> {
    let abc = ruffle_abc(bytes);
    let traits = if static_method {
        &abc.classes[0].traits
    } else {
        &abc.instances[0].traits
    };
    let method = traits
        .iter()
        .find_map(|t| match t.kind {
            TraitKind::Method { method, .. } => Some(method.0),
            _ => None,
        })
        .expect("method trait");
    let body = abc
        .method_bodies
        .iter()
        .find(|b| b.method.0 == method)
        .expect("method body");
    let mut reader = swf::avm2::read::Reader::new(&body.code);
    let mut ops = Vec::new();
    while let Ok(op) = reader.read_op() {
        ops.push(op);
    }
    ops
}

#[test]
fn new_enclosing_class_in_static_member_loads_this() {
    let (bytes, _) = emit_src(
        r"package {
            public class C {
                public static var made:*;
                public static function init():void { made = new C(); }
                public function C() {}
            }
        }",
    );
    let ops = body_ops(&bytes, true);
    assert!(
        matches!(ops.first(), Some(Op::GetLocal { index: 0 })),
        "expected getlocal_0 (LoadThis) first: {ops:?}"
    );
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::Construct { num_args: 0 })),
        "expected construct 0 on the loaded class object: {ops:?}"
    );
    assert!(
        !ops.iter()
            .any(|op| matches!(op, Op::ConstructProp { .. } | Op::FindPropStrict { .. })),
        "must not search the scope for the class name: {ops:?}"
    );
}

#[test]
fn new_enclosing_class_in_instance_member_keeps_scope_search() {
    let (bytes, _) = emit_src(
        r"package {
            public class C {
                public var made:*;
                public function make():void { made = new C(); }
                public function C() {}
            }
        }",
    );
    let ops = body_ops(&bytes, false);
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::ConstructProp { num_args: 0, .. })),
        "expected constructprop C,0 in instance context: {ops:?}"
    );
}
