//! Local-unit inheritance tests.
use ash_linker::inheritance::{abc_reference_names, unit_inheritance};

/// Fixture ABC from the real pipeline: parse AS3 with `asc-frontend`,
/// emit with the `abc` emitter — the same shapes local units carry.
fn emit_class_abc(src: &str) -> Vec<u8> {
    let program = ash_asc_parser::parser::parse(src).expect("fixture parses");
    let (bytes, _stats) = ash_abc_emit::emitter::emit_program(&program).expect("fixture emits");
    ash_abc_core::UnifiedAbc::decode(&bytes).expect("fixture ABC decodes");
    bytes
}

#[test]
fn reads_super_and_interfaces() {
    let bytes = emit_class_abc(
        "package pkg { public class MyClass extends flash.display.Sprite implements pkg.IFoo {} }",
    );
    assert_eq!(
        unit_inheritance(&bytes),
        // Reference order is reversed declaration: interfaces (reverse
        // declaration), superclass last.
        vec!["pkg.IFoo".to_string(), "flash.display.Sprite".to_string(),]
    );
}

#[test]
fn implicit_super_is_object_and_garbage_is_empty() {
    let bytes = emit_class_abc("package pkg { public class Plain {} }");
    let inheritance = unit_inheritance(&bytes);
    assert!(
        inheritance.contains(&"Object".to_string()),
        "implicit super resolves to Object: {inheritance:?}"
    );
    assert!(unit_inheritance(&[]).is_empty());
    assert!(unit_inheritance(&[16, 0, 46]).is_empty());
    assert!(unit_inheritance(&[0xff; 64]).is_empty());
}

#[test]
fn reference_names_cover_per_use_qnames() {
    let bytes = emit_class_abc(
        "package pkg { import flash.display.Sprite; import flash.text.TextField; public class MyClass extends Sprite { public var label:TextField; } }",
    );
    let names = abc_reference_names(&bytes);
    // The emitter may record source-level (bare) or resolved
    // (qualified) spellings depending on its frontend resolution —
    // the report builder qualifies either way, so accept both.
    let has = |dotted: &str, bare: &str| {
        names.contains(&dotted.to_string()) || names.contains(&bare.to_string())
    };
    for (dotted, bare) in [
        ("flash.display.Sprite", "Sprite"),
        ("flash.text.TextField", "TextField"),
        ("pkg.MyClass", "MyClass"),
    ] {
        assert!(has(dotted, bare), "missing {dotted}/{bare} in {names:?}");
    }
    assert!(abc_reference_names(&[]).is_empty());
    assert!(abc_reference_names(&[0xff; 64]).is_empty());
}
