//! Resolved package-function calls record no dependency (needs
//! `FLEX_HOME`; skipped without it, same precedent as `component_info`).
//!
//! Java's `transferDependencies` moves only runtime-unresolved refs
//! into `unit.expressions`: a call to an SWC package-level function
//! (`flash.utils:getTimer`) enters no dependency set — and therefore
//! no `ext` entry in the link report — while class-valued expression
//! deps (`new Dictionary()`) are still recorded.

use std::io::Read;

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, NullBenchmark, SwcAdapter};
use flex_resolve::resolve::AbcCache;
use flex_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

fn playerglobal() -> Option<String> {
    let flex = std::env::var("FLEX_HOME").unwrap_or_default();
    if flex.is_empty() {
        return None;
    }
    Some(format!(
        "{flex}/frameworks/libs/player/10.2/playerglobal.swc"
    ))
}

/// Seed every playerglobal catalog definition (both QName folds) at the
/// archive path, mirroring `SwcLibpath::seed_symbols`.
fn seeded_symbols(swc: &str) -> SymbolTable {
    let bytes = std::fs::read(swc).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let mut catalog = String::new();
    archive
        .by_name("catalog.xml")
        .unwrap()
        .read_to_string(&mut catalog)
        .unwrap();
    let mut symbols = SymbolTable::default();
    for chunk in catalog.split("<def id=\"").skip(1) {
        let end = chunk.find('"').unwrap_or(chunk.len());
        let def = &chunk[..end];
        symbols.define_str(def, swc);
        symbols.define_str(&def.replace(':', "."), swc);
    }
    symbols
}

#[test]
fn package_function_lookup_classifies_swc_functions() {
    let Some(swc) = playerglobal() else {
        eprintln!("SKIP package_function_lookup: no FLEX_HOME");
        return;
    };
    let mut symbols = seeded_symbols(&swc);
    // Own-source definitions never classify (the filter is SWC-only).
    symbols.define_str("com.example.helper", "com/example/helper.as");
    let cache = AbcCache::new();
    assert!(cache.is_package_function(&symbols, "flash.utils.getTimer"));
    assert!(cache.is_package_function(&symbols, "flash.utils:getTimer"));
    assert!(cache.is_package_function(&symbols, "flash.utils.setTimeout"));
    assert!(!cache.is_package_function(&symbols, "flash.utils.Dictionary"));
    assert!(!cache.is_package_function(&symbols, "flash.display.Sprite"));
    assert!(!cache.is_package_function(&symbols, "com.example.helper"));
    assert!(!cache.is_package_function(&symbols, "com.example.Missing"));
}

const TIMER_SOURCE: &str = r"package {
import flash.utils.getTimer;
import flash.utils.Dictionary;
public class Main {
    public function Main() {
        var d:Dictionary = new Dictionary();
        trace(getTimer(), d);
    }
}
}";

#[test]
fn resolved_package_function_calls_record_no_dep() {
    let Some(swc) = playerglobal() else {
        eprintln!("SKIP package_function_deps: no FLEX_HOME");
        return;
    };
    let (asc, mxml, swc_adapter, css) = (
        AscAdapter::new(),
        MxmlAdapter::new(),
        SwcAdapter::new(),
        CssAdapter::new(),
    );
    let config = CompileConfig {
        conservative: true,
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        config,
        vec![&asc as &dyn SubCompiler, &mxml, &swc_adapter, &css],
        &mut bench,
    );
    let mut symbols = seeded_symbols(&swc);
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("Main.as", mime::AS, TIMER_SOURCE)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let unit = &link.units[0];
    assert!(
        !unit
            .deps
            .contains_name(&flex_ids::QName::parse_any("flash.utils.getTimer")),
        "getTimer must record no dep, got {:?}",
        unit.deps.list.clone()
    );
    assert!(
        !unit
            .deps
            .contains_name(&flex_ids::QName::parse_any("flash.utils:getTimer")),
        "getTimer must record no dep in colon form, got {:?}",
        unit.deps.list.clone()
    );
    // Positive control: class-valued expression deps still harvest.
    let index = unit
        .deps
        .list
        .iter()
        .position(|dep| dep.name == flex_ids::QName::parse_any("flash.utils.Dictionary"))
        .expect("Dictionary dep recorded");
    assert!(
        unit.deps.list[index]
            .kind
            .contains(flex_ids::DepKinds::EXPRESSION),
        "Dictionary kind should carry the expression code, got {:?}",
        unit.deps.list[index].kind
    );
}
