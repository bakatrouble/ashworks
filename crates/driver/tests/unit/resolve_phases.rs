//! Driver resolve-phase tests (public API only).
//!
//! Synthetic proof that `resolveInheritance` / `resolveNamespace` /
//! `resolveType` (and strict `resolveImportStatements`) do genuine
//! MultiName work in the driver — promotion to kinded dependencies,
//! history filing, symbol-table cache/registration — instead of the
//! former mark-only stubs: on the stub driver every history below is
//! empty, no kinded dependency appears, and the MultiName cache stays
//! cold. The fake compiler records MultiNames at the same transfer
//! points the ASC adapter harvests them (parse1 inheritance, analyze1
//! namespaces, analyze2 types/namespaces/imports); one end-to-end test
//! drives the real `AscAdapter` harvest.

use super::resolve_phases_harness::{PhaseFake, compile_one, dep_kinds, multi, seeded_symbols};
#[test]
fn resolve_phases_promote_multinames_to_kinded_dependencies() {
    let base = multi(&["foo"], "Base");
    let ns = multi(&["mx.core"], "mx_internal");
    let widget = multi(&["foo"], "Widget");
    let fake = PhaseFake {
        inheritance: vec![base.clone()],
        namespaces_p1: vec![ns.clone()],
        types_p2: vec![widget.clone()],
        ..PhaseFake::default()
    };
    let mut symbols = seeded_symbols();
    let link = compile_one(&fake, &mut symbols, false);
    let unit = &link.units[0];
    // Promoted QNames join dependencies with their Java category codes.
    assert_eq!(dep_kinds(unit, "foo.Base").as_deref(), Some("i"));
    assert_eq!(dep_kinds(unit, "mx.core.mx_internal").as_deref(), Some("n"));
    assert_eq!(dep_kinds(unit, "foo.Widget").as_deref(), Some("s"));
    // Sets drain; histories file the promotions (incl. resolveType's
    // types loop and resolveNamespace's analyze1-time promotion).
    assert!(unit.resolve_state.inheritance.is_empty());
    assert!(unit.resolve_state.namespaces.is_empty());
    assert!(unit.resolve_state.types.is_empty());
    assert_eq!(
        unit.resolve_state.inheritance_history,
        vec![(base.clone(), flex_ids::QName::parse_any("foo.Base"))]
    );
    assert_eq!(
        unit.resolve_state.namespace_history,
        vec![(
            ns.clone(),
            flex_ids::QName::parse_any("mx.core.mx_internal")
        )]
    );
    assert_eq!(
        unit.resolve_state.type_history,
        vec![(widget.clone(), flex_ids::QName::parse_any("foo.Widget"))]
    );
    // Symbol-table effects: MultiName cache + QName registration.
    assert_eq!(
        symbols.is_multi_name_resolved(&base),
        Some(flex_ids::QName::parse_any("foo.Base"))
    );
    assert_eq!(
        symbols
            .find_source_by_qname(&flex_ids::QName::from_parts("foo", "Base"))
            .as_deref(),
        Some("foo/Base.as")
    );
}

#[test]
fn resolve_type_retries_namespaces_recorded_at_analyze2() {
    // A namespace MultiName first recorded at analyze2 cannot be
    // promoted by resolveNamespace (already ran); resolveType's second
    // loop (`CompilerAPI.java:3610-3659`) owns it.
    let fake = PhaseFake {
        namespaces_p2: vec![multi(&["mx.core"], "mx_internal")],
        ..PhaseFake::default()
    };
    let mut symbols = seeded_symbols();
    let link = compile_one(&fake, &mut symbols, false);
    let unit = &link.units[0];
    assert_eq!(dep_kinds(unit, "mx.core.mx_internal").as_deref(), Some("n"));
    assert_eq!(unit.resolve_state.namespace_history.len(), 1);
    assert!(unit.resolve_state.namespaces.is_empty());
}

#[test]
fn unresolved_multinames_stay_unresolved() {
    let missing = multi(&["nope"], "Missing");
    let fake = PhaseFake {
        inheritance: vec![missing.clone()],
        types_p2: vec![multi(&["nope"], "Missing")],
        ..PhaseFake::default()
    };
    let mut symbols = seeded_symbols();
    let link = compile_one(&fake, &mut symbols, false);
    let unit = &link.units[0];
    assert_eq!(unit.resolve_state.inheritance, vec![missing.clone()]);
    assert_eq!(unit.resolve_state.types, vec![missing]);
    assert!(unit.resolve_state.inheritance_history.is_empty());
    assert!(dep_kinds(unit, "nope.Missing").is_none());
    assert!(
        symbols
            .is_multi_name_resolved(&multi(&["nope"], "Missing"))
            .is_none()
    );
}

#[test]
fn ambiguous_multiname_is_recorded_and_stays_unresolved() {
    let mut symbols = seeded_symbols();
    symbols.define_str("bar.Widget", "bar/Widget.as");
    let fake = PhaseFake {
        types_p2: vec![multi(&["foo", "bar"], "Widget")],
        ..PhaseFake::default()
    };
    let link = compile_one(&fake, &mut symbols, false);
    let unit = &link.units[0];
    assert_eq!(unit.resolve_state.types.len(), 1);
    assert_eq!(
        unit.resolve_state.ambiguous,
        vec![(
            multi(&["foo", "bar"], "Widget"),
            flex_ids::QName::parse_any("foo.Widget"),
            flex_ids::QName::parse_any("bar.Widget")
        )]
    );
    assert!(dep_kinds(unit, "foo.Widget").is_none());
    assert!(dep_kinds(unit, "bar.Widget").is_none());
}
