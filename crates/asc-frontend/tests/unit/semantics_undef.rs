//! Undefined-name strictness (reference `kError_UndefinedProperty`,
//! `kError_InterfacesCannotBeInstantiated`, staged-sibling catalog rules).

use asc_frontend::parser::parse;
use asc_frontend::semantics::{DefinitionCatalog, Resolution, Resolver};
use std::collections::HashSet;

fn resolve_one(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.finish()
}

#[test]
fn lowercase_undefined_load_is_an_error() {
    // Reference `kError_UndefinedProperty` (id 1120): a lowercase bare
    // name that resolves nowhere errors (the `as3-i-undef-var-00` shape).
    let resolution = resolve_one(
        r"
            package {
                import flash.display.Sprite;
                public class T extends Sprite {
                    public function T() {
                        var x:int = noSuchVar100;
                    }
                }
            }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert_eq!(
        errors[0].message,
        "Access of undefined property noSuchVar100."
    );
    assert_eq!((errors[0].span.line, errors[0].span.column), (6, 37));
}

#[test]
fn new_of_known_interface_errors() {
    // Reference `kError_InterfacesCannotBeInstantiated`: `new` of a name
    // bound to an interface errors (the `as3-z-newiface-00` shape); the
    // callee span marks the interface name.
    let mut resolver = Resolver::new();
    resolver.add_source(
        "NI300.as",
        &parse("package { public interface NI300 { function f():void; } }").unwrap(),
    );
    resolver.add_source(
        "Main.as",
        &parse(
            r"
            package {
                import flash.display.Sprite;
                public class Main extends Sprite {
                    public function Main() {
                        var s:NI300 = new NI300();
                    }
                }
            }
        ",
        )
        .unwrap(),
    );
    let resolution = resolver.finish();
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert_eq!(
        errors[0].message,
        "Interfaces cannot be instantiated with the new operator."
    );
    assert_eq!((errors[0].span.line, errors[0].span.column), (6, 43));
}

#[test]
fn staged_sibling_package_head_resolves_via_catalog() {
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
    // Without staged siblings: the package head errors, the dotted type
    // warns (open-world rule for type positions).
    let isolated = resolve_with(src, None);
    let errors: Vec<_> = isolated.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert_eq!(errors[0].message, "Access of undefined property helpers.");
    // With the sibling staged: silent (the `as3-v-closures-00` shape —
    // `helpers.Util` from the `helpers/` source path).
    let mut staged = HashSet::new();
    staged.insert("helpers.Util".to_string());
    let catalog = PkgCatalog(staged);
    let joined = resolve_with(src, Some(&catalog));
    assert!(
        joined.errors().next().is_none(),
        "errors: {:?}",
        joined.errors().collect::<Vec<_>>()
    );
    assert!(
        joined.warnings().next().is_none(),
        "warnings: {:?}",
        joined.warnings().collect::<Vec<_>>()
    );
}
