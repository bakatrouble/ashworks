//! Bindable fixtures through the public pass entry points.

use crate::fixtures::binding;
use crate::helpers::run_bindable;

#[test]
fn fixture_class_level_bindable_var() {
    let mut p = binding::class_bindable_var();
    let snap = run_bindable(&mut p);
    let class = &p.classes[0];
    assert!(
        class
            .interfaces
            .iter()
            .any(|i| i.contains("IEventDispatcher")),
        "{snap}"
    );
    assert!(
        class
            .member_names()
            .iter()
            .any(|m| m == "var _110371416title"),
        "{snap}"
    );
    assert!(
        class.member_names().iter().any(|m| m == "fn get title"),
        "{snap}"
    );
    assert!(
        class.member_names().iter().any(|m| m == "fn set title"),
        "{snap}"
    );
    assert!(
        class
            .member_names()
            .iter()
            .any(|m| m == "var _bindingEventDispatcher"),
        "{snap}"
    );
    println!("{snap}");
}

#[test]
fn fixture_prop_level_bindable_var_only() {
    let mut p = binding::prop_bindable_var();
    let snap = run_bindable(&mut p);
    let class = &p.classes[0];
    // only `count` wrapped; `internal` untouched, no backing var
    assert!(
        class
            .member_names()
            .iter()
            .any(|m| m == "var _94851343count"),
        "{snap}"
    );
    assert!(
        class.member_names().iter().any(|m| m == "var internal"),
        "{snap}"
    );
    assert!(
        !class
            .member_names()
            .iter()
            .any(|m| m == "var _570410685internal"),
        "{snap}"
    );
    println!("{snap}");
}

/// Generated accessor for `name` on the mini tree.
fn generated_decl(class: &flex_as3::ast::ClassDef, name: &str) -> String {
    class
        .members
        .iter()
        .find_map(|m| match m {
            flex_as3::ast::Member::Method(d) if d.name == name => Some(d.decl.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("generated {name}"))
}

#[test]
fn fixture_prop_level_bindable_nonpublic_vars() {
    let mut p = binding::prop_bindable_nonpublic_vars();
    let snap = run_bindable(&mut p);
    let class = &p.classes[0];
    // Hash backings for all three; Java `ensureNonPublic` keeps the
    // original visibility (reference: protected/internal slot ns
    // survive, private stays private).
    for (backing, want) in [
        ("_110371416title", flex_as3::ast::Visibility::Protected),
        ("_102727412label", flex_as3::ast::Visibility::Internal),
        ("_906277200secret", flex_as3::ast::Visibility::Private),
    ] {
        let v = class
            .members
            .iter()
            .find_map(|m| match m {
                flex_as3::ast::Member::Var(v) if v.name == backing => Some(v),
                _ => None,
            })
            .unwrap_or_else(|| panic!("backing {backing}: {snap}"));
        assert_eq!(v.vis, want, "{snap}");
    }
    // Generated accessors keep the original visibility keyword.
    assert!(
        generated_decl(class, "get title").contains("protected function get title()"),
        "{snap}"
    );
    assert!(
        generated_decl(class, "set title").contains("protected function set title("),
        "{snap}"
    );
    assert!(
        generated_decl(class, "get label").contains("internal function get label()"),
        "{snap}"
    );
    assert!(
        generated_decl(class, "get secret").contains("private function get secret()"),
        "{snap}"
    );
    assert!(
        generated_decl(class, "set secret").contains("private function set secret("),
        "{snap}"
    );
}

#[test]
fn fixture_class_level_nonpublic_members() {
    let mut p = binding::class_level_nonpublic_members();
    let snap = run_bindable(&mut p);
    let class = &p.classes[0];
    // Protected var: public-only sweep skips it (no backing/accessors).
    assert!(
        class.member_names().iter().any(|m| m == "var title"),
        "protected var untouched: {snap}"
    );
    assert!(
        !class
            .member_names()
            .iter()
            .any(|m| m == "var _110371416title"),
        "{snap}"
    );
    // Protected pair: swept, generated setter is protected.
    assert!(
        generated_decl(class, "set w").contains("protected function set w("),
        "{snap}"
    );
}

#[test]
fn fixture_getter_setter_pair() {
    let mut p = binding::getter_setter_pair();
    let snap = run_bindable(&mut p);
    let class = &p.classes[0];
    // user getter kept, setter re-emitted wrapped
    assert!(
        class.member_names().iter().any(|m| m == "get label"),
        "{snap}"
    );
    assert!(
        class.member_names().iter().any(|m| m == "fn set label"),
        "{snap}"
    );
    let setter = class
        .members
        .iter()
        .find_map(|m| match m {
            flex_as3::ast::Member::Method(d) if d.name == "set label" => Some(d),
            _ => None,
        })
        .expect("wrapped setter");
    assert!(setter.body_summary.contains("oldValue"), "{snap}");
    assert!(
        setter.body_summary.contains("PropertyChangeEvent"),
        "{snap}"
    );
    // User setter renamed (kept), generated setter reads via the
    // getter and assigns through the renamed setter.
    assert!(
        class
            .member_names()
            .iter()
            .any(|m| m == "set _102727412label"),
        "{snap}"
    );
    assert!(setter.body_summary.contains("this.label"), "{snap}");
    assert!(
        setter.body_summary.contains("this._102727412label = value"),
        "{snap}"
    );
    println!("{snap}");
}

#[test]
fn fixture_static_bindable_var() {
    let mut p = binding::static_var();
    let snap = run_bindable(&mut p);
    let class = &p.classes[0];
    assert!(
        class
            .member_names()
            .iter()
            .any(|m| m == "var _staticBindingEventDispatcher"),
        "{snap}"
    );
    assert!(
        class
            .member_names()
            .iter()
            .any(|m| m == "fn staticEventDispatcher"),
        "{snap}"
    );
    println!("{snap}");
}
