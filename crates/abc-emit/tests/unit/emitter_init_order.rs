//! Instance-initializer block ordering (gap 6):
//! bare class-body blocks are static initializers evaluated in
//! `$cinit` (`CodeGenerator.java:4443-4446` evaluates
//! `node.statements` at class creation), and every class of a
//! program is created by the program's single `$init` in source
//! order (`CodeGenerator.java:3996-4000`), so all `cinit`s run
//! before any constructor body. Within a `cinit`, static field
//! initializers precede bare statements regardless of source
//! interleaving.

use super::emitter_fixtures::{emit_src, ruffle_abc, ruffle_dotted};
use swf::avm2::types::AbcFile;
use swf::avm2::types::{Multiname, Op, TraitKind};

fn script_class_names(bytes: &[u8]) -> Vec<Vec<String>> {
    let abc = ruffle_abc(bytes);
    let pool = &abc.constant_pool;
    abc.scripts
        .iter()
        .map(|script| {
            script
                .traits
                .iter()
                .filter_map(|t| match &t.kind {
                    TraitKind::Class { .. } => {
                        ruffle_dotted(pool, &pool.multinames[t.name.0 as usize - 1])
                    }
                    _ => None,
                })
                .collect()
        })
        .collect()
}

#[test]
fn file_internal_classes_share_the_program_script() {
    let (bytes, _) = emit_src(
        "package {\n\
         public class Main {\n\
         public function Main() { var h:Helper = new Helper(); }\n\
         }\n\
         }\n\
         class Helper {\n\
         { trace(\"block\"); }\n\
         public function Helper() {}\n\
         }\n",
    );
    let scripts = script_class_names(&bytes);
    assert_eq!(scripts.len(), 1, "one script per program: {scripts:?}");
    assert_eq!(
        scripts[0],
        vec!["Main".to_string(), "Helper".to_string()],
        "classes created in source order: {scripts:?}"
    );
}

fn cinit_ops(bytes: &[u8], class_index: usize) -> Vec<Op> {
    let abc = ruffle_abc(bytes);
    let cinit = abc.classes[class_index].init_method.0;
    let body = abc
        .method_bodies
        .iter()
        .find(|b| b.method.0 == cinit)
        .expect("cinit body");
    let mut reader = swf::avm2::read::Reader::new(&body.code);
    let mut out = Vec::new();
    while let Ok(op) = reader.read_op() {
        out.push(op);
    }
    out
}

#[test]
fn cinit_emits_static_inits_before_bare_blocks() {
    let src = "package {\n\
         public class Main {\n\
         { trace(\"block\"); }\n\
         public static var seed:int = traceStatic();\n\
         public function Main() {}\n\
         private static function traceStatic():int { trace(\"static\"); return 1; }\n\
         }\n\
         }\n";
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = ash_abc_emit::Emitter::new();
    em.set_debug(true);
    em.set_omit_trace(false);
    em.emit_program(&prog).expect("fixture must emit");
    let bytes = em.finish();
    let abc = ruffle_abc(&bytes);
    let pool = &abc.constant_pool;
    let ops = cinit_ops(&bytes, 0);
    let is_name = |op: &Op, want: &str| match op {
        Op::CallProperty { index, .. } | Op::CallPropLex { index, .. } => {
            ruffle_dotted(pool, &pool.multinames[index.0 as usize - 1])
                .is_some_and(|n| n.rsplit(['.', ':']).next() == Some(want))
        }
        Op::PushString { value } => {
            String::from_utf8_lossy(&pool.strings[value.0 as usize - 1]) == want
        }
        _ => false,
    };
    let static_at = ops
        .iter()
        .position(|op| is_name(op, "traceStatic"))
        .expect("static initializer call in cinit");
    let block_at = ops
        .iter()
        .position(|op| is_name(op, "block"))
        .expect("block literal in cinit");
    assert!(
        static_at < block_at,
        "static field init precedes bare block in cinit: {ops:?}"
    );
    // Sanity: the cinit's own class shape is the expected one.
    let abc = ruffle_abc(&bytes);
    assert!(
        abc.classes[0].traits.iter().any(|t| {
            matches!(&t.kind, TraitKind::Method { .. })
                && matches!(
                    pool_class_name(&abc, t.name.0),
                    Some(ref n) if n.ends_with("traceStatic")
                )
        }),
        "traceStatic trait present"
    );
}

fn pool_class_name(abc: &AbcFile, raw: u32) -> Option<String> {
    match abc
        .constant_pool
        .multinames
        .get(raw.checked_sub(1)? as usize)?
    {
        Multiname::QName { .. } | Multiname::Multiname { .. } => ruffle_dotted(
            &abc.constant_pool,
            &abc.constant_pool.multinames[raw as usize - 1],
        ),
        _ => None,
    }
}
