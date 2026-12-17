//! Bindable fixtures through the public pass entry points.

use crate::fixtures::binding;
use crate::helpers::run_bindable;

/// General backing-name shape for property `prop`: an underscore,
/// hash digits, then `prop`. The digits are an implementation detail
/// of the current naming-hash family (they differ between hash
/// algorithms), so tests assert this shape — suffix, non-empty digit
/// infix, distinctness from the property itself — never one frozen
/// hash value. An optional leading `-` covers the `i32::MIN`
/// Java-abs edge.
fn is_backing_name(name: &str, prop: &str) -> bool {
    let Some(digits) = name
        .strip_prefix('_')
        .and_then(|rest| rest.strip_suffix(prop))
    else {
        return false;
    };
    let digits = digits.strip_prefix('-').unwrap_or(digits);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// Member-name (`var x` / `fn x` / `get x` / `set x`) is a backing
/// name for `prop`, whatever member kind carries it.
fn member_is_backing(member: &str, prop: &str) -> bool {
    ["var ", "fn ", "get ", "set "]
        .iter()
        .filter_map(|prefix| member.strip_prefix(prefix))
        .any(|name| is_backing_name(name, prop))
}

/// The backing `var` generated for `prop`, found by shape.
fn backing_var<'a>(class: &'a flex_as3::ast::ClassDef, prop: &str) -> &'a flex_as3::ast::VarDef {
    class
        .members
        .iter()
        .find_map(|m| match m {
            flex_as3::ast::Member::Var(v) if is_backing_name(&v.name, prop) => Some(v),
            _ => None,
        })
        .unwrap_or_else(|| panic!("backing var for {prop}"))
}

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
    // The public var is replaced by a backing slot (hash-shaped name
    // ending in the property), with generated accessors under the
    // original property name.
    let title_backing = backing_var(class, "title");
    assert!(is_backing_name(&title_backing.name, "title"), "{snap}");
    assert!(
        !class.member_names().iter().any(|m| m == "var title"),
        "original var replaced by backing: {snap}"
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
    let _ = backing_var(class, "count");
    assert!(
        class.member_names().iter().any(|m| m == "var internal"),
        "{snap}"
    );
    assert!(
        !class
            .member_names()
            .iter()
            .any(|m| member_is_backing(m, "internal")),
        "no backing for unwrapped member: {snap}"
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
    // Hash-shaped backings for all three; Java `ensureNonPublic`
    // keeps the original visibility (reference: protected/internal
    // slot ns survive, private stays private).
    for (prop, want) in [
        ("title", flex_as3::ast::Visibility::Protected),
        ("label", flex_as3::ast::Visibility::Internal),
        ("secret", flex_as3::ast::Visibility::Private),
    ] {
        let v = backing_var(class, prop);
        assert_eq!(v.vis, want, "backing for {prop}: {snap}");
    }
    // One backing per wrapped property, all distinct.
    let mut backings: Vec<&str> = ["title", "label", "secret"]
        .iter()
        .map(|prop| backing_var(class, prop).name.as_str())
        .collect();
    backings.sort_unstable();
    backings.dedup();
    assert_eq!(backings.len(), 3, "distinct backings: {snap}");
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
            .any(|m| member_is_backing(m, "title")),
        "no backing for skipped protected var: {snap}"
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
    // User setter renamed to the backing name (kept), generated
    // setter reads via the getter and assigns through the renamed
    // setter — the same backing name the class carries, whatever its
    // hash digits are.
    let names = class.member_names();
    let renamed = names
        .iter()
        .filter_map(|m| m.strip_prefix("set "))
        .find(|name| is_backing_name(name, "label"))
        .unwrap_or_else(|| panic!("renamed user setter: {snap}"));
    assert!(setter.body_summary.contains("this.label"), "{snap}");
    assert!(
        setter
            .body_summary
            .contains(&format!("this.{renamed} = value")),
        "generated setter assigns via renamed setter {renamed}: {snap}"
    );
    println!("{snap}");
}

/// Run bindable with real reflection (`build_class_infos`), unlike
/// `run_bindable`'s empty type table.
fn run_bindable_typed(program: &mut flex_as3::ast::Program) -> String {
    use flex_as3::passes::{Extension, Level};
    let types = flex_as3::lowering::build_class_infos(program);
    let mut ext = flex_as3::binding::BindableExtension::new();
    let d1 = ext.parse1(program, &types);
    assert!(d1.iter().all(|d| d.level != Level::Error), "{d1:?}");
    let d2 = ext.parse2(program, &types);
    assert!(d2.iter().all(|d| d.level != Level::Error), "{d2:?}");
    flex_as3::ast::render(program)
}

fn assert_no_forwarders(snap: &str, class: &flex_as3::ast::ClassDef) {
    let names = class.member_names();
    assert!(
        !names.iter().any(|m| m == "var _bindingEventDispatcher"),
        "no dispatcher slot: {snap}"
    );
    for fwd in [
        "fn addEventListener",
        "fn dispatchEvent",
        "fn hasEventListener",
        "fn removeEventListener",
        "fn willTrigger",
    ] {
        assert!(
            !names.iter().any(|m| m == fwd),
            "no forwarder {fwd}: {snap}"
        );
    }
    // Wrappers still generated (the class is bindable; only the
    // IEventDispatcher implementation is inherited).
    assert!(names.iter().any(|m| m == "fn get title"), "{snap}");
    assert!(names.iter().any(|m| m == "fn set title"), "{snap}");
}

/// Java `Info.implementsInterface` (Info.java:301-335) recurses
/// through direct interfaces' bases (`extendsInterface` /
/// `implementsInterface` on `InterfaceInfo`): a class implementing
/// an in-program sub-interface of `IEventDispatcher` already
/// implements it, so `BindableSecondPassEvaluator` (lines 216-219)
/// does not set `needsToImplementIEventDispatcher` and emits no
/// `_bindingEventDispatcher` forwarders.
#[test]
fn doc_implementing_iedispatcher_subinterface_gets_no_forwarders() {
    let mut p = binding::doc_implements_iedispatcher_subinterface();
    let snap = run_bindable_typed(&mut p);
    let doc = p.classes.iter().find(|c| c.name == "Doc").unwrap();
    assert_no_forwarders(&snap, doc);
    assert!(
        !doc.interfaces
            .iter()
            .any(|i| i.contains("IEventDispatcher") && i != "IDisp"),
        "no direct IEventDispatcher trait added: {snap}"
    );
}

/// Same rule through the superclass chain: `ClassInfo`
/// (ClassInfo.java:229-239) recurses into `baseClassInfo`, whose
/// direct interface is the sub-interface above.
#[test]
fn sub_of_iedispatcher_subinterface_base_gets_no_forwarders() {
    let mut p = binding::sub_of_iedispatcher_subinterface_base();
    let snap = run_bindable_typed(&mut p);
    let sub = p.classes.iter().find(|c| c.name == "Sub").unwrap();
    assert_no_forwarders(&snap, sub);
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
