//! Adapter dispatch and end-to-end compile tests (public API only):
//! `WebTierAPI`-order dispatch, ASC lowering, real adapters into ABC.

use flex_compiler_core::{
    AscAdapter, CompileConfig, CompileError, CompilerSlot, CssAdapter, Driver, MxmlAdapter,
    NoPreLink, NullBenchmark, RecordingBenchmark, Source, SubCompiler, SwcAdapter, SymbolTable,
    adapters::lower_asc_program, mime, resolve::is_wildcard_spec,
};

fn defines(unit: &flex_compiler_core::CompilationUnit, name: &str) -> bool {
    unit.defs
        .definitions()
        .any(|q| q == flex_ids::QName::parse_any(name))
}

/// Decoded ABC string-pool membership (content, not byte layout).
fn pool_contains(bytes: &[u8], want: &str) -> bool {
    let abc = abc::structured::decode_abc(bytes).expect("structured decode");
    abc.pool
        .strings
        .iter()
        .any(|b| b.as_slice() == want.as_bytes())
}

fn real_compilers() -> (AscAdapter, MxmlAdapter, CssAdapter, SwcAdapter) {
    (
        AscAdapter::new(),
        MxmlAdapter::new(),
        CssAdapter::new(),
        SwcAdapter::new(),
    )
}

#[test]
fn adapter_slots_follow_webtier_order() {
    let (asc, mxml, css, swc) = real_compilers();
    // Slots mirror `WebTierAPI.getCompilers` positions for the four implemented sub-compilers: asc → mxml → abc(swc) → css (fxg/i18n slots stay unimplemented).
    assert_eq!(asc.slot(), CompilerSlot::Asc);
    assert_eq!(mxml.slot(), CompilerSlot::Mxml);
    assert_eq!(swc.slot(), CompilerSlot::Abc);
    assert_eq!(css.slot(), CompilerSlot::Css);
    assert!(asc.is_supported(mime::AS));
    assert!(mxml.is_supported(mime::MXML));
    assert!(css.is_supported(mime::CSS));
    assert!(swc.is_supported(mime::ABC));
    assert!(!asc.is_supported(mime::MXML));
}

#[test]
fn lower_asc_program_maps_names_and_deps() {
    let program = asc_frontend::parser::parse(
        "package com.example { import flash.display.Sprite; public class Hello extends Sprite {} }",
    )
    .expect("parse");
    let lowered = lower_asc_program(&program);
    assert_eq!(lowered.classes.len(), 1);
    assert_eq!(lowered.classes[0].name, "Hello");
    assert_eq!(lowered.classes[0].package, "com.example");
    // Bare `Sprite` stays unqualified at lowering time; import-based
    // qualification is the resolver's job (open-world, like Java).
    assert_eq!(lowered.classes[0].super_class.as_deref(), Some("Sprite"));
    assert_eq!(lowered.classes[0].imports, vec!["flash.display.Sprite"]);
}

const TINY_AS3: &str = r"package com.example {
  import flash.display.Sprite;
  public class Hello extends Sprite {
public var title:String;
public function Hello() { super(); }
  }
}";

#[test]
fn asc_adapter_compiles_tiny_class_end_to_end() {
    let (asc, mxml, css, swc) = real_compilers();
    let config = CompileConfig {
        conservative: true,
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        config,
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("com/example/Hello.as", mime::AS, TINY_AS3)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    assert_eq!(link.unit_count(), 1);
    let unit = &link.units[0];
    assert!(unit.workflow.is_done());
    assert!(defines(unit, "com.example.Hello"));
    assert!(
        unit.deps
            .contains_name(&flex_ids::QName::parse_any("flash.display.Sprite"))
    );
    assert_eq!(
        symbols.lookup_str("com.example.Hello"),
        Some(flex_ids::Symbol::intern("com/example/Hello.as"))
    );
    let code = unit.generated.text().expect("generated text");
    assert!(code.contains("Hello"), "{code}");
    // ABC wire header (minor 16 / major 46) is format, retained.
    let bytes = unit.generated.bytes().expect("ABC bytes");
    assert_eq!(&bytes[..4], &[16, 0, 46, 0], "ABC header");
    let file = abc::UnifiedAbc::round_trip(bytes).expect("ABC round-trips");
    assert_eq!(file.counts().classes, 1);
    for want in ["Hello", "title", "com.example"] {
        assert!(pool_contains(bytes, want), "{want} in pool");
    }
    assert_eq!(
        unit.context.get("abc.bytes"),
        Some(bytes.len().to_string().as_str())
    );
}

const TINY_MXML: &str = r#"<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx">
  <fx:Script><![CDATA[
import com.example.Helper;
  ]]></fx:Script>
  <s:Button id="go" label="Go"/>
</s:Application>"#;

#[test]
fn mxml_adapter_generates_application_end_to_end() {
    let (asc, mxml, css, swc) = real_compilers();
    let mut bench = RecordingBenchmark::default();
    let config = CompileConfig {
        benchmark_details: 5,
        ..CompileConfig::default()
    };
    let mut driver = Driver::new(
        config,
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("Main.mxml", mime::MXML, TINY_MXML)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    assert_eq!(link.unit_count(), 1);
    let unit = &link.units[0];
    assert!(defines(unit, "Main"));
    // The unused script import hint is dropped by the generate refresh (nothing references it, so it never pulls a subtree).
    assert!(
        !unit
            .deps
            .contains_name(&flex_ids::QName::parse_any("com.example.Helper"))
    );
    let code = unit.generated.text().expect("generated text");
    asc_frontend::parser::parse(code).expect("generated parses");
    assert_eq!(
        symbols.lookup_str("Main"),
        Some(flex_ids::Symbol::intern("Main.mxml"))
    );
    assert!(bench.marks.iter().any(|m| m.starts_with("Generate:")));
    // ABC wire header retained (format); content checked decoded.
    let bytes = unit.generated.bytes().expect("ABC bytes");
    assert_eq!(&bytes[..4], &[16, 0, 46, 0], "ABC header");
    let file = abc::UnifiedAbc::round_trip(bytes).expect("ABC round-trips");
    assert!(file.counts().classes >= 1, "{:?}", file.counts());
    for want in ["Main", "Button"] {
        assert!(pool_contains(bytes, want), "{want} in pool");
    }
}

#[test]
fn css_adapter_emits_style_module() {
    let css = CssAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&css as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline(
        "Theme.css",
        mime::CSS,
        "@namespace mx \"library://ns.adobe.com/flex/mx\";\nmx|Button { color: #ffffff; }",
    )];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let unit = &link.units[0];
    let code = unit.generated.text().expect("generated text");
    asc_frontend::parser::parse(code).expect("generated parses");
    // StyleManager calls `setStyleDeclarations`: API name is contract.
    assert!(code.contains("setStyleDeclarations"), "{code}");
    let bytes = unit.generated.bytes().expect("ABC bytes");
    assert_eq!(&bytes[..4], &[16, 0, 46, 0], "ABC header");
    abc::UnifiedAbc::round_trip(bytes).expect("ABC round-trips");
    assert!(pool_contains(bytes, "setStyleDeclarations"));
}

#[test]
fn swc_adapter_passes_bytes_through() {
    let swc = SwcAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&swc as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("library.abc", mime::ABC, "fake-abc")];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    // Verbatim passthrough is the adapter contract (exact bytes).
    let fake_abc = link.units[0].generated.bytes();
    assert_eq!(fake_abc, Some(b"fake-abc".as_slice()));
}

#[test]
fn asc_adapter_reports_syntax_errors_prerendered() {
    // FLEX-41: the driver surfaces `parse_all` diagnostics as
    // pre-rendered reference blocks (with the `Error:` count for the
    // exit rule), not as a single stage failure.
    let asc = AscAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline(
        "Bad.as",
        mime::AS,
        "package { public class { }",
    )];
    let err = driver.compile(roots, &mut symbols, &mut pre).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = err else {
        panic!("expected pre-rendered diagnostics, got {err:?}");
    };
    assert!(errors >= 1, "{body}");
    assert_eq!(body.matches("Error:").count(), errors, "{body}");
    assert!(body.contains("Bad.as("), "{body}");
}

/// The `quick-xml` prolog rejection renders the reference block exactly (`(1): col: 1` + first line + caret), not the file-level adapter shape.
/// The position is known a priori (content before the root is always line 1, column 1).
/// Regression: the adapter's `parse_all` reporting used to pre-empt the reference block the drive renders for the same input (`list-with-mxml-binding` e2e row).
#[test]
fn mxml_adapter_renders_prolog_rejection_reference_exact() {
    let mxml = MxmlAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&mxml as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let junk = "junk before the root";
    let roots = vec![Source::inline(
        "Main.mxml",
        mime::MXML,
        format!("{junk}\n<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\"/>\n"),
    )];
    let err = driver.compile(roots, &mut symbols, &mut pre).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = err else {
        panic!("expected pre-rendered diagnostics, got {err:?}");
    };
    assert_eq!(errors, 1, "{body}");
    assert_eq!(
        body,
        format!("Main.mxml(1): col: 1 Error: Content is not allowed in prolog.\n\n{junk}\n^\n"),
        "{body}"
    );
}

/// Wildcard + unused imports never become link roots: only the actually-referenced QNames land in the unit dependency list.
#[test]
fn asc_adapter_records_per_use_deps_not_import_specs() {
    let asc = AscAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline(
        "com/example/Hello.as",
        mime::AS,
        r"package com.example {
  import flash.display.Sprite;
  import mx.controls.*;
  import mx.events.MouseEvent;
  public class Hello extends Sprite {
public var trigger:MouseEvent;
  }
}",
    )];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let deps: Vec<String> = link.units[0].deps.names().map(|q| q.to_string()).collect();
    // Used: base via explicit import, member type via wildcard. Unused
    // wildcard remainder (`Button`, …) and the wildcard spec itself
    // stay out.
    assert!(
        deps.contains(&"flash.display.Sprite".to_string()),
        "{deps:?}"
    );
    assert!(
        deps.contains(&"mx.events.MouseEvent".to_string()),
        "{deps:?}"
    );
    assert!(deps.iter().all(|d| !is_wildcard_spec(d)), "{deps:?}");
    assert!(!deps.contains(&"mx.controls.*".to_string()), "{deps:?}");
    assert!(!deps.contains(&"flash.display.*".to_string()), "{deps:?}");
    assert!(
        !deps.contains(&"mx.controls.Button".to_string()),
        "{deps:?}"
    );
}

/// The MXML `generate` refresh drops parse1 script-import hints nothing references (an unused import never pulls its subtree into the link) and adds exactly the referenced component QNames.
#[test]
fn mxml_adapter_generate_keeps_precise_component_deps() {
    let (asc, mxml, css, swc) = real_compilers();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("Main.mxml", mime::MXML, TINY_MXML)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let deps: Vec<String> = link.units[0].deps.names().map(|q| q.to_string()).collect();
    // Unreferenced import hint dropped; generated component ref added;
    // no wildcard spec survives (the fixture has none, and refresh
    // never introduces any).
    assert!(
        !deps.contains(&"com.example.Helper".to_string()),
        "unused import hint dropped: {deps:?}"
    );
    assert!(
        deps.contains(&"spark.components.Button".to_string()),
        "{deps:?}"
    );
    assert!(deps.iter().all(|d| !is_wildcard_spec(d)), "{deps:?}");
}

/// CSS aborts render absolute workdir paths with warnings interleaved before errors (reference block order).
#[test]
fn css_adapter_abort_uses_absolute_paths_warnings_first() {
    let dir = std::env::temp_dir().join(format!(
        "flex-css-abort-{}-{}",
        std::process::id(),
        "warnings-first"
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let css_path = dir.join("Main.css");
    std::fs::write(
        &css_path,
        "@font-face {\n  fontFamily: \"NoSrcFace\";\n}\nglobal { color: red; }\n",
    )
    .expect("temp css");
    let css = CssAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&css as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::file(css_path.clone(), mime::CSS)];
    let error = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect_err("font-face without source aborts");
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 2, "{body}");
    let absolute = css_path.to_string_lossy().into_owned();
    assert!(body.contains(&absolute), "{body}");
    let warning = body.find("Warning:").expect("warning block");
    let first_error = body.find("Error:").expect("error block");
    assert!(warning < first_error, "{body}");
    std::fs::remove_dir_all(&dir).ok();
}
