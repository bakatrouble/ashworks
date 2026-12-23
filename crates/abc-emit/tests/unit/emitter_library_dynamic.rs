//! Compiled-library `dynamic` receivers: member accesses for
//! names the library class does not declare resolve over the
//! scope namespace set (multiname), while declared members keep
//! the public QName (`CodeGenerator.java:1276-1311` unbound
//! dotref path; dynamic = no sealed flag,
//! `ActionBlockEmitter.java:738-739`).

use super::emitter_fixtures::ruffle_abc;
use ash_abc_emit::Emitter;
use swf::avm2::types::Index;
use swf::avm2::types::Multiname;

struct DynamicStub;

impl ash_abc_emit::emitter::ClassChainSource for DynamicStub {
    fn chain_for(&self, _package: &str, _class: &str) -> Option<Vec<String>> {
        None
    }
    fn is_library_dynamic(&self, dotted: &str) -> bool {
        dotted == "lib.Dyn"
    }
    fn library_member_info(&self, dotted: &str, member: &str) -> Option<(String, String, u8)> {
        match (dotted, member) {
            ("lib.Dyn", "known") => Some(("Number".to_string(), String::new(), 0x16)),
            _ => None,
        }
    }
}

fn emit(src: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let stub = DynamicStub;
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program_with(
        &prog,
        Some(&stub as &dyn ash_abc_emit::emitter::ClassChainSource),
    )
    .expect("fixture must emit");
    em.finish()
}

/// Multiname kinds keyed by local name for names `extra`/`known`.
fn member_kinds(bytes: &[u8]) -> Vec<(String, &'static str)> {
    let file = ruffle_abc(bytes);
    let pool = &file.constant_pool;
    let local = |idx: Index<String>| -> String {
        if idx.0 == 0 {
            String::new()
        } else {
            String::from_utf8_lossy(&pool.strings[idx.0 as usize - 1]).into_owned()
        }
    };
    pool.multinames
        .iter()
        .filter_map(|mn| match mn {
            Multiname::QName { name, .. } => {
                let name = local(*name);
                matches!(name.as_str(), "extra" | "known" | "send" | "other")
                    .then_some((name, "QName"))
            }
            Multiname::Multiname { name, .. } => {
                let name = local(*name);
                matches!(name.as_str(), "extra" | "known" | "send" | "other")
                    .then_some((name, "Multiname"))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn library_dynamic_undeclared_member_uses_scope_set_multiname() {
    let bytes = emit(
        "package {\nimport lib.Dyn;\npublic class Main {\n\
         public function f():Object {\n\
         var temp:Dyn = new Dyn();\n\
         temp.extra = 1;\n\
         temp.known = 2;\n\
         return temp.extra;\n\
         }\npublic function Main() {}\n}\n}\n",
    );
    let kinds = member_kinds(&bytes);
    assert!(
        kinds.iter().any(|(n, k)| n == "extra" && *k == "Multiname"),
        "undeclared member on a dynamic library receiver must use the \
         scope-set multiname, got {kinds:?}"
    );
    assert!(
        kinds.iter().any(|(n, k)| n == "known" && *k == "QName"),
        "declared member keeps the public QName, got {kinds:?}"
    );
    assert!(
        !kinds.iter().any(|(n, k)| n == "known" && *k == "Multiname"),
        "declared member must not become a scope-set multiname: {kinds:?}"
    );
}

#[test]
fn dynamic_chain_result_is_star_and_resolves_dynamically() {
    // `temp.extra.send()`: the unbound `extra` access on the
    // dynamic receiver has type `*` in the reference (no slot ->
    // `cx.noType()`, `ReferenceValue.java:155-164`), so the chained
    // `send` call and `other` load resolve over the scope set too
    // instead of falling back to public QNames.
    let bytes = emit(
        "package {\nimport lib.Dyn;\npublic class Main {\n\
         public function f():Object {\n\
         var temp:Dyn = new Dyn();\n\
         temp.extra.send();\n\
         return temp.extra.other;\n\
         }\npublic function Main() {}\n}\n}\n",
    );
    let kinds = member_kinds(&bytes);
    assert!(
        kinds.iter().any(|(n, k)| n == "send" && *k == "Multiname"),
        "chained call on an unbound dynamic access must use the \
         scope-set multiname, got {kinds:?}"
    );
    assert!(
        !kinds.iter().any(|(n, k)| n == "send" && *k == "QName"),
        "chained call must not fall back to the public QName: {kinds:?}"
    );
    assert!(
        kinds.iter().any(|(n, k)| n == "other" && *k == "Multiname"),
        "chained load on an unbound dynamic access must use the \
         scope-set multiname, got {kinds:?}"
    );
}
