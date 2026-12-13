//! Bare `Vector` scope-set ordering (`__AS3__.vec` appended last,
//! per the reference `-optimize=false` pool order).

use super::emitter_helpers::{emit_src, ruffle_abc};

/// `(kind, uri)` parts of every namespace set in a Ruffle pool.
fn ns_set_parts(pool: &swf::avm2::types::ConstantPool) -> Vec<Vec<(String, String)>> {
    use swf::avm2::types::Namespace;
    let str_at = |raw: u32| -> Option<String> {
        let at = usize::try_from(raw.checked_sub(1)?).ok()?;
        Some(String::from_utf8_lossy(pool.strings.get(at)?).into_owned())
    };
    let part = |raw: u32| -> Option<(String, String)> {
        let at = usize::try_from(raw.checked_sub(1)?).ok()?;
        let (kind, uri_raw) = match pool.namespaces.get(at)? {
            Namespace::Namespace(s) => ("Namespace", s.0),
            Namespace::Package(s) => ("Package", s.0),
            Namespace::PackageInternal(s) => ("PackageInternal", s.0),
            Namespace::Protected(s) => ("Protected", s.0),
            Namespace::Explicit(s) => ("Explicit", s.0),
            Namespace::StaticProtected(s) => ("StaticProtected", s.0),
            Namespace::Private(s) => ("Private", s.0),
        };
        Some((kind.to_string(), str_at(uri_raw)?))
    };
    pool.namespace_sets
        .iter()
        .map(|set| set.iter().filter_map(|idx| part(idx.0)).collect::<Vec<_>>())
        .collect()
}

#[test]
fn vector_scope_set_appends_vec_last() {
    // Bare `Vector.<T>` construction searches the scope set with
    // `Package("__AS3__.vec")` appended last (reference
    // `-optimize=false` pool order).
    let (bytes, _stats) = emit_src(
        r"package {
            public class T {
                public var out:Object;
                public function run():void {
                    var a:Vector.<int> = new Vector.<int>();
                    out = a;
                }
            }
        }",
    );
    let file = ruffle_abc(&bytes);
    let sets = ns_set_parts(&file.constant_pool);
    let vec_sets: Vec<_> = sets
        .iter()
        .filter(|s| {
            s.iter()
                .any(|p| p == &("Package".to_string(), "__AS3__.vec".to_string()))
        })
        .collect();
    assert!(!vec_sets.is_empty(), "a Vector scope set exists: {sets:?}");
    for set in &vec_sets {
        assert_eq!(
            set.last(),
            Some(&("Package".to_string(), "__AS3__.vec".to_string())),
            "vec namespace last in {set:?}"
        );
    }
}

/// `new <T>[a, b, c]`: construct with the element *count*, then
/// `dup; <index>; <value>; setproperty MultinameL` per element — no
/// intermediate array (reference `-optimize=false` shape).
#[test]
fn vector_literal_constructs_with_length_and_stores_elements() {
    use swf::avm2::types::Op as Instruction;
    let prog = asc_frontend::parser::parse(
        "package {\npublic class T {\npublic function run():Vector.<int> { return new <int>[1, 2, 3]; }\npublic function T() {}\n}\n}\n",
    )
    .expect("fixture must parse");
    let mut em = abc::Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    let file = ruffle_abc(&bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == "T/run"
        })
        .expect("run body present");
    let mut r = swf::avm2::read::Reader::new(&body.code);
    let mut ops = Vec::new();
    while let Ok(insn) = r.read_op() {
        ops.push(format!("{insn:?}"));
    }
    assert!(
        !ops.iter().any(|o| o.starts_with("NewArray")),
        "vector literal must not build an intermediate array: {ops:?}"
    );
    let construct_at = ops
        .iter()
        .position(|o| o.starts_with("Construct"))
        .expect("construct present");
    assert_eq!(
        ops[construct_at - 1],
        "PushByte { value: 3 }",
        "length before construct: {ops:?}"
    );
    assert_eq!(
        ops.iter().filter(|o| *o == "Dup").count(),
        3,
        "one dup per element store: {ops:?}"
    );
    assert_eq!(
        ops.iter().filter(|o| o.starts_with("SetProperty")).count(),
        3,
        "one element store per element: {ops:?}"
    );
    let _ = Instruction::Dup;
}
