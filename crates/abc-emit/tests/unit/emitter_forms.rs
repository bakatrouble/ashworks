//! Binding-call multiname forms: wildcard package functions and
//! unscoped qualified receivers.

use super::emitter_helpers::{emit_src, has_op, prop_ops, ruffle_abc};
use ash_abc_emit::Emitter;
use std::collections::HashSet;

/// Library census stub: `flash.utils.getDefinitionByName` is a
/// package-level function (script-init trait in playerglobal).
struct FlashUtilsStub;

impl ash_abc_emit::emitter::ClassChainSource for FlashUtilsStub {
    fn chain_for(&self, _package: &str, _class: &str) -> Option<Vec<String>> {
        None
    }
    fn library_package_function_candidates(&self, short: &str) -> Vec<String> {
        if short == "getDefinitionByName" {
            vec!["flash.utils.getDefinitionByName".to_string()]
        } else {
            Vec::new()
        }
    }
}

#[test]
fn wildcard_import_resolves_package_function() {
    let prog = ash_asc_parser::parser::parse(
        r"package {
            import flash.utils.*;
            public class Main {
                public function f():void { getDefinitionByName('x'); }
                public function Main() {}
            }
        }",
    )
    .expect("fixture must parse");
    let mut em = Emitter::new();
    em.emit_program_with(
        &prog,
        Some(&FlashUtilsStub as &dyn ash_abc_emit::emitter::ClassChainSource),
    )
    .expect("fixture must emit");
    let bytes = em.finish();
    let ops = prop_ops(&ruffle_abc(&bytes));
    has_op(
        &ops,
        "call",
        "Package",
        "flash.utils",
        "getDefinitionByName",
    );
}

fn placeholder_self_lookup_forms(name: &str, embed_css: bool) -> Vec<&'static str> {
    let src = format!("package {{ public class {name} {{ public function {name}() {{}} }} }}");
    let prog = ash_asc_parser::parser::parse(&src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_placeholders(HashSet::from([name.to_string()]));
    em.set_embed_css_asset(embed_css);
    em.emit_program(&prog).expect("fixture must emit");
    let file = ruffle_abc(&em.finish());
    let pool = &file.constant_pool;
    let target = name.as_bytes();
    let matches = |idx: u32| {
        let at = usize::try_from(idx).ok().and_then(|v| v.checked_sub(1));
        at.and_then(|i| pool.strings.get(i)).map(Vec::as_slice) == Some(target)
    };
    let forms: Vec<_> = pool
        .multinames
        .iter()
        .filter_map(|mn| match mn {
            swf::avm2::types::Multiname::QName { name, .. } => matches(name.0).then_some("qname"),
            swf::avm2::types::Multiname::Multiname { name, .. } => {
                matches(name.0).then_some("multiname")
            }
            _ => None,
        })
        .collect();
    forms
}

#[test]
fn css_embed_placeholder_self_lookup_is_qname() {
    // Driven by the driver-set embed-CSS flag (creation-site kind),
    // not by the class name: a plainly named carrier with the flag
    // still publishes via QName.
    assert_eq!(
        placeholder_self_lookup_forms("CarrierTest", true),
        vec!["qname"],
        "embed asset must use QName self lookup"
    );
}

#[test]
fn embed_css_name_alone_does_not_select_qname() {
    // Fail-before shape: a `_class_embed_css_`-named class without
    // the creation-site flag keeps the Multiname self lookup (the
    // QName entry is the class trait name, present in both shapes).
    let forms = placeholder_self_lookup_forms("_class_embed_css_Test", false);
    assert!(
        forms.contains(&"multiname"),
        "name alone must not select the QName-only form: {forms:?}"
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
