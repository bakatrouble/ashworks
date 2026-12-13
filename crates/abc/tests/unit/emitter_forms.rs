//! Binding-call multiname forms: wildcard package functions and
//! unscoped qualified receivers.

use super::emitter_helpers::{emit_src, has_op, prop_ops, ruffle_abc};

#[test]
fn wildcard_import_resolves_package_function() {
    let (bytes, _stats) = emit_src(
        r"package {
            import flash.utils.*;
            public class Main {
                public function f():void { getDefinitionByName('x'); }
                public function Main() {}
            }
        }",
    );
    let ops = prop_ops(&ruffle_abc(&bytes));
    has_op(
        &ops,
        "call",
        "Package",
        "flash.utils",
        "getDefinitionByName",
    );
}

#[test]
fn unscoped_qualified_receiver_uses_scope_set_call() {
    let (bytes, _stats) = emit_src(
        r"package {
            import mx.core.mx_internal;
            public class Main {
                public var a:Array;
                public function f():void { mx_internal::a.concat([1]); }
                public function Main() {}
            }
        }",
    );
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let names = |idx: swf::avm2::types::Index<swf::avm2::types::Multiname>| {
        pool.multinames
            .get(usize::try_from(idx.0.checked_sub(1)?).ok()?)
            .and_then(|mn| match mn {
                swf::avm2::types::Multiname::Multiname { name, .. }
                | swf::avm2::types::Multiname::MultinameA { name, .. } => Some(
                    String::from_utf8_lossy(pool.strings.get(name.0 as usize - 1)?).into_owned(),
                ),
                _ => None,
            })
    };
    let found = file.method_bodies.iter().any(|body| {
        let mut r = swf::avm2::read::Reader::new(&body.code);
        loop {
            match r.read_op() {
                Ok(swf::avm2::types::Op::CallProperty { index, .. }) => {
                    if names(index).as_deref() == Some("concat") {
                        return true;
                    }
                }
                Ok(_) => {}
                Err(_) => return false,
            }
        }
    });
    assert!(found, "concat call must resolve over the class scope set");
}
