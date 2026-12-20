use flex_css::NamespaceDecl;
use flex_css::selector::{SelectorAst, parse_selector_list};

fn parse_one(s: &str) -> SelectorAst {
    parse_selector_list(s).unwrap().pop().unwrap()
}

#[test]
fn type_and_namespaced_type() {
    let a = parse_one("mx|Button");
    assert_eq!(a.parts.len(), 1);
    assert_eq!(a.parts[0].ns_prefix.as_deref(), Some("mx"));
    assert_eq!(a.parts[0].type_name.as_deref(), Some("Button"));
    assert_eq!(a.parts[0].subject(), "Button");

    let b = parse_one("TextInput");
    assert_eq!(b.parts[0].ns_prefix, None);
    assert_eq!(b.parts[0].subject(), "TextInput");
}

#[test]
fn class_id_pseudo_compound() {
    let a = parse_one("Button.bold:up");
    let p = &a.parts[0];
    assert_eq!(p.type_name.as_deref(), Some("Button"));
    assert_eq!(p.classes, vec!["bold"]);
    assert_eq!(p.pseudo_classes, vec!["up"]);

    let b = parse_one(".global");
    assert_eq!(b.parts[0].type_name, None);
    assert_eq!(b.parts[0].classes, vec!["global"]);
    assert_eq!(b.parts[0].subject(), "");

    let c = parse_one("mx|Application#main");
    assert_eq!(c.parts[0].id.as_deref(), Some("main"));
}

#[test]
fn descendant_and_groups() {
    let a = parse_one("Panel Button");
    assert_eq!(a.parts.len(), 2);
    let g = parse_selector_list("Button, .global").unwrap();
    assert_eq!(g.len(), 2);
}

#[test]
fn unsupported_selectors_rejected() {
    for bad in ["A > B", "A + B", "A[foo]", "::before", "A:not(B)", "|E", ""] {
        assert!(parse_selector_list(bad).is_err(), "{bad}");
    }
}

#[test]
fn selectors_conversion_keeps_namespace() {
    let ns = vec![NamespaceDecl {
        prefix: Some("mx".into()),
        uri: "library://ns.adobe.com/flex/mx".into(),
        line: 1,
    }];
    let mut warnings = Vec::new();
    let sel = parse_one("mx|Button.bold")
        .to_selectors(&ns, &mut warnings, 1)
        .unwrap();
    assert!(warnings.is_empty());
    // LocalName + Class + Namespace = specificity (0,1,1).
    assert_eq!(sel.specificity(), 0x401);
}

#[test]
fn unknown_prefix_warns_and_degrades() {
    let mut warnings = Vec::new();
    let sel = parse_one("nope|Button")
        .to_selectors(&[], &mut warnings, 7)
        .unwrap();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].line, 7);
    let _ = sel;
}
