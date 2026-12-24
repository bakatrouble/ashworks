//! Enclosing-class name as a member receiver when the class is a
//! forward-reference placeholder: placeholder classes publish in
//! script slot 0 under their package QName, so the own-class load
//! must resolve that QName lexically — never `this.<Class>` via
//! the constructor-as-own-member bare-load path (the constructor
//! shares the class name, and `this.<Class>` is `undefined`).

use super::emitter_fixtures::{ruffle_abc, ruffle_dotted};
use std::collections::HashSet;
use swf::avm2::types::Op;

const SRC: &str = r"package pkg {
    public class Foo {
        public static var counter:int = 0;
        public function Foo() {}
        public function store(v:int):void { Foo.counter = v; }
        public function bump():void { Foo.counter++; }
    }
}";

fn ops_of(bytes: &[u8], method: &str) -> Vec<String> {
    let file = ruffle_abc(bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            if idx == 0 {
                return false;
            }
            let name = String::from_utf8_lossy(&pool.strings[idx as usize - 1]);
            name == method || name.ends_with(&format!("/{method}"))
        })
        .unwrap_or_else(|| panic!("method {method} present"));
    let mut reader = swf::avm2::read::Reader::new(&body.code);
    let mut ops = Vec::new();
    while let Ok(op) = reader.read_op() {
        let rendered = match &op {
            Op::GetLex { index } | Op::GetProperty { index } | Op::SetProperty { index } => {
                let tag = match &op {
                    Op::GetLex { .. } => "GetLex",
                    Op::GetProperty { .. } => "GetProperty",
                    _ => "SetProperty",
                };
                let name = ruffle_dotted(pool, &pool.multinames[index.0 as usize - 1])
                    .unwrap_or_else(|| format!("mn{}", index.0));
                format!("{tag}({name})")
            }
            Op::GetLocal { index } => format!("GetLocal({index})"),
            Op::GetSlot { index } => format!("GetSlot({index})"),
            Op::GetGlobalScope => "GetGlobalScope".to_string(),
            other => format!("{other:?}"),
        };
        ops.push(rendered);
    }
    ops
}

fn emit_with(placeholders: HashSet<String>) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(SRC).expect("fixture must parse");
    let mut em = ash_abc_emit::Emitter::new();
    em.set_debug(true);
    em.set_placeholders(placeholders);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

fn emit_placeholder() -> Vec<u8> {
    emit_with(["pkg.Foo".to_string()].into_iter().collect())
}

fn emit_plain() -> Vec<u8> {
    emit_with(HashSet::new())
}

#[test]
fn placeholder_own_class_receiver_loads_package_qname() {
    let bytes = emit_placeholder();
    for method in ["store", "bump"] {
        let ops = ops_of(&bytes, method);
        // Raw emitter shape is the unfolded lexical pair
        // (`findpropstrict` + `getproperty`, fused to `getlex` by
        // the merge peephole in full compiles).
        let lexical = ops.iter().any(|op| op == "GetLex(pkg.Foo)")
            || ops.windows(2).any(|pair| {
                pair[0].starts_with("FindPropStrict") && pair[1] == "GetProperty(pkg.Foo)"
            });
        assert!(
            lexical,
            "{method} must lexically load the class QName: {ops:?}"
        );
        assert!(
            !ops.windows(2).any(|pair| pair[0] == "GetLocal(0)"
                && (pair[1] == "GetProperty(pkg.Foo)" || pair[1] == "GetProperty(Foo)")),
            "{method} must not load this.Foo: {ops:?}"
        );
    }
}

#[test]
fn non_placeholder_own_class_receiver_uses_script_slot() {
    let bytes = emit_plain();
    let ops = ops_of(&bytes, "store");
    assert!(
        ops.iter().any(|op| op == "GetGlobalScope"),
        "script-slot load expected: {ops:?}"
    );
    assert!(
        ops.iter().any(|op| op.starts_with("GetSlot(")),
        "script-slot load expected: {ops:?}"
    );
    assert!(
        !ops.iter().any(|op| op == "GetLex(pkg.Foo)"),
        "no lexical class load expected: {ops:?}"
    );
}
