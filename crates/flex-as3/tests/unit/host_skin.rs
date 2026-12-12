//! HostComponent and SkinPart fixtures (public pass entry points).

use crate::fixtures::{host_component, skin_part};
use crate::helpers::types_of;
use flex_as3::ast::render;
use flex_as3::binding::BindableExtension;
use flex_as3::host_component::HostComponentExtension;
use flex_as3::passes::Extension;
use flex_as3::passes::Level;
use flex_as3::skin_part::SkinPartExtension;

#[test]
fn fixture_host_component_inject_then_bindable() {
    // Mirrors the pipeline: HostComponent parse1/parse2 run before
    // Bindable, so the injected var gets wrapped.
    let mut p = host_component::skin_and_host();
    let before = render(&p);
    let types = types_of(&p);
    let mut host = HostComponentExtension::default();
    assert!(host.parse1(&mut p, &types).is_empty());
    assert_eq!(
        host.host_types.get("MySkin").map(String::as_str),
        Some("com.example.MyComponent")
    );
    assert!(
        host.dependencies
            .iter()
            .any(|d| d.contains("IEventDispatcher"))
    );
    assert!(host.parse2(&mut p, &types).is_empty());
    let skin = &p.classes[0];
    assert!(
        skin.member_names().iter().any(|m| m == "var hostComponent"),
        "{before}"
    );
    // Bindable now sees and wraps the injected var.
    let mut bindable = BindableExtension::new();
    assert!(bindable.parse1(&mut p, &types).is_empty());
    assert!(bindable.parse2(&mut p, &types).is_empty());
    let skin = &p.classes[0];
    assert!(
        skin.member_names()
            .iter()
            .any(|m| m == "var _213507019hostComponent"),
        "{before}"
    );
    // generate: required parts + states all present → clean.
    let diags = host.generate(&mut p, &types);
    assert!(diags.is_empty(), "{diags:?}");
    println!("--- before ---\n{before}--- after ---\n{}", render(&p));
}

#[test]
fn fixture_host_component_missing_part_and_declared() {
    // Missing required part → error by default, warning when flagged.
    let mut p = host_component::skin_missing_part();
    let types = types_of(&p);
    let mut host = HostComponentExtension::default();
    assert!(host.parse1(&mut p, &types).is_empty());
    assert!(host.parse2(&mut p, &types).is_empty());
    let diags = host.generate(&mut p, &types);
    assert!(diags.iter().any(|d| d.level == Level::Error), "{diags:?}");
    let mut p = host_component::skin_missing_part();
    let types = types_of(&p);
    let mut host = HostComponentExtension::new(true);
    assert!(host.parse1(&mut p, &types).is_empty());
    assert!(host.parse2(&mut p, &types).is_empty());
    let diags = host.generate(&mut p, &types);
    assert!(diags.iter().any(|d| d.level == Level::Warning), "{diags:?}");
    assert!(!diags.iter().any(|d| d.level == Level::Error), "{diags:?}");
    // Already-declared hostComponent is not duplicated.
    let mut p = host_component::skin_declares_host();
    let types = types_of(&p);
    let mut host = HostComponentExtension::default();
    assert!(host.parse1(&mut p, &types).is_empty());
    assert!(host.parse2(&mut p, &types).is_empty());
    let count = p.classes[0]
        .member_names()
        .iter()
        .filter(|m| m.as_str() == "var hostComponent")
        .count();
    assert_eq!(count, 1);
    println!("{diags:?}");
}

// ---- SkinPart ----

#[test]
fn fixture_skin_part_accessor_synthesis() {
    let mut p = skin_part::skinnable();
    let before = render(&p);
    let types = types_of(&p);
    let mut ext = SkinPartExtension::new();
    assert!(ext.parse2(&mut p, &types).is_empty());
    // Static backing var holds the {name: required} map in order.
    let backing = p.classes[0]
        .members
        .iter()
        .find_map(|m| match m {
            flex_as3::ast::Member::Var(v) if v.name == "_skinParts" => Some(v.clone()),
            _ => None,
        })
        .expect("backing var");
    assert!(backing.is_static && !backing.is_public(), "{before}");
    assert_eq!(
        backing.initializer.as_deref(),
        Some("{labelDisplay: true, iconDisplay: false}")
    );
    // Protected override getter appended after the backing var.
    let names = p.classes[0].member_names();
    let back_idx = names.iter().position(|m| m == "var _skinParts").unwrap();
    let get_idx = names.iter().position(|m| m == "fn get skinParts").unwrap();
    assert!(back_idx < get_idx, "{names:?}");
    // Second run is idempotent; plain classes untouched.
    assert!(ext.parse2(&mut p, &types).is_empty());
    assert_eq!(names.len(), p.classes[0].member_names().len());
    let mut plain = skin_part::plain();
    let plain_before = render(&plain);
    let plain_types = types_of(&plain);
    assert!(ext.parse2(&mut plain, &plain_types).is_empty());
    assert_eq!(render(&plain), plain_before);
    println!("--- before ---\n{before}--- after ---\n{}", render(&p));
}

// ---- Managed ----
