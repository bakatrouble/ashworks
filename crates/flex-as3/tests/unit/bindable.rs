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
        class.member_names().iter().any(|m| m == "var _title"),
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
        class.member_names().iter().any(|m| m == "var _count"),
        "{snap}"
    );
    assert!(
        class.member_names().iter().any(|m| m == "var internal"),
        "{snap}"
    );
    assert!(
        !class.member_names().iter().any(|m| m == "var _internal"),
        "{snap}"
    );
    println!("{snap}");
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
