//! Dotted-chain dependency tests (split from `semantics_deps` so that
//! file stays under the layout cap).

use asc_frontend::parser::parse;
use asc_frontend::semantics::{DefinitionCatalog, DepKind, Dependency, Resolver};
use std::collections::HashSet;

fn referenced(src: &str, catalog: Option<&dyn DefinitionCatalog>) -> Vec<Dependency> {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.referenced_definitions(catalog)
}

/// A fully-qualified dotted name in value position is an expression
/// dependency whatever its package head (`PreLink.java:2231-2232` puts
/// the actual preloader class into the generated loader `info()` "in
/// order to get a link dependency"; ASC folds the dotted chain into a
/// qualified identifier, `NodeFactory.java:1328-1384`, and
/// `As3Compiler.java:606-609` transfers runtime unresolved names to
/// `unit.expressions`, which `CULinkable.java:42-47` folds into the
/// link deps). The gate is definition-known via the catalog — bound
/// heads and unknown chains record nothing.
#[test]
fn dotted_value_load_of_cataloged_definition_is_expression_dep() {
    let mut catalog = HashSet::new();
    catalog.insert("com.rsl.MyFactory".to_string());
    let src = r"
        package {
            public class Loader {
                public var info:Object = { preloader: com.rsl.MyFactory };
            }
        }
    ";
    let deps = referenced(src, Some(&catalog));
    assert!(
        deps.iter()
            .any(|d| d.qname == "com.rsl.MyFactory" && d.kind == DepKind::Expression),
        "{deps:?}"
    );
    // Without the catalog definition the chain records nothing.
    let blind = referenced(src, None);
    assert!(
        !blind.iter().any(|d| d.qname.contains("MyFactory")),
        "{blind:?}"
    );
    // A bound head is a member access, not a package chain.
    let bound = referenced(
        r"
            package {
                public class Loader {
                    public function f(com:Object):Object {
                        return com.rsl.MyFactory;
                    }
                }
            }
        ",
        Some(&catalog),
    );
    assert!(
        !bound.iter().any(|d| d.qname.contains("MyFactory")),
        "{bound:?}"
    );
}

/// The receiver/value boundary for dotted chains: a static-call
/// receiver (`helpers.Util.run(…)`) records no edge for a local
/// package head even when the definition is cataloged (reference
/// leaves the sibling unlinked), while the same chain in value
/// position does — and an external-package receiver
/// (`mx.utils.ObjectUtil.compare(…)` in generated styles bodies)
/// keeps its edge.
#[test]
fn dotted_static_call_receiver_boundary() {
    let mut catalog = HashSet::new();
    catalog.insert("helpers.Util".to_string());
    catalog.insert("mx.utils.ObjectUtil".to_string());
    let call = referenced(
        r"
            package {
                public class Main {
                    public function f():void {
                        helpers.Util.run(null, []);
                        mx.utils.ObjectUtil.compare(null, null);
                    }
                }
            }
        ",
        Some(&catalog),
    );
    assert!(
        !call.iter().any(|d| d.qname == "helpers.Util"),
        "local static-call receiver must not edge: {call:?}"
    );
    assert!(
        call.iter()
            .any(|d| d.qname == "mx.utils.ObjectUtil" && d.kind == DepKind::Expression),
        "external static-call receiver keeps its edge: {call:?}"
    );
    let value = referenced(
        r"
            package {
                public class Main {
                    public var c:Class = helpers.Util;
                }
            }
        ",
        Some(&catalog),
    );
    assert!(
        value
            .iter()
            .any(|d| d.qname == "helpers.Util" && d.kind == DepKind::Expression),
        "dotted value load edges: {value:?}"
    );
}

/// Value-position loads enter the unresolved-expression harvest
/// (`As3Compiler.java:611` `rt_unresolved` → `unit.expressions`):
/// a dotted value load yields a (`com.rsl`, `MyDPI33`) MultiName of
/// kind Expression so the driver can promote it once the definition
/// is staged, even when the catalog could not resolve it at analyze
/// time. Bound heads (locals) record nothing.
#[test]
fn dotted_value_load_harvests_expression_multiname() {
    let program = parse(
        r"
            package {
                public class Loader {
                    public var info:Object = { dpi: com.rsl.MyDPI33 };
                }
            }
        ",
    )
    .expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    let uses = resolver.multi_name_uses();
    assert!(
        uses.iter().any(|u| u.kind == DepKind::Expression
            && u.local == "MyDPI33"
            && u.namespaces == ["com.rsl"]),
        "{uses:?}"
    );
    let bound = parse(
        r"
            package {
                public class Loader {
                    public function f(com:Object):Object {
                        return com.rsl.MyDPI33;
                    }
                }
            }
        ",
    )
    .expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &bound);
    let uses = resolver.multi_name_uses();
    assert!(!uses.iter().any(|u| u.local == "MyDPI33"), "{uses:?}");
}
