//! Go-to-definition `file=` item (`MetaDataEvaluator.java:854-869`):
//! with `addGoToDefinitionHelpFile` on, synthesized entries carry
//! `file=` (the error origin) BEFORE `pos=`; off, `pos=` only.

use super::emitter_metadata::{find_trait, pool_str};
use ash_abc_core::structured::decode_abc;
use ash_abc_emit::Emitter;
use ash_asc_parser::parser::parse;

/// `addGoToDefinitionHelpFile` (`MetaDataEvaluator.java:854-869`):
/// with the file flag on, synthesized entries carry `file=` (the
/// error origin) BEFORE `pos=`; off, the entry is `pos=` only.
#[test]
fn go_to_file_flag_emits_file_item_before_pos() {
    let src =
        "package {\n[A1]\npublic class C {\n[M1]\npublic var x:int;\npublic function C() {}\n}\n}";
    let prog = parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.set_go_to_file(true);
    em.set_source_name(Some("com/example/C.as".to_string()));
    em.emit_program(&prog).expect("fixture must emit");
    let abc = decode_abc(&em.finish()).expect("decode");
    let x = find_trait(&abc, &abc.instances[0].traits, "x");
    let x_go = &abc.metadata[x.metadata.as_ref().expect("list")[1] as usize];
    assert_eq!(
        x_go.keys
            .iter()
            .map(|&k| pool_str(&abc, k))
            .collect::<Vec<_>>(),
        vec!["file".to_string(), "pos".to_string()]
    );
    let x_pos = src.find("x:int").expect("x name offset");
    assert_eq!(
        x_go.values
            .iter()
            .map(|&v| pool_str(&abc, v))
            .collect::<Vec<_>>(),
        vec!["com/example/C.as".to_string(), x_pos.to_string()]
    );

    let c = find_trait(&abc, &abc.scripts[0].traits, "C");
    let ctor_go = &abc.metadata[c.metadata.as_ref().expect("list")[1] as usize];
    let ctor_pos = src.find("function C").expect("ctor offset") + "function ".len();
    assert_eq!(
        ctor_go
            .values
            .iter()
            .map(|&v| pool_str(&abc, v))
            .collect::<Vec<_>>(),
        vec!["com/example/C.as".to_string(), ctor_pos.to_string()]
    );
}

/// File flag off (the reference default under `-compiler.optimize`,
/// `As3Compiler.java:678-679`): entries stay `pos=`-only.
#[test]
fn go_to_file_off_keeps_pos_only() {
    let src = "package { public class C { public var x:int; public function C() {} } }";
    let prog = parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    let abc = decode_abc(&em.finish()).expect("decode");
    for (name, keys) in abc.metadata.iter().map(|m| {
        (
            pool_str(&abc, m.name),
            m.keys
                .iter()
                .map(|&k| pool_str(&abc, k))
                .collect::<Vec<_>>(),
        )
    }) {
        assert!(
            name == "__go_to_definition_help" || name == "__go_to_ctor_definition_help",
            "only go-to entries expected, got {name}"
        );
        assert_eq!(keys, vec!["pos".to_string()], "{name} keys");
    }
}

/// No origin recorded: the reference `getErrorOrigin()` falls back
/// to `""` (`Context.java:472-475`), still emitted as `file=`.
#[test]
fn go_to_file_without_source_name_emits_empty_file() {
    let src = "package { public class C { public var x:int; } }";
    let prog = parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.set_go_to_file(true);
    em.emit_program(&prog).expect("fixture must emit");
    let abc = decode_abc(&em.finish()).expect("decode");
    let x = find_trait(&abc, &abc.instances[0].traits, "x");
    let go = &abc.metadata[x.metadata.as_ref().expect("list")[0] as usize];
    assert_eq!(
        go.keys
            .iter()
            .map(|&k| pool_str(&abc, k))
            .collect::<Vec<_>>(),
        vec!["file".to_string(), "pos".to_string()]
    );
    assert_eq!(pool_str(&abc, go.values[0]), "");
}

/// The position gate dominates (`MetaDataEvaluator.java:606-607`):
/// file flag on with debug off synthesizes nothing at all.
#[test]
fn go_to_file_without_debug_emits_nothing() {
    let src = "package {\n[M1]\npublic class C {\npublic var x:int;\n}\n}";
    let prog = parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_go_to_file(true);
    em.set_source_name(Some("C.as".to_string()));
    em.emit_program(&prog).expect("fixture must emit");
    let abc = decode_abc(&em.finish()).expect("decode");
    let names: Vec<String> = abc
        .metadata
        .iter()
        .map(|m| pool_str(&abc, m.name))
        .collect();
    assert_eq!(names, vec!["M1".to_string()]);
}
