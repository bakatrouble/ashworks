//! Bare `Vector` scope-set ordering (`__AS3__.vec` appended last,
//! per the reference `-optimize=false` pool order).

use super::emitter_helpers::{emit_src, ruffle_abc, ruffle_dotted};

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
    let prog = ash_asc_parser::parser::parse(
        "package {\npublic class T {\npublic function run():Vector.<int> { return new <int>[1, 2, 3]; }\npublic function T() {}\n}\n}\n",
    )
    .expect("fixture must parse");
    let mut em = ash_abc_emit::Emitter::new();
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

/// `(kind, dotted)` of a Ruffle multiname at a raw pool index.
fn mn_kind_dotted(
    pool: &swf::avm2::types::ConstantPool,
    raw: u32,
) -> Option<(String, Option<String>)> {
    use swf::avm2::types::Multiname;
    let mn = pool
        .multinames
        .get(usize::try_from(raw.checked_sub(1)?).ok()?)?;
    let kind = match mn {
        Multiname::QName { .. } | Multiname::QNameA { .. } => "QName",
        Multiname::Multiname { .. } => "Multiname",
        _ => "other",
    };
    Some((kind.to_string(), ruffle_dotted(pool, mn)))
}

/// Ops of method `T/run` in a one-class fixture.
fn run_ops(src: &str) -> (swf::avm2::types::AbcFile, Vec<swf::avm2::types::Op>) {
    use swf::avm2::types::Op as Instruction;
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = ash_abc_emit::Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let file = ruffle_abc(&em.finish());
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
        ops.push(insn);
    }
    let _ = Instruction::Dup;
    (file, ops)
}

/// Dotted apply-type base (`__AS3__.vec.Vector.<T>`): the reference
/// searches with `findpropstrict` on the qualified name, then loads
/// with `getproperty` on the singleton-namespace multiname, before
/// `applytype` (`CodeGenerator.java:512-518,1619-1621`). The two
/// operands differ in kind, so the pair does not fold to `getlex`.
fn assert_dotted_apply_type_pair(
    ops: &[swf::avm2::types::Op],
    pool: &swf::avm2::types::ConstantPool,
) {
    use swf::avm2::types::Op as Instruction;
    let pair = ops.windows(2).position(|w| {
        matches!(&w[0], Instruction::FindPropStrict { index: f }
            if mn_kind_dotted(pool, f.0) == Some(("QName".to_string(), Some("__AS3__.vec.Vector".to_string()))))
            && matches!(&w[1], Instruction::GetProperty { index: g }
            if mn_kind_dotted(pool, g.0) == Some(("Multiname".to_string(), Some("__AS3__.vec.Vector".to_string()))))
    });
    let pair_at = pair.unwrap_or_else(|| {
        panic!("find(QName)+get(Multiname) pair for dotted Vector base: {ops:?}")
    });
    let apply_at = ops
        .iter()
        .position(|o| matches!(o, Instruction::ApplyType { .. }))
        .expect("applytype present");
    assert!(pair_at < apply_at, "base pair precedes applytype: {ops:?}");
}

#[test]
fn dotted_vector_new_searches_then_gets_before_applytype() {
    let (file, ops) = run_ops(
        "package {\npublic class T {\n\
         public function run():Object { var a:Object = new __AS3__.vec.Vector.<int>(2, true); return a; }\n\
         public function T() {}
         }\n}\n",
    );
    assert_dotted_apply_type_pair(&ops, &file.constant_pool);
}

/// `Vector.<T>(args)` without `new` is a closure call (global
/// `this`), not a construction (Java `CodeGenerator.java:798-802,
/// 1043-1045,1085-1087`): the player's Vector call handler copies
/// and coerces an array argument, whereas `construct` would treat
/// it as the length parameter and yield an empty vector.
#[test]
fn vector_call_form_calls_with_global_this_not_construct() {
    use swf::avm2::types::Op as Instruction;
    let (_, ops) = run_ops(
        "package {\npublic class T {\n\
         public function run():Object { var a:Array = [7, 8]; var v:Vector.<int> = Vector.<int>(a); return v; }\n\
         public function T() {}
         }\n}\n",
    );
    let apply_at = ops
        .iter()
        .position(|o| matches!(o, Instruction::ApplyType { .. }))
        .expect("applytype present");
    assert!(
        matches!(ops.get(apply_at + 1), Some(Instruction::GetGlobalScope)),
        "global this follows applytype: {ops:?}"
    );
    assert!(
        ops.iter()
            .any(|o| matches!(o, Instruction::Call { num_args: 1, .. })),
        "call-form Vector emits Call: {ops:?}"
    );
    assert!(
        !ops.iter()
            .any(|o| matches!(o, Instruction::Construct { .. })),
        "call-form Vector must not emit Construct: {ops:?}"
    );
}

#[test]
fn vector_new_form_still_constructs() {
    use swf::avm2::types::Op as Instruction;
    let (_, ops) = run_ops(
        "package {\npublic class T {\n\
         public function run():Object { var a:Array = [7, 8]; var v:Vector.<int> = new Vector.<int>(a); return v; }\n\
         public function T() {}
         }\n}\n",
    );
    assert!(
        ops.iter()
            .any(|o| matches!(o, Instruction::Construct { num_args: 1, .. })),
        "new-form Vector emits Construct: {ops:?}"
    );
    assert!(
        !ops.iter().any(|o| matches!(o, Instruction::Call { .. })),
        "new-form Vector must not emit Call: {ops:?}"
    );
}

#[test]
fn dotted_vector_value_searches_then_gets_before_applytype() {
    let (file, ops) = run_ops(
        "package {\npublic class T {\n\
         public function run():Object { return __AS3__.vec.Vector.<int>; }\n\
         public function T() {}
         }\n}\n",
    );
    assert_dotted_apply_type_pair(&ops, &file.constant_pool);
}
