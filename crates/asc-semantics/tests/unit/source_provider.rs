//! Source-provider seam tests (FLEX-332, R7): multi-file
//! resolution through an in-memory `SourceProvider` matches the
//! direct parse + `add_source` path exactly, missing sources
//! propagate the provider's error, and unparseable text adds
//! nothing.

use asc_parser::parser::{parse, parse_all};
use asc_semantics::semantics::{Resolution, Resolver};
use asc_semantics::{InMemorySourceProvider, SourceProvider};
use std::collections::BTreeSet;
use std::io::ErrorKind;

const ASSERT_SRC: &str = r"
    package com.adobe.test {
        import com.adobe.test.Utils;
        public class Assert {
            public static function expectEq(a:String, b:String):Boolean {
                return Utils.check(a, b);
            }
        }
    }
";

const UTILS_SRC: &str = r"
    package com.adobe.test {
        public class Utils {
            public static function check(a:String, b:String):Boolean {
                return a == b;
            }
        }
    }
";

fn diag_tuples(resolution: &Resolution) -> Vec<(String, String)> {
    resolution
        .diagnostics
        .iter()
        .map(|d| (d.path.clone(), d.message.clone()))
        .collect()
}

fn class_set(resolution: &Resolution) -> BTreeSet<String> {
    resolution
        .packages
        .values()
        .flat_map(|symbols| symbols.classes.keys().cloned())
        .collect()
}

#[test]
fn provider_multi_file_matches_direct_add_source() {
    // Direct path: parse by hand, add parsed trees.
    let mut direct = Resolver::new();
    direct.add_source("Assert.as", &parse(ASSERT_SRC).unwrap());
    direct.add_source("Utils.as", &parse(UTILS_SRC).unwrap());
    let direct_resolution = direct.finish();

    // Seam path: every source behind the in-memory provider, no
    // tempfiles, no hand parsing.
    let provider = InMemorySourceProvider::new()
        .with_source("Assert.as", ASSERT_SRC)
        .with_source("Utils.as", UTILS_SRC);
    assert!(provider.is_file("Assert.as"));
    let mut via_provider = Resolver::new();
    let assert_program = via_provider
        .add_source_from_provider(&provider, "Assert.as")
        .unwrap()
        .expect("Assert.as parses");
    let utils_program = via_provider
        .add_source_from_provider(&provider, "Utils.as")
        .unwrap()
        .expect("Utils.as parses");
    // The returned trees are the parsed programs, ready for
    // callers that keep them beside the resolver (flex-lsp).
    assert_eq!(assert_program, parse(ASSERT_SRC).unwrap());
    assert_eq!(utils_program, parse(UTILS_SRC).unwrap());
    let provider_resolution = via_provider.finish();

    assert_eq!(
        diag_tuples(&provider_resolution),
        diag_tuples(&direct_resolution),
        "provider path diagnostics differ from the direct path"
    );
    assert_eq!(
        class_set(&provider_resolution),
        class_set(&direct_resolution),
        "provider path package tables differ from the direct path"
    );
    assert!(
        class_set(&provider_resolution).contains("Utils"),
        "cross-file class missing: {:?}",
        class_set(&provider_resolution)
    );
    assert!(
        provider_resolution.errors().next().is_none(),
        "unexpected errors: {:?}",
        diag_tuples(&provider_resolution)
    );
}

#[test]
fn provider_missing_source_propagates_not_found() {
    let provider = InMemorySourceProvider::new().with_source("A.as", "var x:int = 1;");
    let mut resolver = Resolver::new();
    let err = resolver
        .add_source_from_provider(&provider, "Missing.as")
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
    // Nothing was added: finishing is clean and silent.
    let resolution = resolver.finish();
    assert!(
        resolution.diagnostics.is_empty(),
        "{:?}",
        diag_tuples(&resolution)
    );
}

#[test]
fn provider_unparseable_source_adds_nothing() {
    let provider = InMemorySourceProvider::new()
        .with_source("Good.as", "package { public class Good {} }")
        .with_source("Broken.as", "package { public class Broken { ");
    // Sanity: the fixture really is unparseable under parse_all.
    assert!(parse_all("package { public class Broken { ").is_err());
    let mut resolver = Resolver::new();
    assert!(
        resolver
            .add_source_from_provider(&provider, "Good.as")
            .unwrap()
            .is_some()
    );
    assert!(
        resolver
            .add_source_from_provider(&provider, "Broken.as")
            .unwrap()
            .is_none(),
        "unparseable source must add nothing"
    );
    let resolution = resolver.finish();
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        diag_tuples(&resolution)
    );
    assert!(class_set(&resolution).contains("Good"));
    assert!(!class_set(&resolution).contains("Broken"));
}

#[test]
fn provider_trait_object_dispatch() {
    let provider = InMemorySourceProvider::new().with_source("A.as", UTILS_SRC);
    let dyn_provider: &dyn SourceProvider = &provider;
    let mut resolver = Resolver::new();
    assert!(
        resolver
            .add_source_from_provider(dyn_provider, "A.as")
            .unwrap()
            .is_some()
    );
    let resolution = resolver.finish();
    assert!(class_set(&resolution).contains("Utils"));
}
