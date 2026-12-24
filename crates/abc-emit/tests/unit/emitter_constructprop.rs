//! Synthetic check of the Java `DISP_ConstructProperty` rule for
//! `new <instance class member>()` (CodeGenerator.java:854,866,1082;
//! ActionBlockEmitter.java:4618): emit `constructprop dataClass,0`
//! instead of loading the member and emitting `construct`.

use super::emitter_fixtures::{emit_src, ruffle_abc};
use swf::avm2::types::{Multiname, Namespace, Op, TraitKind};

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

#[test]
fn new_this_private_class_member_constructprops_in_private_ns() {
    // `new this.Factory()` on a private own-class field: the
    // constructprop operand must be the trait's private QName
    // (as in the reference output), not the public QName —
    // the public form fails trait lookup at runtime (#1069).
    for src in [
        r"package {
            public class C {
                private var factoryCls:Class;
                public function make():* { return new this.factoryCls(); }
            }
        }",
        r"package {
            public class C {
                private static var factoryCls:Class;
                public function make():* { return new C.factoryCls(); }
            }
        }",
    ] {
        let (bytes, _) = emit_src(src);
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
        let mut construct_index = None;
        while let Ok(op) = reader.read_op() {
            if let Op::ConstructProp { index, .. } = op {
                construct_index = Some(index.0);
            }
        }
        let index = construct_index.expect("constructprop present");
        let multiname = &abc.constant_pool.multinames[(index - 1) as usize];
        let Multiname::QName { namespace: ns, .. } = multiname else {
            panic!("constructprop operand must be a QName: {multiname:?}");
        };
        let namespace = &abc.constant_pool.namespaces[(ns.0 - 1) as usize];
        assert!(
            matches!(namespace, Namespace::Private(_)),
            "constructprop operand namespace must be private: {namespace:?}"
        );
    }
}
