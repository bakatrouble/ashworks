//! `flex_as3::dependencies` per-use dependency lists (public API only).

use flex_as3::ast::{ClassDef, Member, Program, VarDef, Visibility};
use flex_as3::dependencies::*;

fn var(name: &str, ty: &str) -> Member {
    Member::Var(VarDef {
        name: name.into(),
        ty: ty.into(),
        is_static: false,
        vis: Visibility::Public,
        is_const: false,
        metadata: vec![],
        initializer: None,
        decl: String::new(),
    })
}

fn program() -> Program {
    let mut class = ClassDef::new("Hello");
    class.package = "com.example".into();
    class.super_class = Some("Sprite".into());
    class.interfaces = vec!["IWidget".into()];
    class.imports = vec![
        "flash.display.Sprite".into(),
        "com.example.IWidget".into(),
        "mx.controls.*".into(),
        "mx.controls.Label".into(),
    ];
    class.members = vec![var("title", "String"), var("count", "int")];
    Program {
        classes: vec![class],
    }
}

#[test]
fn kind_codes_match_swc_catalog_types() {
    assert_eq!(DependencyKind::Inheritance.code(), "i");
    assert_eq!(DependencyKind::Namespace.code(), "n");
    assert_eq!(DependencyKind::Signature.code(), "s");
    assert_eq!(DependencyKind::Expression.code(), "e");
    assert_eq!(
        DependencyKind::from_code("i"),
        Some(DependencyKind::Inheritance)
    );
    assert_eq!(
        DependencyKind::from_code("n"),
        Some(DependencyKind::Namespace)
    );
    assert_eq!(
        DependencyKind::from_code("s"),
        Some(DependencyKind::Signature)
    );
    assert_eq!(
        DependencyKind::from_code("e"),
        Some(DependencyKind::Expression)
    );
    assert_eq!(DependencyKind::from_code("x"), None);
    // `asc-frontend` codes round-trip through here.
    for code in ["i", "n", "s", "e"] {
        let kind = DependencyKind::from_code(code).expect("kind");
        assert_eq!(kind.code(), code);
        assert!(!kind.java_set().is_empty());
    }
}

#[test]
fn wildcard_specs_detected() {
    assert!(is_wildcard_spec("mx.controls.*"));
    assert!(is_wildcard_spec("mx.controls:*"));
    assert!(is_wildcard_spec("*"));
    assert!(!is_wildcard_spec("mx.controls.Button"));
    assert!(!is_wildcard_spec("Button"));
    assert!(Dependency::new("a.*", DependencyKind::Signature).is_wildcard());
    assert!(!Dependency::new("a.B", DependencyKind::Signature).is_wildcard());
}

#[test]
fn builtin_set_is_the_full_java_statics_map() {
    // Java `Context.isBuiltin` (`Context.java:1333-1336`) consults the
    // whole `statics.builtins` map populated at `:1048-1327`: every core
    // type stored there is a builtin; playerglobal-only globals (`Date`,
    // `Error`, `Math`) are not in that map.
    for name in [
        "*", "void", "Null", "Boolean", "String", "Class", "Function", "int", "uint", "Number",
        "double", "decimal", "Array", "Object", "RegExp", "XML", "XMLList", "Vector",
    ] {
        assert!(is_builtin(name), "{name} must be a builtin");
    }
    for name in ["Date", "Error", "Math", "Widget", "mx.controls.Button"] {
        assert!(!is_builtin(name), "{name} must not be a builtin");
    }
}

#[test]
fn es4_numeric_member_types_need_no_dependency() {
    // `double`/`decimal` member types are builtins (`Context.java:1228-1251`),
    // so they contribute no signature dependency, like `int`.
    let mut class = ClassDef::new("Nums");
    class.members = vec![var("d", "double"), var("m", "decimal")];
    let deps = program_dependencies(&Program {
        classes: vec![class],
    });
    assert!(deps.is_empty(), "{deps:?}");
}

#[test]
fn program_deps_are_per_use_with_kinds() {
    let deps = program_dependencies(&program());
    // Superclass + interface resolve through explicit imports (i);
    // wildcard (`mx.controls.*`) and unused (`mx.controls.Label`)
    // imports contribute nothing; builtin member tys (`String`,
    // `int`) contribute nothing.
    assert_eq!(
        qnames(&deps),
        vec![
            "flash.display.Sprite".to_string(),
            "com.example.IWidget".to_string(),
        ],
        "{deps:?}"
    );
    assert_eq!(deps[0].kind, DependencyKind::Inheritance);
    assert_eq!(deps[1].kind, DependencyKind::Inheritance);
}

#[test]
fn dotted_member_ty_is_signature() {
    let mut class = ClassDef::new("Card");
    class.imports = vec![];
    class.members = vec![var("b", "mx.controls.Button")];
    let program = Program {
        classes: vec![class],
    };
    let deps = program_dependencies(&program);
    assert_eq!(deps.len(), 1);
    assert_eq!(deps[0].qname, "mx.controls.Button");
    assert_eq!(deps[0].kind, DependencyKind::Signature);
}

#[test]
fn dedup_keeps_per_category_membership() {
    // Java's category sets are independent: the same name under two
    // kinds stays two entries; exact duplicates collapse.
    let deps = dedup(vec![
        Dependency::new("a.B", DependencyKind::Signature),
        Dependency::new("a.B", DependencyKind::Expression),
        Dependency::new("a.B", DependencyKind::Signature),
        Dependency::new("a.C", DependencyKind::Inheritance),
    ]);
    assert_eq!(deps.len(), 3);
    assert_eq!(deps[0].kind, DependencyKind::Signature);
    assert_eq!(deps[1].kind, DependencyKind::Expression);
}
