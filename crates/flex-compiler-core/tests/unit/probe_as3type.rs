//! Java probe adaptations (as3type slice): the legacy flex2
//! `PropertyText` path (`PropertyText.java:52-66,134-160` —
//! `=`-only terminators and bad-char removal below compatibility
//! 3.0, `ClassReference`/`Embed` classification) and the
//! `SymbolTable` registration surface (`SymbolTable.java:373-446`:
//! first-wins `registerQName`, the `registerMultiName` promotion
//! cache, `findSourceByQName` folds).

use flex_compiler_core::adapters::{PropValue, parse_properties_detailed};
use flex_compiler_core::{MultiName, SymbolTable};

/// The probe's legacy input: quotes and escaped-looking sequences
/// in plain values, a `ClassReference` and an `Embed` directive.
const LEGACY: &str = "greeting=a\"b\"c\nescaped=one\\ntwo\nraw=line1\\rline2\nclazz=ClassReference(\"mx.resources.ResourceManager\")\nembedded=Embed(source=\"dot.png\", mimeType=\"image/png\")\n";

#[test]
fn flex2_property_text_strips_bad_chars_and_classifies() {
    // Below 3.0 (`PropertyText.java:64-65`), values lose literal
    // `\n`/`\r` pairs and `"` characters (`removeBadChars`,
    // `:148-160`), one `RemovedFromProperty` warning per bad kind
    // per entry; `ClassReference(...)`/`Embed(...)` values keep
    // their quotes (`:154`) and classify (`:106-117`).
    let parsed = parse_properties_detailed(LEGACY, true);
    let by_key = |k: &str| {
        parsed
            .entries
            .iter()
            .find(|e| e.key == k)
            .unwrap_or_else(|| panic!("entry {k} in {:?}", parsed.entries))
    };
    assert_eq!(by_key("greeting").value, PropValue::Text("abc".to_string()));
    assert_eq!(
        by_key("escaped").value,
        PropValue::Text("onetwo".to_string())
    );
    assert_eq!(
        by_key("raw").value,
        PropValue::Text("line1line2".to_string())
    );
    assert_eq!(
        by_key("clazz").value,
        PropValue::ClassRef(Some("mx.resources.ResourceManager".to_string()))
    );
    assert_eq!(
        by_key("embedded").value,
        PropValue::Embed("Embed(source=\"dot.png\", mimeType=\"image/png\")".to_string())
    );
    // One warning per bad kind, in entry order (`PropDiag` is not
    // re-exported, so assert on its `Debug` rendering).
    assert_eq!(parsed.diags.len(), 3, "{:?}", parsed.diags);
    let dbg = format!("{:?}", parsed.diags);
    for want in [
        "RemovedFromProperty(\"\\\"\", \"greeting=a\\\"b\\\"c\")",
        "RemovedFromProperty(\"\\\\n\", \"escaped=one\\\\ntwo\")",
        "RemovedFromProperty(\"\\\\r\", \"raw=line1\\\\rline2\")",
    ] {
        assert!(dbg.contains(want), "missing {want} in {dbg}");
    }
}

#[test]
fn flex2_terminators_are_equals_only() {
    // `getTerminators` override (`PropertyText.java:134-137`): in
    // flex2 mode only `=` separates key and value, so a `:`-form
    // line has no terminator and is dropped; flex3 keeps the Java
    // `=: \t` set. A space inside a flex2 key is not a terminator.
    let flex2 = parse_properties_detailed("a:b\nsp ace=1\n", true);
    assert_eq!(
        flex2
            .entries
            .iter()
            .map(|e| (e.key.as_str(), e.raw.as_str()))
            .collect::<Vec<_>>(),
        vec![("sp ace", "1")]
    );
    let flex3 = parse_properties_detailed("a:b\n", false);
    assert_eq!(
        flex3
            .entries
            .iter()
            .map(|e| (e.key.as_str(), e.raw.as_str()))
            .collect::<Vec<_>>(),
        vec![("a", "b")]
    );
}

#[test]
fn symbol_table_register_qname_first_wins_and_folds() {
    // `registerQName` (`SymbolTable.java:373-384`): the first
    // registration is kept; a conflicting redefinition is rejected.
    // `findSourceByQName(ns, local)` (`:411-414`) answers across the
    // dotted/colon folds the port stores.
    let mut symbols = SymbolTable::default();
    assert!(symbols.register_qname(&flex_ids::QName::parse_any("foo.Bar"), "first.as"));
    assert!(!symbols.register_qname(&flex_ids::QName::parse_any("foo.Bar"), "second.as"));
    assert_eq!(
        symbols.lookup_str("foo.Bar"),
        Some(flex_ids::Symbol::intern("first.as"))
    );
    assert_eq!(
        symbols
            .find_source_by_qname(&flex_ids::QName::from_parts("foo", "Bar"))
            .as_deref(),
        Some("first.as")
    );
    // Colon-registered defs answer the same lookup.
    let mut colon = SymbolTable::default();
    assert!(colon.register_qname(&flex_ids::QName::parse_any("foo:Bar"), "colon.as"));
    assert_eq!(
        colon
            .find_source_by_qname(&flex_ids::QName::from_parts("foo", "Bar"))
            .as_deref(),
        Some("colon.as")
    );
    // Global-namespace lookup is the bare local name.
    assert!(colon.register_qname(&flex_ids::QName::parse_any("Bare"), "bare.as"));
    assert_eq!(
        colon
            .find_source_by_qname(&flex_ids::QName::from_parts("", "Bare"))
            .as_deref(),
        Some("bare.as")
    );
    assert_eq!(
        symbols.find_source_by_qname(&flex_ids::QName::from_parts("foo", "Missing")),
        None
    );
}

#[test]
fn symbol_table_multi_name_cache_roundtrip_and_overwrite() {
    // `registerMultiName` / `isMultiNameResolved`
    // (`SymbolTable.java:424-441`): a plain map put — last write
    // wins, unknown names resolve to nothing.
    let mut symbols = SymbolTable::default();
    let multi = MultiName::new(
        vec![flex_ids::Symbol::intern("probe")],
        flex_ids::Symbol::intern("DeepProbe"),
    );
    assert_eq!(symbols.is_multi_name_resolved(&multi), None);
    symbols.register_multi_name(&multi, &flex_ids::QName::parse_any("probe.DeepProbe"));
    assert_eq!(
        symbols.is_multi_name_resolved(&multi),
        Some(flex_ids::QName::parse_any("probe.DeepProbe"))
    );
    symbols.register_multi_name(&multi, &flex_ids::QName::parse_any("probe.Other"));
    assert_eq!(
        symbols.is_multi_name_resolved(&multi),
        Some(flex_ids::QName::parse_any("probe.Other"))
    );
    // Candidate fold for one namespace URI (`QName(namespaceURI,
    // local)` at `CompilerAPI.java:3920-3929`): dotted join, bare
    // local for the global namespace.
    assert_eq!(
        multi.candidate_qname(flex_ids::Symbol::intern("probe")),
        flex_ids::QName::parse_any("probe.DeepProbe")
    );
    assert_eq!(
        multi.candidate_qname(flex_ids::Symbol::empty()),
        flex_ids::QName::from_parts("", "DeepProbe")
    );
}
