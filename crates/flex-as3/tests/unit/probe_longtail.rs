//! Java-derived `ManagedClassInfo` bookkeeping (longtail probe
//! adaptation for the `ManagedClassInfo` arm of `as3-probe`).
//!
//! Java reference (`modules/compiler/.../as3/managed/
//! ManagedClassInfo.java:45-143`): modes are `MODE_HIER = 0`
//! (default), `MODE_ASSOC = 1`, `MODE_MANUAL = 2`;
//! `getPropertyMode` returns `MODE_HIER` for an unset property
//! and `hasExplicitMode` is false until `setPropertyMode` is
//! called; `isTransientProperty` is false when no transient set
//! was installed (`setTransientProperties(null)` arm) and
//! otherwise consults the set; `isAssociative` is
//! `getPropertyMode(...) == MODE_ASSOC`;
//! `needsAdditionalInterfaces()` is
//! `needsToImplementIEventDispatcher || needsToImplementIManaged`.
//!
//! The Rust port has no setter/getter API: the bookkeeping lives
//! on the public `ManagedAccessor`/`ManagedInfo` fields filled
//! by `managed::first_pass`. The default-mode, explicit-mode,
//! and lazy-transient arms are asserted through those fields;
//! the interface-flag defaults are the `ManagedInfo::default()`
//! fields (the second-pass computation of both flags is covered
//! by `managed.rs`). The probe's direct-call arms
//! (`setPropertyMode`, `isAssociative(null)`,
//! `removeOriginalMetaData(null)`) have no Rust surface —
//! probe-adaptation.md.

use crate::fixtures::managed as managed_fix;
use flex_as3::ast::Metadata;
use flex_as3::managed::{self as managed_mod, ManagedInfo};
use flex_as3::metadata::scrape;
use std::collections::HashMap;

#[test]
fn managed_accessor_defaults_to_hierarchical_not_explicit() {
    // getPropertyMode default: an accessor with no member-level
    // [Managed(mode=…)] is MODE_HIER with hasExplicitMode=false
    // (the `name`/`uid` rows of the employee fixture); the
    // [Managed(mode="association")] row records MODE_ASSOC as
    // explicit (isAssociative).
    let program = managed_fix::employee();
    let (plan, diags) = managed_mod::first_pass(&program, None);
    assert!(diags.is_empty(), "{diags:?}");
    let info = &plan["Employee"];
    let by_name = |name: &str| {
        info.accessors
            .iter()
            .find(|a| a.name == name)
            .unwrap_or_else(|| panic!("accessor {name} registered"))
    };
    let name = by_name("name");
    assert_eq!(name.mode, managed_mod::ManagedMode::Hier);
    assert!(!name.mode_explicit);
    assert!(!name.is_transient, "no transient set installed");
    let manager = by_name("manager");
    assert_eq!(manager.mode, managed_mod::ManagedMode::Assoc);
    assert!(manager.mode_explicit, "member mode was explicitly recorded");
    assert!(!manager.is_transient);
}

#[test]
fn managed_lazy_destination_marks_named_accessor_transient() {
    // setTransientProperties(dest lazy associations): properties
    // listed for the class's destination are transient; others
    // are not (isTransientProperty set-membership arm).
    let mut program = managed_fix::employee();
    let class_meta = &mut program.classes[0].metadata[0];
    *class_meta = Metadata {
        id: "Managed".into(),
        args: vec![("destination".into(), "dest".into())],
        positional: vec![],
    };
    let lazy: HashMap<String, Vec<String>> =
        HashMap::from([("dest".to_string(), vec!["name".to_string()])]);
    let (plan, diags) = managed_mod::first_pass(&program, Some(&lazy));
    assert!(diags.is_empty(), "{diags:?}");
    let info = &plan["Employee"];
    let is_transient = |name: &str| {
        info.accessors
            .iter()
            .find(|a| a.name == name)
            .unwrap_or_else(|| panic!("accessor {name} registered"))
            .is_transient
    };
    assert!(is_transient("name"), "lazy association prop is transient");
    assert!(!is_transient("uid"), "unlisted prop stays non-transient");
    assert!(!is_transient("manager"));
    // Without the lazy table the destination arm warns instead
    // of marking (LazyAssociationsRequireServicesConfiguration).
    let (plan_none, diags_none) = managed_mod::first_pass(&program, None);
    assert!(
        !diags_none.is_empty(),
        "lazy without services warns: {diags_none:?}"
    );
    let name_none = plan_none["Employee"]
        .accessors
        .iter()
        .find(|a| a.name == "name")
        .expect("name accessor");
    assert!(!name_none.is_transient);
}

#[test]
fn metadata_string_scrape_matches_parser_probe_arms() {
    // MetaDataParser.parse wraps the string in [] and parses it
    // (`MetaDataParser.java:48-53`): "Bindable" yields a plain
    // metadata with no args; "Event(name=\"foo\")" yields a
    // key=value arg. The Rust string-scrape analogue is
    // `metadata::scrape`. (The malformed "bogus(" arm logs
    // InvalidMetadataFormatError and returns null in Java; the
    // Rust scrape drops it silently — recorded gap.)
    let plain = scrape("[Bindable]");
    assert_eq!(plain.len(), 1);
    assert_eq!(plain[0].meta.id, "Bindable");
    assert!(plain[0].meta.args.is_empty() && plain[0].meta.positional.is_empty());
    let event = scrape("[Event(name=\"foo\")]");
    assert_eq!(event.len(), 1);
    assert_eq!(event[0].meta.id, "Event");
    assert_eq!(event[0].meta.value("name"), Some("foo"));
}

#[test]
fn managed_info_interface_flags_default_false() {
    // needsToImplementIEventDispatcher / needsToImplementIManaged
    // default false (needsAdditionalInterfaces() == false) until
    // the second pass computes them.
    let info = ManagedInfo::default();
    assert!(!info.needs_imanaged);
    assert!(!info.needs_event_dispatcher);
    assert!(info.accessors.is_empty());
    assert_eq!(info.destination, None);
}
