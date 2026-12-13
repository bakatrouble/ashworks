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
            .starts_with("Type was not found or was not a compile-time constant: helpers.Util.")),
        "errors: {errors:?}"
    );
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

#[test]
fn known_package_used_as_value_is_an_error() {
    // Reference `kError_IllegalPackageReference` (id 1182, "Package cannot
    // be used as a value: %s." — `ConstantEvaluator.java:1329-1331`, id and
    // text in `ErrorConstants.java:169,374`) fires on top of the usual
    // `kError_UndefinedProperty` when a bare known-package name sits in a
    // value position with no slot. A dotted qualifier head stays silent:
    // Java folds it into a qualified identifier
    // (`NodeFactory.java:1328-1387`).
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
    let mut staged = HashSet::new();
    staged.insert("helpers.Util".to_string());
    let catalog = PkgCatalog(staged);
    let resolve = |src: &str| {
        let program = parse(src).expect("fixture parses");
        let mut resolver = Resolver::new();
        resolver.add_source("Main.as", &program);
        resolver.finish_with_catalog(Some(&catalog), None)
    };

    let value = resolve(
        r"
        package {
            public class T {
                public function run():void {
                    var x = helpers;
                }
            }
        }
        ",
    );
    let errors: Vec<_> = value.errors().collect();
    assert_eq!(errors.len(), 2, "errors: {errors:?}");
    assert_eq!(errors[0].message, "Access of undefined property helpers.");
    assert_eq!(
        errors[1].message,
        "Package cannot be used as a value: helpers."
    );

    let qualifier = resolve(
        r"
        package {
            public class T {
                public function run():void {
                    helpers.Util.run();
                }
            }
        }
        ",
    );
    assert!(
        qualifier.errors().next().is_none(),
        "errors: {:?}",
        qualifier.errors().collect::<Vec<_>>()
    );
}

#[test]
fn unknown_type_open_world_warns_closed_world_errors() {
    // No catalog (open world): unknown type/`new` names warn only — an
    // off-path sibling may define them. With a driver catalog (closed
    // world) the unknown type is the reference `kError_UnknownType`
    // (1046) error even off-strict, while `new` stays a warning.
    let resolution = resolve_one("var t:JSONTokenizer = new JSONTokenizer();");
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
    let warnings: Vec<_> = resolution.warnings().collect();
    assert!(
        warnings.iter().any(|d| d.message.contains("JSONTokenizer")),
        "warnings: {warnings:?}"
    );

    let program = parse("var t:JSONTokenizer = new JSONTokenizer();").expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    let empty: HashSet<String> = HashSet::new();
    let resolution = resolver.finish_with_catalog(Some(&empty), None);
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert!(
        errors[0]
            .message
            .starts_with("Type was not found or was not a compile-time constant: JSONTokenizer."),
        "{}",
        errors[0].message
    );
}

#[test]
fn wildcard_imported_type_resolves_via_catalog() {
    /// Driver-like catalog (staged sibling kept as `pkg.Name`).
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
    fn resolve_with(src: &str, catalog: &PkgCatalog) -> Resolution {
        let program = parse(src).expect("fixture parses");
        let mut resolver = Resolver::new();
        resolver.add_source("Main.as", &program);
        resolver.finish_with_catalog(Some(catalog), None)
    }
    let src = r"
        package {
            import helpers.*;
            public class T {
                public function run():void {
                    var u:Util = new Util();
                }
            }
        }
    ";
    // Closed world, sibling not staged: the wildcard type errors.
    let missing = resolve_with(src, &PkgCatalog(HashSet::new()));
    let errors: Vec<_> = missing.errors().collect();
    assert!(
        errors.iter().any(|d| d
            .message
            .starts_with("Type was not found or was not a compile-time constant: Util.")),
        "errors: {errors:?}"
    );
    // Sibling staged in the catalog: type and `new` resolve silently.
    let mut staged = HashSet::new();
    staged.insert("helpers.Util".to_string());
    let joined = resolve_with(src, &PkgCatalog(staged));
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

#[test]
fn object_typed_receiver_calls_are_dynamic() {
    // Method calls on `Object`-typed receivers are dynamic in the
    // reference: unknown members, `push`, even `Object.prototype`
    // members the local tables lack (`toString`, `valueOf`) compile
    // silently. Known-class receivers stay strict.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public function run(o:Object):void {
                        o.zzzUnknown();
                        o.push([1]);
                        var s:String = o.toString();
                        var v:Object = o.valueOf();
                    }
                }
            }
        ",
    );
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
    let resolution = resolve_one(
        r"
            package {
                public class C {}
                public class T {
                    public function run(c:C):void {
                        c.zzzUnknown();
                    }
                }
            }
        ",
    );
    let errors: Vec<_> = resolution.errors().collect();
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert!(
        errors[0].message.starts_with(
            "Call to a possibly undefined method zzzUnknown through a reference with static type C."
        ),
        "{}",
        errors[0].message
    );
}

#[test]
fn untyped_parameter_warns() {
    // Reference: untyped function/catch parameters warn
    // (`parameter 'o' has no type declaration.`); rest parameters
    // and `*` annotations stay quiet.
    let resolution = resolve_one(
        r"
            package {
                public class T {
                    public function run(a, b:int, ...rest):void {
                        try {} catch (e) {}
                    }
                }
            }
        ",
    );
    let warnings: Vec<_> = resolution.warnings().collect();
    assert_eq!(
        warnings
            .iter()
            .filter(|d| d.message.contains("has no type declaration"))
            .map(|d| d.message.as_str())
            .collect::<Vec<_>>(),
        vec![
            "parameter 'a' has no type declaration.",
            "parameter 'e' has no type declaration."
        ]
    );
}
