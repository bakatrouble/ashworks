use flex_css::matching::{selector_matches, FlexElement};
use flex_css::selector::{parse_selector_list, FlexSelector};
use flex_css::NamespaceDecl;
use parcel_selectors::parser::Selector;

fn compile(selector: &str, namespaces: &[NamespaceDecl]) -> Selector<'static, FlexSelector> {
    let ast = parse_selector_list(selector).unwrap().pop().unwrap();
    ast.to_parcel(namespaces, &mut Vec::new(), 1).unwrap()
}

const MX: &str = "library://ns.adobe.com/flex/mx";

fn mx_namespaces() -> Vec<NamespaceDecl> {
    vec![NamespaceDecl {
        prefix: Some("mx".into()),
        uri: MX.into(),
        line: 1,
    }]
}

#[test]
fn type_selector_matches_tag() {
    let sel = compile("Button", &[]);
    assert!(selector_matches(&FlexElement::new("Button"), &sel));
    assert!(!selector_matches(&FlexElement::new("Panel"), &sel));
}

#[test]
fn namespaced_type_requires_uri() {
    let ns = mx_namespaces();
    let sel = compile("mx|Button", &ns);
    let ok = FlexElement::new("Button").with_namespace(MX);
    assert!(selector_matches(&ok, &sel));
    assert!(!selector_matches(&FlexElement::new("Button"), &sel));
}

#[test]
fn class_and_state_conditions() {
    let sel = compile("Button.bold:up", &[]);
    let base = FlexElement::new("Button").with_classes(&["bold"]);
    assert!(!selector_matches(&base, &sel));
    let up = FlexElement::new("Button")
        .with_classes(&["bold"])
        .with_states(&["up"]);
    assert!(selector_matches(&up, &sel));
    let over = FlexElement::new("Button")
        .with_classes(&["bold"])
        .with_states(&["over"]);
    assert!(!selector_matches(&over, &sel));
}

#[test]
fn global_class_matches_any_tag() {
    let sel = compile(".global", &[]);
    assert!(selector_matches(
        &FlexElement::new("Anything").with_classes(&["global"]),
        &sel
    ));
    assert!(!selector_matches(&FlexElement::new("Anything"), &sel));
}

#[test]
fn id_condition() {
    let sel = compile("mx|Application#main", &mx_namespaces());
    let ok = FlexElement::new("Application")
        .with_namespace(MX)
        .with_id("main");
    assert!(selector_matches(&ok, &sel));
    let other = FlexElement::new("Application")
        .with_namespace(MX)
        .with_id("other");
    assert!(!selector_matches(&other, &sel));
}

#[test]
fn descendant_chain() {
    let sel = compile("Panel Button", &[]);
    let child = FlexElement::new("Button").with_parent(FlexElement::new("Panel"));
    assert!(selector_matches(&child, &sel));
    let orphan = FlexElement::new("Button");
    assert!(!selector_matches(&orphan, &sel));
    let nested = FlexElement::new("Button")
        .with_parent(FlexElement::new("Group").with_parent(FlexElement::new("Panel")));
    assert!(selector_matches(&nested, &sel));
}

#[test]
fn universal_matches_everything() {
    let sel = compile("*", &[]);
    assert!(selector_matches(&FlexElement::new("Whatever"), &sel));
}
