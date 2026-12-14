//! Wildcard-import package-function resolution: a bare call through
//! `import pkg.*` resolves to the package-level function the census
//! reports for that package (Java `FlowAnalyzer.processImports`
//! evaluates the imported package's definitions into scope,
//! `FlowAnalyzer.java:2547-2575`), never through a per-function name
//! table.

use super::emitter_helpers::{ruffle_abc, ruffle_dotted};
use abc::{AbcFile, Emitter};

/// Synthetic library census: `com.example.computeThing` and
/// `flash.utils.getDefinitionByName` are package-level functions.
struct FnStub;

impl abc::emitter::ClassChainSource for FnStub {
    fn chain_for(&self, _package: &str, _class: &str) -> Option<Vec<String>> {
        None
    }
    fn library_package_function_candidates(&self, short: &str) -> Vec<String> {
        match short {
            "computeThing" => vec!["com.example.computeThing".to_string()],
            "getDefinitionByName" => {
                vec!["flash.utils.getDefinitionByName".to_string()]
            }
            _ => Vec::new(),
        }
    }
}

fn emit_with(src: &str) -> Vec<u8> {
    let prog = asc_frontend::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program_with(&prog, Some(&FnStub as &dyn abc::emitter::ClassChainSource))
        .expect("fixture must emit");
    let bytes = em.finish();
    AbcFile::round_trip(&bytes).expect("emitted ABC must round-trip");
    bytes
}

/// Dotted QNames (`pkg.name`) of every multiname in the pool.
fn qnames(bytes: &[u8]) -> Vec<String> {
    let file = ruffle_abc(bytes);
    let pool = &file.constant_pool;
    pool.multinames
        .iter()
        .filter_map(|mn| ruffle_dotted(pool, mn))
        .collect()
}

#[test]
fn renamed_package_function_resolves_through_wildcard_import() {
    let bytes = emit_with(
        "package {\nimport com.example.*;\npublic class Main {\npublic function Main() { computeThing(1); }\n}\n}\n",
    );
    assert!(
        qnames(&bytes)
            .iter()
            .any(|d| d == "com.example.computeThing"),
        "bare call must resolve to the census package function: {:?}",
        qnames(&bytes)
    );
}

#[test]
fn census_flash_utils_function_still_resolves() {
    let bytes = emit_with(
        "package {\nimport flash.utils.*;\npublic class Main {\npublic function Main() { getDefinitionByName(\"X\"); }\n}\n}\n",
    );
    assert!(
        qnames(&bytes)
            .iter()
            .any(|d| d == "flash.utils.getDefinitionByName"),
        "flash.utils census function must resolve: {:?}",
        qnames(&bytes)
    );
}

#[test]
fn wildcard_of_other_package_does_not_resolve() {
    let bytes = emit_with(
        "package {\nimport org.other.*;\npublic class Main {\npublic function Main() { computeThing(1); }\n}\n}\n",
    );
    assert!(
        !qnames(&bytes)
            .iter()
            .any(|d| d == "com.example.computeThing"),
        "unrelated wildcard must not resolve com.example: {:?}",
        qnames(&bytes)
    );
}
