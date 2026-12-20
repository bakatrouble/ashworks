use flex_css::NamespaceDecl;
use flex_css::matching::{FlexElement, selector_matches};
use flex_css::selector::{FlexSelector, parse_selector_list};
use selectors::parser::Selector;

fn compile(selector: &str, namespaces: &[NamespaceDecl]) -> Selector<FlexSelector> {
    let ast = parse_selector_list(selector).unwrap().pop().unwrap();
    ast.to_selectors(namespaces, &mut Vec::new(), 1).unwrap()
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

#[test]
fn structural_names_are_plain_states() {
    // Flex pseudo-classes are view-state names; names upstream `selectors`
    // treats structurally (`:root`, `:first-child`, legacy `:before`) must
    // still match only through the element's states, never structurally.
    for (pseudo, state) in [
        (":root", "root"),
        (":first-child", "first-child"),
        (":before", "before"),
    ] {
        let sel = compile(&format!("Button{pseudo}"), &[]);
        assert!(
            !selector_matches(&FlexElement::new("Button"), &sel),
            "{pseudo} without the state must not match"
        );
        let stated = FlexElement::new("Button").with_states(&[state]);
        assert!(
            selector_matches(&stated, &sel),
            "{pseudo} with the state must match"
        );
    }
}
