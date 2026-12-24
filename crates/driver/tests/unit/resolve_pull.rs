//! Source-path pull hints and package lookup (public API only).
//!
//! Covers the syntactic pull hints one ActionScript source yields (member
//! chains, imports, namespace uses, unbound names) plus the
//! package-presence half of the SWC/sibling definition catalog.

use std::collections::HashSet;

use ash_asc_semantics::semantics::{DefinitionCatalog as _, Resolver};
use ash_resolve::SymbolTable;
use ash_resolve::resolve::{SourceHints, SymbolCatalog, as_source_hints};

#[test]
fn hints_cover_member_chains() {
    // `helpers.Util.run(…)` yields every strict prefix: any level may name
    // the sibling file (`helpers.Util` for `helpers/Util.as`).
    let hints = as_source_hints(
        r"
            package {
                public class T {
                    public function run():void {
                        trace(helpers.Util.run(g, [4, 5]));
                    }
                }
            }
        ",
    );
    for want in ["helpers", "helpers.Util", "helpers.Util.run"] {
        assert!(
            hints.qnames.iter().any(|q| q == want),
            "{want} missing in {:?}",
            hints.qnames
        );
    }
}

#[test]
fn hints_cover_namespaces_and_bare_types() {
    // `use namespace nsA` + `new NSHelp()` probe as-is (top-level
    // siblings), with the file's package for qualification.
    let hints = as_source_hints(
        r"
            package {
                public class T {
                    public function run():void {
                        use namespace nsA;
                        var h:NSHelp = new NSHelp();
                        trace(h);
                    }
                }
            }
        ",
    );
    for want in ["nsA", "NSHelp"] {
        assert!(
            hints.bare_names.iter().any(|n| n == want),
            "{want} missing in {:?}",
            hints.bare_names
        );
    }
    // Locals, params, and the receiver head bound in-file never probe.
    for bound in ["T", "run", "h"] {
        assert!(
            !hints.bare_names.iter().any(|n| n == bound),
            "{bound} binds, must not probe: {:?}",
            hints.bare_names
        );
    }
}

#[test]
fn hints_are_empty_for_unparseable_text() {
    let hints = as_source_hints("package { public class { broken");
    assert!(hints.qnames.is_empty());
    assert!(hints.bare_names.is_empty());
}

#[test]
fn hints_resolve_against_wildcards() {
    // A wildcard import contributes its package for bare-name probing;
    // the spec itself never becomes a QName.
    let hints = as_source_hints("package p { import helpers.*; public class T {} }");
    assert!(hints.wildcard_packages.iter().any(|p| p == "helpers"));
    assert!(!hints.qnames.iter().any(|q| q.contains('*')));
    assert!(hints.packages.iter().any(|p| p == "p"));
}

#[test]
fn catalog_reports_package_presence() {
    // Staged siblings (`helpers.Util`) and SWC folds (`a.b:C`) make the
    // package visible for bare-head and wildcard-import resolution; the
    // empty package never counts.
    let mut symbols = SymbolTable::default();
    symbols.define_str("helpers.Util", "helpers/Util.as");
    symbols.define_str("mx.controls:Button", "framework.swc");
    let catalog = SymbolCatalog::new(&symbols);
    assert!(catalog.has_package("helpers"));
    assert!(catalog.has_package("mx.controls"));
    assert!(!catalog.has_package("nope"));
    assert!(!catalog.has_package(""));
    assert!(catalog.has_definition("helpers.Util"));
    assert!(!catalog.has_definition("helpers.Missing"));
}

#[test]
fn unbound_names_skip_bindings() {
    // The binding-precise pass behind bare-name probing: locals, params,
    // imports, builtins, and same-file classes never name siblings.
    let program = ash_asc_parser::parser::parse(
        r"
            package {
                import flash.display.Sprite;
                public class T extends Sprite {
                    public function run():void {
                        var h:NSHelp = new NSHelp();
                        use namespace nsA;
                        trace(h);
                        Sprite;
                    }
                }
            }
        ",
    )
    .expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    let mut unbound = resolver.unbound_bare_names();
    unbound.sort();
    for want in ["NSHelp", "nsA"] {
        assert!(unbound.contains(&want.to_string()), "{unbound:?}");
    }
    for bound in ["T", "run", "h", "Sprite", "trace"] {
        assert!(
            !unbound.contains(&bound.to_string()),
            "{bound}: {unbound:?}"
        );
    }
}

#[test]
fn hints_bare_heads_of_member_chains_probe() {
    // A bare class head of a member chain (`ModElements.BACKGROUND`
    // behind `import SDTMods.*`, `JSONTokenType.X` in its own
    // package) is an unbound bare name: the staging pull qualifies
    // it through wildcard/enclosing packages to find the sibling
    // file the resolver's dep harvest cannot know yet.
    let hints = as_source_hints(
        "package obj { import SDTMods.*; public class CustomElementLoader { public function f():void { this.map[ModElements.BACKGROUND] = 1; this.map[ModTypes.HAIR] = 2; } } }",
    );
    for want in ["ModElements", "ModTypes"] {
        assert!(
            hints.bare_names.iter().any(|n| n == want),
            "{want} probes: {:?}",
            hints.bare_names
        );
    }
    assert!(hints.wildcard_packages.iter().any(|p| p == "SDTMods"));
    let hints = as_source_hints(
        "package com.adobe.serialization.json { public class JSONDecoder { public function f(t:Object):void { if (t.type == JSONTokenType.RIGHT_BRACKET) {} } } }",
    );
    assert!(
        hints.bare_names.iter().any(|n| n == "JSONTokenType"),
        "same-package head probes: {:?}",
        hints.bare_names
    );
    assert!(
        !hints.bare_names.iter().any(|n| n == "t"),
        "bound param head never probes: {:?}",
        hints.bare_names
    );
}

/// `SourceHints` is re-exported at the crate root (staging consumes it
/// without reaching into `resolve::` paths).
#[test]
fn hints_type_is_public() {
    let hints = SourceHints::default();
    assert!(hints.qnames.is_empty() && hints.bare_names.is_empty());
    let _ = HashSet::<String>::new();
}
