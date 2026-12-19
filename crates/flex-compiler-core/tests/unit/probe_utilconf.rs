//! Utilconf collections/naming probe adaptations: `MimeMappings`
//! default-table lookups (`MimeMappings.java:29-77,237-253`),
//! `NameMappings.resolveClassName` package-form fallback + the
//! `StyleModule` colon-to-dot fold (`NameMappings.java:106-148`,
//! `StyleModule.java:810-822`), `CompilationUnit` definition/
//! dependency set dedup (`QNameList.java:59-67`,
//! `SwcDependencyInfoImpl.java:104-115`), unresolved-`MultiName` set
//! dedup + history suppression (`CompilationUnit.java:176-195`,
//! `As3Compiler.java:1201-1204`), and `NameFormatter` source-name
//! derivation (`NameFormatter.java:192-232`) via
//! `derive_mxml_class_in`.
//!
//! Already covered on master and not re-tested: `QNameSet`/`MultiName`
//! folds in `probe_as3type.rs`/`resolve_phases.rs`, manifest
//! lookup/`*` fallback in `probe_manifest.rs`, the first MIME rows in
//! `sourcepath_resolve.rs`, and leading-slash `SourcePath.resolve`
//! there too.

use flex_compiler_core::adapters::derive_mxml_class_in;
use flex_compiler_core::{
    CompilationUnit, MultiName, NamespaceManifests, Source, UnitResolveState, mime_extension,
};

#[test]
fn mime_extension_covers_default_table_rows_not_yet_pinned() {
    // `MimeMappings` ctor `:53-77`: `findExtension` returns the `[0]`
    // entry for multi-extension types (`:237-253`).
    assert_eq!(mime_extension("text/fxg"), Some(".fxg"));
    assert_eq!(mime_extension("text/css"), Some(".css"));
    assert_eq!(mime_extension("text/properties"), Some(".properties"));
    assert_eq!(mime_extension("image/png"), Some(".png"));
    assert_eq!(mime_extension("image/gif"), Some(".gif"));
    assert_eq!(
        mime_extension("image/svg"),
        Some(".svg") /* [0] of {.svg, .svgz} */
    );
    assert_eq!(mime_extension("audio/mpeg"), Some(".mp3"));
    assert_eq!(
        mime_extension("application/x-shockwave-flash"),
        Some(".swf")
    );
    assert_eq!(mime_extension("text/xml"), Some(".xml"));
}

#[test]
fn mime_extension_covers_font_and_multi_extension_rows() {
    // Remaining ctor rows (`:71-76`): font types plus the `[0]`
    // entry rule for the `{.tiff, .tif}` / `{.jpg, .jpeg}` sets.
    assert_eq!(mime_extension("application/x-font-truetype"), Some(".ttf"));
    assert_eq!(
        mime_extension("application/x-font-truetype-collection"),
        Some(".ttc")
    );
    assert_eq!(mime_extension("application/x-font-opentype"), Some(".otf"));
    assert_eq!(mime_extension("application/x-dfont"), Some(".dfont"));
    assert_eq!(mime_extension("application/x-pbj"), Some(".pbj"));
    assert_eq!(
        mime_extension("image/tiff"),
        Some(".tiff") /* [0] of {.tiff, .tif} */
    );
    assert_eq!(
        mime_extension("image/jpg"),
        Some(".jpg") /* [0] of {.jpg, .jpeg} */
    );
}

#[test]
fn mime_extension_misses_unregistered_constants_and_case() {
    // `FONT` (`:47`) and `SKIN` (`:51`) are declared constants the
    // ctor never registers, and map keys are case-sensitive
    // `HashMap` keys: all three read as Java `null` from
    // `findExtension`. (The `SVG_XML` constant is registered by the
    // port but not the reference — recorded gap, not asserted.)
    assert_eq!(mime_extension("application/x-font"), None);
    assert_eq!(mime_extension("skin"), None);
    assert_eq!(mime_extension("TEXT/MXML"), None);
}

#[test]
fn resolve_class_name_package_wildcard_and_colon_fold() {
    // `NameMappings.resolveClassName` `.*` arm: `p1.p2.*` + local
    // yields the package-qualified name; `StyleModule` then folds
    // `:` to `.` (also for colon-stored manifest classes).
    let dir =
        std::env::temp_dir().join(format!("flex_core_utilconf_resolve_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let file = dir.join("manifest.xml");
    std::fs::write(
        &file,
        r#"<?xml version="1.0"?>
<components>
  <component id="Button" class="mx.controls:Button"/>
</components>
"#,
    )
    .expect("write manifest");
    let mut manifests = NamespaceManifests::empty();
    manifests.load(&[("urn:probe".to_string(), file)]);
    assert_eq!(
        manifests.resolve_class_name("com.example.*", "Widget"),
        Some("com.example.Widget".to_string())
    );
    assert_eq!(
        manifests.resolve_class_name("urn:probe", "Button"),
        Some("mx.controls.Button".to_string()),
        "colon-stored class folds to dotted (StyleModule :820)"
    );
    assert_eq!(manifests.resolve_class_name("urn:probe", "Missing"), None);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn unit_definition_and_dependency_adds_are_idempotent() {
    // `QNameList.add` (`QNameList.java:59-67`, the
    // `CompilationUnit.topLevelDefinitions` type `:172`) ignores a
    // contained QName; `SwcDependencyInfoImpl.addDependency`
    // (`:104-115`) likewise skips an existing edge via
    // `dependencyExists`.
    let mut unit = CompilationUnit::for_source(&Source::root("CU.as", "text/as"));
    unit.defs.add_top_level(flex_ids::QName::parse_any("p.A"));
    unit.defs.add_top_level(flex_ids::QName::parse_any("p.A"));
    unit.defs.add_top_level(flex_ids::QName::parse_any("p.B"));
    assert_eq!(
        unit.defs
            .definitions()
            .map(|q| q.to_string())
            .collect::<Vec<_>>(),
        vec!["p.A".to_string(), "p.B".to_string()]
    );
    unit.deps.add(flex_ids::QName::parse_any("p.B"));
    unit.deps.add(flex_ids::QName::parse_any("p.B"));
    assert_eq!(
        unit.deps.names().map(|q| q.to_string()).collect::<Vec<_>>(),
        vec!["p.B".to_string()]
    );
}

#[test]
fn resolve_state_sets_dedup_and_skip_history_promotions() {
    // `CompilationUnit` unresolved sets are Java `Set<Name>`s
    // (`add_unique` in `resolve_state.rs`): re-adding a pending
    // MultiName is a no-op, and a name its history already promoted
    // is skipped (`As3Compiler.transferDependencies:1201-1204`).
    let multi = MultiName::new(
        vec![flex_ids::Symbol::intern("probe")],
        flex_ids::Symbol::intern("DeepProbe"),
    );
    let mut state = UnitResolveState::default();
    state.add_type(multi.clone());
    state.add_type(multi.clone());
    assert_eq!(state.types, vec![multi.clone()]);
    state
        .type_history
        .push((multi.clone(), flex_ids::QName::parse_any("probe.DeepProbe")));
    state.add_type(multi.clone());
    assert_eq!(state.types.len(), 1, "promoted name stays out of the set");
    state.add_expression(multi.clone());
    assert_eq!(
        state.expressions,
        vec![multi],
        "suppression is per-category history"
    );
}

#[test]
fn derive_class_from_source_path_matches_qname_from_source() {
    // `NameFormatter.qNameFromSource` (`:227-232`): relative path
    // segments become the package, the file stem the local part.
    // `derive_mxml_class_in` relativizes to the first containing
    // root in list order (`SourceList.calculatePathRoot`,
    // `SourceList.java:107-118`), the `SourcePath`-owned form of
    // the same derivation — overlapping roots below must not win
    // by length (the file's own directory would empty the package).
    let (package, class) =
        derive_mxml_class_in("/sdk/src/com/example/Foo.mxml", &["/sdk/src".to_string()]);
    assert_eq!((package.as_str(), class.as_str()), ("com.example", "Foo"));
    let (package, class) = derive_mxml_class_in(
        "/sdk/src/com/example/Foo.mxml",
        &["/sdk/src".to_string(), "/sdk/src/com/example".to_string()],
    );
    assert_eq!((package.as_str(), class.as_str()), ("com.example", "Foo"));
    // No relative path: bare local part (the probe's `NF.as` arm).
    let (package, class) = derive_mxml_class_in("NF.as", &[]);
    assert_eq!((package.as_str(), class.as_str()), ("", "NF"));
}

#[test]
fn derive_class_normalizes_dot_segments_in_root_and_source() {
    // FLEX-313: Java compares canonical paths on both sides
    // (`LocalFile.getName` → `FileUtil.getCanonicalPath`,
    // `LocalFile.java:54-63`, `FileUtil.java:334-344`; directories
    // enter `addPathElements` by that name, `SourcePath.java:290-323`),
    // then `SourceList.calculatePathRoot` prefix-matches them
    // (`SourceList.java:107-118`). A root carrying a dot segment
    // (`/sdk/src/.`, the absolutized form of `sourcepath:.`) must
    // match a clean absolute source, and vice versa — a verbatim
    // string prefix fell back to full-path packages (`sdk.src.…`).
    for root in [
        "/sdk/src/.",
        "/sdk/./src",
        "/sdk/x/../src",
        "/sdk/src//",
        "/sdk/src/./",
    ] {
        let (package, class) =
            derive_mxml_class_in("/sdk/src/com/example/Foo.mxml", &[root.to_string()]);
        assert_eq!(
            (package.as_str(), class.as_str()),
            ("com.example", "Foo"),
            "root {root:?}"
        );
    }
    for source in [
        "/sdk/src/./com/example/Foo.mxml",
        "/sdk/src/com/../com/example/Foo.mxml",
        "//sdk//src/com/example/Foo.mxml",
        "/sdk/src/com/./example/Foo.mxml",
    ] {
        let (package, class) = derive_mxml_class_in(source, &["/sdk/src".to_string()]);
        assert_eq!(
            (package.as_str(), class.as_str()),
            ("com.example", "Foo"),
            "source {source:?}"
        );
    }
    // Segment boundary: `/sdk/src` must not prefix-match the
    // sibling `/sdk/src-other` (Java tacks the separator on for
    // exactly this, `SourceList.java:130` / SDK-24084); the
    // unmatched fallback keeps the full normalized path.
    let (package, class) =
        derive_mxml_class_in("/sdk/src-other/Foo.mxml", &["/sdk/src".to_string()]);
    assert_eq!((package.as_str(), class.as_str()), ("sdk.src_other", "Foo"));
    // No-root fallback also normalizes: dot segments never reach
    // the package as sanitized `_` segments.
    let (package, class) = derive_mxml_class_in("/sdk/./src/com/Foo.mxml", &[]);
    assert_eq!((package.as_str(), class.as_str()), ("sdk.src.com", "Foo"));
    let (package, class) = derive_mxml_class_in("./com/Foo.mxml", &[]);
    assert_eq!((package.as_str(), class.as_str()), ("com", "Foo"));
}

#[test]
fn derive_class_dot_root_matches_absolute_source_under_cwd() {
    // `sourcepath:.` canonicalizes to the working directory in
    // Java, so an absolute target under it relativizes like the
    // relative form (FLEX-313 CLI divergence: absolute target fell
    // back to full-path package names). Relative roots absolutize
    // against the same cwd on both sides, so relative/relative
    // matching is unchanged.
    let cwd = std::env::current_dir().expect("cwd");
    let abs_source = cwd
        .join("com/example/Foo.mxml")
        .to_string_lossy()
        .into_owned();
    let dotted_cwd = format!("{}/.", cwd.display());
    for root in [".".to_string(), "./".to_string(), dotted_cwd] {
        let (package, class) = derive_mxml_class_in(&abs_source, std::slice::from_ref(&root));
        assert_eq!(
            (package.as_str(), class.as_str()),
            ("com.example", "Foo"),
            "root {root:?} vs absolute source"
        );
    }
    // Relative source against the same roots: unchanged.
    let (package, class) = derive_mxml_class_in("com/example/Foo.mxml", &[".".to_string()]);
    assert_eq!((package.as_str(), class.as_str()), ("com.example", "Foo"));
    // Relative root with a dot segment against an absolute source
    // under it.
    let abs_nested = cwd.join("src/com/Foo.mxml").to_string_lossy().into_owned();
    for root in ["src", "./src", "src/.", "src/./", "./x/../src"] {
        let (package, class) = derive_mxml_class_in(&abs_nested, &[root.to_string()]);
        assert_eq!(
            (package.as_str(), class.as_str()),
            ("com", "Foo"),
            "relative root {root:?} vs absolute source"
        );
    }
    // Relative root against a relative source still relativizes.
    let (package, class) = derive_mxml_class_in("src/com/Foo.mxml", &["src".to_string()]);
    assert_eq!((package.as_str(), class.as_str()), ("com", "Foo"));
    // An absolute source outside the cwd is not matched by `.`:
    // the full-path fallback applies, as before.
    let (package, class) =
        derive_mxml_class_in("/flex313-outside/com/Foo.mxml", &[".".to_string()]);
    assert_eq!(
        (package.as_str(), class.as_str()),
        ("flex313_outside.com", "Foo")
    );
}
