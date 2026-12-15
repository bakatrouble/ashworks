//! `manifest-parser-probe` adaptation: `ManifestParser.parse`
//! (`ManifestParser.java:42-90`) and its SAX handler
//! (`:106-166`) mapped onto `NamespaceManifests::load`
//! (`resolve/manifests.rs`), the Rust `NameMappings` port.
//!
//! Matching arms asserted here (see `docs/workflow/probe-adaptation.md`
//! util slice for the recorded divergences — colon-form storage,
//! duplicate handling, id-less components, `lookupOnly` tracking and
//! the SAX diagnostics have no equivalent in the hand-rolled scan):
//!
//! * a present file maps `id` → `class` under its namespace URI
//!   (`NameMappings.lookupClassName`, `:106-148` handler + `addClass`);
//! * a component with no `class` is logged and *not* mapped
//!   (`UndefinedClass`, handler `:113-117`);
//! * `class="*"` is still mapped (the handler logs `InvalidClassName`
//!   and falls through to `addClass`, `:118-147`);
//! * `lookupOnly` does not suppress the mapping itself — only the
//!   lookup-only registration differs (`Boolean.valueOf`, `:133-147`);
//! * a missing file is skipped silently (`FileNotFoundException`
//!   arm, `:55-59`) and a fatal-error document maps nothing
//!   (`fatalError` + the `parse` catch, `:73-76,161-166`).

use std::path::PathBuf;

use flex_compiler_core::NamespaceManifests;

const NS: &str = "http://ns.adobe.com/mxml/2009";

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_core_{}_{}", std::process::id(), name));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn load_one(name: &str, text: &str) -> (NamespaceManifests, PathBuf) {
    let dir = scratch_dir(name);
    let file = dir.join("manifest.xml");
    std::fs::write(&file, text).expect("write manifest");
    let mut manifests = NamespaceManifests::empty();
    let _loaded = manifests.load(&[(NS.to_string(), file.clone())]);
    (manifests, dir)
}

#[test]
fn manifest_maps_components_including_wildcard_class() {
    let (manifests, dir) = load_one(
        "probe_manifest_map",
        r#"<?xml version="1.0"?>
<components>
  <component id="Button" class="mx.controls.Button"/>
  <component id="Wild" class="*"/>
</components>
"#,
    );
    assert_eq!(
        manifests.lookup(NS, "Button"),
        Some("mx.controls.Button"),
        "id maps to its class under the namespace URI"
    );
    assert_eq!(
        manifests.lookup(NS, "Wild"),
        Some("*"),
        "class=\"*\" still registers (handler logs InvalidClassName but falls through)"
    );
    assert_eq!(manifests.lookup(NS, "Missing"), None);
    assert_eq!(
        manifests.lookup("http://other/ns", "Button"),
        None,
        "mappings are keyed by namespace URI"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn manifest_classless_component_is_not_mapped() {
    // Handler `:113-117`: null class logs `UndefinedClass` and returns
    // before `addClass` — the id never enters the mapping.
    let (manifests, dir) = load_one(
        "probe_manifest_classless",
        r#"<?xml version="1.0"?>
<components>
  <component id="NoClass"/>
  <component id="Button" class="mx.controls.Button"/>
</components>
"#,
    );
    assert_eq!(manifests.lookup(NS, "NoClass"), None);
    assert_eq!(manifests.lookup(NS, "Button"), Some("mx.controls.Button"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn manifest_lookup_only_entries_still_map() {
    // Handler `:133-147`: `lookupOnly` (Java `Boolean.valueOf`: only
    // "true" counts) adds a lookup-only registration *in addition to*
    // the normal mapping; `lookupOnly="maybe"` is false. Both entries
    // therefore resolve by id — only the extra registration is absent
    // in Rust (recorded gap).
    let (manifests, dir) = load_one(
        "probe_manifest_lookuponly",
        r#"<?xml version="1.0"?>
<components>
  <component id="Slash" class="mx/controls/CheckBox" lookupOnly="true"/>
  <component id="BadLookup" class="mx.controls.TextInput" lookupOnly="maybe"/>
</components>
"#,
    );
    assert_eq!(manifests.lookup(NS, "Slash"), Some("mx/controls/CheckBox"));
    assert_eq!(
        manifests.lookup(NS, "BadLookup"),
        Some("mx.controls.TextInput")
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn manifest_missing_file_loads_nothing() {
    // `parse` `:55-59`: `FileNotFoundException` (and a null file)
    // returns silently with no mappings.
    let dir = scratch_dir("probe_manifest_missing");
    let mut manifests = NamespaceManifests::empty();
    let loaded = manifests.load(&[(NS.to_string(), dir.join("no-such-manifest.xml"))]);
    assert_eq!(loaded, 0);
    assert!(manifests.is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn manifest_malformed_document_maps_nothing() {
    // The probe's fatal-error document: the mismatched end tag is a
    // SAX fatal (`fatalError` logs `ManifestError` and rethrows into
    // the `parse` catch). No component gains a complete id+class
    // pair before the fatal point, so the mapping stays empty —
    // Rust records no diagnostic for it (recorded gap).
    let (manifests, dir) = load_one(
        "probe_manifest_malformed",
        r#"<components><component id="x"></components>"#,
    );
    assert!(manifests.is_empty());
    assert_eq!(manifests.lookup(NS, "x"), None);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn manifest_resolve_class_name_wildcard_uri() {
    // `NameMappings.resolveClassName`: the "*" URI resolves to the
    // local name itself, and a manifest hit wins over both fallbacks.
    let (manifests, dir) = load_one(
        "probe_manifest_resolve",
        r#"<?xml version="1.0"?>
<components>
  <component id="Button" class="mx.controls.Button"/>
</components>
"#,
    );
    assert_eq!(
        manifests.resolve_class_name("*", "Widget"),
        Some("Widget".to_string())
    );
    assert_eq!(
        manifests.resolve_class_name(NS, "Button"),
        Some("mx.controls.Button".to_string())
    );
    std::fs::remove_dir_all(&dir).ok();
}
