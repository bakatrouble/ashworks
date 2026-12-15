//! Java probe adaptations (as3type slice): the `CompilerSwcContext`
//! public surface on an empty context and on a loaded one —
//! `checksum`/`getChecksum` (`CompilerSwcContext.java:454-476,670-684`),
//! `getSwc`/`getDefinitionIterator` (`:499-502,611-614`),
//! `getIncludeFiles` (`:429-432`), `getResourceBundle`
//! (`:255-293`), `getSource`/`hasDefinition`/`hasPackage`
//! (`:300-339,434-442`) — mapped onto `SwcContext`'s
//! `lookup_def`/`checksum_of`/`files`/`resource_bundle` queries.
//! The timestamp-sum `checksum()`, the include-only file map, the
//! component iterator and the OEM script accessors have no Rust
//! equivalent (recorded in `docs/workflow/probe-adaptation.md`).

use std::path::PathBuf;

use flex_swc::{Linkage, SwcCache, SwcContext};

use super::support::fixture_swc;

fn cache_with(tag: &str, catalogs: &[(&str, &str)]) -> (SwcCache, Vec<String>) {
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "flex_swc_probe_as3type_{}_{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut cache = SwcCache::new();
    let mut locs = Vec::new();
    for (name, catalog) in catalogs {
        let path = dir.join(format!("{name}.swc"));
        std::fs::write(&path, fixture_swc(catalog, false)).unwrap();
        locs.push(cache.load(&path).unwrap());
    }
    (cache, locs)
}

const CATALOG: &str = "<swc><versions><swc version=\"1.2\" /></versions>\
     <libraries><library path=\"library.swf\">\
     <script name=\"mx/controls/Button\" mod=\"100\" signatureChecksum=\"42\">\
     <def id=\"mx.controls:Button\" /></script></library></libraries>\
     <files>\
     <file path=\"locale/en_US/core.properties\" mod=\"7\" />\
     <file path=\"docs/readme.txt\" mod=\"9\" />\
     </files></swc>";

#[test]
fn empty_context_answers_like_empty_compiler_swc_context() {
    // Java on a fresh context: `checksum()` sums an empty timestamp
    // buffer (`0`, `:454-476`), `getSwc`/`getChecksum`/`getSource`/
    // `getResourceBundle` are null (`:255-339,499-502,670-684`), the
    // definition iterator and include/resource maps are empty
    // (`:424-432,611-614`). The Rust context has no timestamp-sum
    // checksum (gap); every other empty answer matches.
    let ctx = SwcContext::default();
    assert_eq!(ctx.loaded(), 0);
    assert_eq!(ctx.def_count(), 0);
    assert!(ctx.externs().is_empty());
    assert!(ctx.includes().is_empty());
    assert!(ctx.packages().is_empty());
    assert!(ctx.files().is_empty());
    assert!(!ctx.has_definition("foo"));
    assert!(!ctx.has_package("pkg"));
    assert_eq!(ctx.lookup_def("foo"), None);
    assert_eq!(ctx.checksum_of("foo"), None);
    assert_eq!(ctx.resource_bundle("en_US", "bundle", "en_US"), None);
}

#[test]
fn populated_context_lookup_checksum_files_and_resource_bundle() {
    let (cache, locs) = cache_with("populated", &[("main", CATALOG)]);
    let loc = &locs[0];
    let ctx = SwcContext::build(&cache, &[(loc.clone(), Linkage::Library)]);
    assert_eq!(ctx.loaded(), 1);
    assert_eq!(ctx.def_count(), 1);
    // `getSource` pre-creation lookup (`:300-339`) in both folds.
    let hit = ctx.lookup_def("mx.controls:Button").expect("colon lookup");
    assert_eq!(hit.swc_location, *loc);
    assert_eq!(ctx.lookup_def("mx.controls.Button"), Some(hit));
    assert!(ctx.has_definition("mx.controls:Button"));
    assert!(!ctx.has_definition("pkg.Missing"));
    // `getChecksum` (`:670-684`): the script's signature checksum,
    // null when the def is absent.
    assert_eq!(ctx.checksum_of("mx.controls:Button"), Some(42));
    assert_eq!(ctx.checksum_of("pkg.Missing"), None);
    // `hasPackage` (`:434-437`).
    assert!(ctx.has_package("mx.controls"));
    assert!(!ctx.has_package("pkg"));
    // Merged `<files>` (`SwcGroup.updateFiles`, `SwcGroup.java:227-252`).
    let readme = ctx.files().get("docs/readme.txt").expect("readme file");
    assert_eq!(readme.swc_location, *loc);
    assert_eq!(readme.modtime, 9);
    // `getResourceBundle` locale arm (`:255-293`): the
    // `locale/<locale>/core.properties` file answers for its locale.
    assert_eq!(
        ctx.resource_bundle("", "core", "en_US"),
        Some(&(loc.clone(), "locale/en_US/core.properties".to_string()))
    );
    assert_eq!(ctx.resource_bundle("", "core", "ja_JP"), None);
}

#[test]
fn merged_files_newest_modtime_wins() {
    // `SwcGroup.updateFiles` (`SwcGroup.java:244-248`): a strictly
    // newer copy replaces the incumbent, in either assignment order.
    let older = "<swc><versions><swc version=\"1.2\" /></versions>\
        <files><file path=\"docs/shared.txt\" mod=\"100\" /></files></swc>";
    let newer = "<swc><versions><swc version=\"1.2\" /></versions>\
        <files><file path=\"docs/shared.txt\" mod=\"200\" /></files></swc>";
    let (cache, locs) = cache_with("newest-file", &[("old", older), ("new", newer)]);
    let (old, new) = (&locs[0], &locs[1]);
    for assignments in [
        vec![
            (old.clone(), Linkage::Library),
            (new.clone(), Linkage::Library),
        ],
        vec![
            (new.clone(), Linkage::Library),
            (old.clone(), Linkage::Library),
        ],
    ] {
        let ctx = SwcContext::build(&cache, &assignments);
        let hit = ctx.files().get("docs/shared.txt").expect("shared file");
        assert_eq!(hit.swc_location, *new);
        assert_eq!(hit.modtime, 200);
    }
}
