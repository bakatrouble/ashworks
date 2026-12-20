//! `[...]` metadata capture on definitions (mirrors `MetaDataNode`
//! attachment in `NodeFactory.statementList`): source order in the
//! AST, `MetaDataEvaluator` value shapes, invalid shapes dropped.

use ash_asc_parser::ast::{MetaData, MetaItem, PackageItem, StmtKind};
use ash_asc_parser::parser::parse;

fn class_of(src: &str) -> ash_asc_parser::ast::ClassDef {
    let prog = parse(src).expect("fixture must parse");
    for pkg in &prog.packages {
        for item in &pkg.items {
            if let PackageItem::Stmt(stmt) = item
                && let StmtKind::Class(class) = &stmt.as_ref().kind
            {
                return class.clone();
            }
        }
    }
    panic!("no class in fixture");
}

fn item(key: Option<&str>, value: &str) -> MetaItem {
    MetaItem {
        key: key.map(ash_asc_parser::Symbol::intern),
        value: value.to_string(),
    }
}

#[test]
fn class_and_member_metadata_keep_source_order_and_values() {
    let class = class_of(
        r#"package {
[A1]
[A2(k="v")]
public class C {
[M1]
[M2]
public var x:int;
}
}"#,
    );
    assert_eq!(
        class.metadata,
        vec![
            MetaData {
                id: ash_asc_parser::Symbol::intern("A1"),
                items: vec![],
                span: ash_asc_parser::lexer::Span::default(),
            },
            MetaData {
                id: ash_asc_parser::Symbol::intern("A2"),
                items: vec![item(Some("k"), "v")],
                span: ash_asc_parser::lexer::Span::default(),
            },
        ]
    );
    let StmtKind::Var(var) = &class.members[0].kind else {
        panic!("first member must be the var");
    };
    assert_eq!(
        var.metadata
            .iter()
            .map(|m| m.id.as_str())
            .collect::<Vec<_>>(),
        vec!["M1", "M2"]
    );
}

#[test]
fn evaluator_value_shapes() {
    let class = class_of(
        r#"package { public class C {
[Foo(42, 1.5, 0x10, 010, -5, +7, - 8, true, false, null, bar, ns::baz, a.b, /re/gi, "a\nb", 'sq', k=42, k2=ident, ns::k3="v", a.b2="w")]
public var x:int;
} }"#,
    );
    let StmtKind::Var(var) = &class.members[0].kind else {
        panic!("first member must be the var");
    };
    assert_eq!(var.metadata.len(), 1);
    let meta = &var.metadata[0];
    assert_eq!(meta.id, "Foo");
    let keyless: Vec<Option<&str>> = meta.items.iter().map(|i| i.key.as_deref()).collect();
    assert_eq!(
        meta.items
            .iter()
            .map(|i| i.value.as_str())
            .collect::<Vec<_>>(),
        vec![
            "42", "1.5", "0x10", "010", "-5", "7", "-8", "true", "false", "null", "bar", "baz",
            "b", "/re/gi", "a\nb", "sq", "42", "ident", "v", "w",
        ]
    );
    assert_eq!(
        keyless[..16],
        [None; 16],
        "positional args stay keyless: {keyless:?}"
    );
    assert_eq!(
        meta.items[16..]
            .iter()
            .map(|i| (i.key.as_deref(), i.value.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (Some("k"), "42"),
            (Some("k2"), "ident"),
            (Some("k3"), "v"),
            (Some("b2"), "w"),
        ]
    );
}

#[test]
fn invalid_shapes_are_dropped() {
    for bad in [
        "[123]\npublic var x:int;",
        "[Foo(1 + 2)]\npublic var x:int;",
        "[Foo(-y)]\npublic var x:int;",
        "[Foo((\"x\"))]\npublic var x:int;",
        "[A, B]\npublic var x:int;",
    ] {
        let src = format!("package {{ public class C {{ {bad} }} }}");
        let class = class_of(&src);
        let StmtKind::Var(var) = &class.members[0].kind else {
            panic!("member must be the var for {bad:?}");
        };
        assert!(var.metadata.is_empty(), "shape {bad:?} must not capture");
    }
}

#[test]
fn metadata_interleaves_with_attribute_keywords() {
    let class = class_of("package { public class C { public [Foo] var x:int; } }");
    let StmtKind::Var(var) = &class.members[0].kind else {
        panic!("first member must be the var");
    };
    assert!(var.attrs.has_word("public"), "{:?}", var.attrs);
    assert_eq!(
        var.metadata
            .iter()
            .map(|m| m.id.as_str())
            .collect::<Vec<_>>(),
        vec!["Foo"]
    );
}

#[test]
fn multi_binding_var_shares_one_metadata_list() {
    let class = class_of("package { public class C { [Bar] public var b:int, c:int; } }");
    let StmtKind::Var(var) = &class.members[0].kind else {
        panic!("first member must be the var");
    };
    assert_eq!(var.bindings.len(), 2);
    assert_eq!(var.metadata.len(), 1);
    assert_eq!(var.metadata[0].id, "Bar");
}

#[test]
fn interface_member_metadata_and_name_span() {
    let prog = parse("package { [FooIface] public interface I { [FooM] function m():void; } }")
        .expect("fixture must parse");
    let PackageItem::Stmt(stmt) = &prog.packages[0].items[0] else {
        panic!("first item must be a statement");
    };
    let StmtKind::Interface(iface) = &stmt.as_ref().kind else {
        panic!("first item must be the interface");
    };
    assert_eq!(iface.metadata.len(), 1);
    assert_eq!(iface.metadata[0].id, "FooIface");
    assert!(iface.name_span.is_some());
    let ash_asc_parser::ast::InterfaceMember::Method {
        metadata,
        name_span,
        ..
    } = &iface.members[0]
    else {
        panic!("first member must be a method");
    };
    assert_eq!(metadata.len(), 1);
    assert_eq!(metadata[0].id, "FooM");
    assert!(name_span.is_some());
}

#[test]
fn namespace_definition_captures_metadata() {
    let prog =
        parse("package { [Foo] namespace nsx; public class C {} }").expect("fixture must parse");
    let mut found = false;
    for item in &prog.packages[0].items {
        if let PackageItem::Stmt(stmt) = item
            && let StmtKind::NamespaceDef { metadata, .. } = &stmt.as_ref().kind
        {
            assert_eq!(metadata.len(), 1);
            assert_eq!(metadata[0].id, "Foo");
            found = true;
        }
    }
    assert!(found, "namespace definition not captured");
}

#[test]
fn function_metadata_on_method_and_ctor() {
    let class = class_of(
        "package { public class C { [Foo] public function C() {} [Bar] public function m():void {} } }",
    );
    let metas: Vec<Vec<String>> = class
        .members
        .iter()
        .map(|m| match &m.kind {
            StmtKind::Function(f) => f.metadata.iter().map(|m| m.id.to_string()).collect(),
            other => panic!("expected function, got {other:?}"),
        })
        .collect();
    assert_eq!(
        metas,
        vec![vec!["Foo".to_string()], vec!["Bar".to_string()]]
    );
}
