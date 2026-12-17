//! Dotted-chain scope diagnosis (FLEX-28 gap 9): a dotted chain
//! resolves only when its definition is in scope in this file
//! (exact/wildcard import, same-package rule, same-program
//! definition) — catalog knowledge alone never puts a package in
//! scope, unlike the pre-fix leniency these tests replaced.

use asc_frontend::parser::parse;
use asc_frontend::semantics::{DefinitionCatalog, Resolution, Resolver};
use std::collections::HashSet;

#[test]
fn cataloged_package_head_without_import_is_undefined() {
    /// Driver-like catalog: known QNames plus a package-prefix query.
    struct PkgCatalog(HashSet<String>);
    impl DefinitionCatalog for PkgCatalog {
        fn has_definition(&self, qname: &str) -> bool {
            self.0.contains(qname)
        }
        fn has_package(&self, package: &str) -> bool {
            let prefix = format!("{package}.");
            self.0.iter().any(|q| q.starts_with(&prefix))
        }
    }
    fn resolve_with(src: &str, catalog: Option<&dyn DefinitionCatalog>) -> Resolution {
        let program = parse(src).expect("fixture parses");
        let mut resolver = Resolver::new();
        resolver.set_strict(true);
        resolver.add_source("Main.as", &program);
        resolver.finish_with_catalog(catalog, None)
    }
    let src = r"
        package {
            public class T {
                public function run():void {
                    helpers.Util.run();
                    var u:helpers.Util;
                }
            }
        }
    ";
    // Without staged siblings and without a catalog (open world): the
    // package head errors (`helpers` load) but the dotted type only
    // warns — off-path siblings may still define it.
    let isolated = resolve_with(src, None);
    let errors: Vec<_> = isolated.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert_eq!(errors[0].message, "Access of undefined property helpers.");
    assert!(
        isolated
            .warnings()
            .any(|d| d.message.contains("helpers.Util")),
        "warnings: {:?}",
        isolated.warnings().collect::<Vec<_>>()
    );
    // Closed world (empty catalog): the dotted type is `kError_UnknownType`.
    let closed = resolve_with(src, Some(&PkgCatalog(HashSet::new())));
    let errors: Vec<_> = closed.errors().collect();
    assert!(
        errors.iter().any(|d| d
            .message
            .starts_with("Type was not found or was not a compile-time constant: Util.")),
        "errors: {errors:?}"
    );
    // Catalog-known is not in scope: with the sibling staged in the
    // catalog but no import, the reference still rejects the dotted
    // head (probed: `helpers.Util.run()` errors even when
    // `helpers/Util.as` sits on the source path) and the dotted type
    // is not found. An explicit import of the definition puts the
    // chain in scope: silent.
    let mut staged = HashSet::new();
    staged.insert("helpers.Util".to_string());
    let catalog = PkgCatalog(staged);
    let joined = resolve_with(src, Some(&catalog));
    let errors: Vec<_> = joined.errors().collect();
    assert!(
        errors
            .iter()
            .any(|d| d.message == "Access of undefined property helpers."),
        "errors: {errors:?}"
    );
    assert!(
        errors.iter().any(|d| d
            .message
            .starts_with("Type was not found or was not a compile-time constant: Util.")),
        "errors: {errors:?}"
    );
    let imported = resolve_with(
        r"
        package {
            import helpers.Util;
            public class T {
                public function run():void {
                    helpers.Util.run();
                    var u:helpers.Util;
                }
            }
        }
    ",
        Some(&catalog),
    );
    assert!(
        imported.errors().next().is_none(),
        "errors: {:?}",
        imported.errors().collect::<Vec<_>>()
    );
    assert!(
        imported.warnings().next().is_none(),
        "warnings: {:?}",
        imported.warnings().collect::<Vec<_>>()
    );
}

#[test]
fn dotted_chain_in_scope_via_wildcard_same_package_and_import() {
    // Per-file scope (probed against the reference): a wildcard
    // import of the chain's package and the same-package rule put a
    // dotted chain in scope; a catalog-known external package with
    // no import does not.
    struct PkgCatalog(HashSet<String>);
    impl DefinitionCatalog for PkgCatalog {
        fn has_definition(&self, qname: &str) -> bool {
            self.0.contains(qname)
        }
        fn has_package(&self, package: &str) -> bool {
            let prefix = format!("{package}.");
            self.0.iter().any(|q| q.starts_with(&prefix))
        }
    }
    let mut known = HashSet::new();
    known.insert("helpers.Util".to_string());
    known.insert("app.Util".to_string());
    known.insert("mx.utils.StringUtil".to_string());
    let catalog = PkgCatalog(known);
    let resolve = |src: &str| {
        let program = parse(src).expect("fixture parses");
        let mut resolver = Resolver::new();
        resolver.set_strict(true);
        resolver.add_source("Main.as", &program);
        resolver.finish_with_catalog(Some(&catalog), None)
    };

    let wildcard = resolve(
        r"
        package {
            import helpers.*;
            public class T {
                public function run():void { helpers.Util.run(); }
            }
        }
        ",
    );
    assert!(
        wildcard.errors().next().is_none(),
        "wildcard-imported dotted chain must be silent: {:?}",
        wildcard.errors().collect::<Vec<_>>()
    );

    let same_package = resolve(
        r"
        package app {
            public class T {
                public function run():void { app.Util.run(); }
            }
        }
        ",
    );
    assert!(
        same_package.errors().next().is_none(),
        "same-package dotted chain must be silent: {:?}",
        same_package.errors().collect::<Vec<_>>()
    );

    let external = resolve(
        r#"
        package {
            public class T {
                public function run():void { mx.utils.StringUtil.trim(" x "); }
            }
        }
        "#,
    );
    let errors: Vec<_> = external.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert_eq!(errors[0].message, "Access of undefined property mx.");
}

#[test]
fn generated_source_dotted_catalog_chains_resolve() {
    // Generated-source units (MXML companion classes): dotted names
    // the generator emitted were resolved by the builder through
    // the type table, so catalog knowledge puts them in scope
    // without imports (`set_generated_source`, generated sources only).
    struct PkgCatalog(HashSet<String>);
    impl DefinitionCatalog for PkgCatalog {
        fn has_definition(&self, qname: &str) -> bool {
            self.0.contains(qname)
        }
    }
    let program = parse(
        r"
            package {
                public class T {
                    public function run():void {
                        var c:Class = graphite.skins.ButtonBarFirstButtonSkin;
                    }
                }
            }
        ",
    )
    .expect("fixture parses");
    let catalog = PkgCatalog(HashSet::from([
        "graphite.skins.ButtonBarFirstButtonSkin".to_string()
    ]));
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    resolver.set_generated_source(true);
    resolver.add_source("Inner-generated.as", &program);
    let deps = resolver.referenced_definitions(Some(&catalog));
    assert!(
        deps.iter()
            .any(|d| d.qname == "graphite.skins.ButtonBarFirstButtonSkin"),
        "deps: {deps:?}"
    );
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    resolver.add_source("Main.as", &program);
    let resolution = resolver.finish_with_catalog(Some(&catalog), None);
    assert!(
        resolution
            .errors()
            .any(|d| d.message == "Access of undefined property graphite."),
        "strict hand-written dotted chain must still error: {:?}",
        resolution.diagnostics
    );
}
