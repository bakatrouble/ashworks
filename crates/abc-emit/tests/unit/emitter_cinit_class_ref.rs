//! Bare class-reference statements in a class body drop out of
//! `$cinit` (constant-initializer removal,
//! `CodeGenerator.removeConstantInitializers`,
//! `CodeGenerator.java:5080-5105`): the generated loader's
//! `CrossDomainRSLItem;` link-forcing statement
//! (`PreLink.java:1946-1947`) emits no code in the reference, while
//! member accesses (`Bar.counter;`) and bare static-var references
//! keep their load+pop.

use super::emitter_fixtures::{emit_src, ruffle_abc, ruffle_dotted};
use swf::avm2::types::Op;

fn cinit_ops(bytes: &[u8], class: &str) -> Vec<Op> {
    let abc = ruffle_abc(bytes);
    let idx = abc
        .instances
        .iter()
        .position(|inst| {
            let at = usize::try_from(inst.name.0).expect("pool fits");
            let matched = at
                .checked_sub(1)
                .and_then(|i| abc.constant_pool.multinames.get(i))
                .and_then(|mn| ruffle_dotted(&abc.constant_pool, mn));
            matched.as_deref() == Some(class)
        })
        .expect("class instance present");
    let method = abc.classes[idx].init_method.0;
    let body = abc
        .method_bodies
        .iter()
        .find(|b| b.method.0 == method)
        .expect("cinit body present");
    let mut reader = swf::avm2::read::Reader::new(&body.code);
    let mut ops = Vec::new();
    while let Ok(op) = reader.read_op() {
        ops.push(op);
    }
    ops
}

#[test]
fn bare_class_reference_drops_but_member_access_stays() {
    let (bytes, _) = emit_src(
        r"package {
            public class Bar { public static var counter:int = 7; }
            public class Foo {
                Bar;
                Bar.counter;
                public function Foo() {}
            }
        }",
    );
    let ops = cinit_ops(&bytes, "Foo");
    // Only `Bar.counter;` searches for `Bar` (findpropstrict +
    // getproperty); the bare `Bar;` statement is gone.
    let searches = ops
        .iter()
        .filter(|op| matches!(op, Op::FindPropStrict { .. }))
        .count();
    assert_eq!(searches, 1, "cinit ops: {ops:?}");
}

#[test]
fn bare_static_var_reference_stays_in_cinit() {
    let (bytes, _) = emit_src(
        r"package {
            public class Foo {
                public static var mine:int = 3;
                mine;
                public function Foo() {}
            }
        }",
    );
    let ops = cinit_ops(&bytes, "Foo");
    assert!(
        ops.iter().any(|op| matches!(op, Op::FindPropStrict { .. })),
        "bare static-var load must stay: {ops:?}"
    );
}
