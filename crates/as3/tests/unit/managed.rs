//! Managed fixtures through the public pass entry points.

use crate::fixtures::binding;
use crate::fixtures::managed as managed_fix;
use crate::helpers::types_of;
use flex_as3::ast::render;
use flex_as3::managed::{self as managed_mod, ManagedExtension};
use flex_as3::passes::Extension;
use flex_as3::passes::Level;

#[test]
fn fixture_managed_wraps_with_bookkeeping() {
    let mut p = managed_fix::employee();
    let before = render(&p);
    let types = types_of(&p);
    let mut ext = ManagedExtension::new();
    let d1 = ext.parse1(&mut p, &types);
    assert!(d1.is_empty(), "{d1:?}");
    // Manual-mode `scratch` pruned; rest collected.
    let names: Vec<_> = ext.plan["Employee"]
        .accessors
        .iter()
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(names, vec!["name", "uid", "manager"]);
    assert_eq!(
        ext.plan["Employee"]
            .accessors
            .iter()
            .find(|a| a.name == "manager")
            .unwrap()
            .mode,
        managed_mod::ManagedMode::Assoc
    );
    let d2 = ext.parse2(&mut p, &types);
    assert!(d2.is_empty(), "{d2:?}");
    let class = &p.classes[0];
    // Reference shape: only IManaged is added to the interface
    // list (IEventDispatcher comes via IManaged itself).
    assert!(
        class.interfaces.iter().any(|i| i.contains("IManaged")),
        "{before}"
    );
    assert!(
        !class
            .interfaces
            .iter()
            .any(|i| i.contains("IEventDispatcher")),
        "{before}"
    );
    assert!(ext.plan["Employee"].needs_imanaged);
    assert!(ext.plan["Employee"].needs_event_dispatcher);
    // Backing vars renamed with Java hash mangling; the uid var
    // backs the generated IManaged uid pair; internal vars and
    // the _eventDispatcher delegation are present.
    for expected in [
        "var _2369371622name",
        "var _1556604621uid",
        "var _991397836manager",
        "fn get uid",
        "fn set uid",
        "var referencedIds",
        "var destination",
        "var _eventDispatcher",
        "fn addEventListener",
    ] {
        assert!(
            class.member_names().iter().any(|m| m == expected),
            "missing {expected}: {before}"
        );
    }
    let set_manager = class
        .members
        .iter()
        .find_map(|m| match m {
            flex_as3::ast::Member::Method(d) if d.name == "set manager" => Some(d),
            _ => None,
        })
        .expect("managed setter");
    assert!(
        set_manager.body_summary.contains("Managed.setProperty"),
        "{before}"
    );
    assert!(set_manager.body_summary.contains("oldValue"), "{before}");
    // The generated declaration is real, compilable AS3.
    let src = format!("package __R {{ class __C {{ {} }} }}", set_manager.decl);
    asc_frontend::parser::parse(&src).expect("managed setter parses");
    println!("--- before ---\n{before}--- after ---\n{}", render(&p));
}

#[test]
fn fixture_managed_bad_uid_and_stray_tag() {
    // Non-String uid is an error (InvalidUIDType).
    let mut p = managed_fix::bad_uid();
    let types = types_of(&p);
    let mut ext = ManagedExtension::new();
    let diags = ext.parse1(&mut p, &types);
    assert!(diags.iter().any(|d| d.level == Level::Error), "{diags:?}");
    // [Managed] member outside a [Managed] class is an error.
    let mut p = binding::prop_bindable_var();
    if let flex_as3::ast::Member::Var(v) = &mut p.classes[0].members[0] {
        v.metadata.push(flex_as3::ast::Metadata::plain("Managed"));
    }
    let types = types_of(&p);
    let mut ext = ManagedExtension::new();
    let diags = ext.parse1(&mut p, &types);
    assert!(diags.iter().any(|d| d.level == Level::Error), "{diags:?}");
    println!("{diags:?}");
}
