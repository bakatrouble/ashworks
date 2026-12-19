//! Corpus tests over the 42 AS3 samples in `~/tmp/flex-samples/as3`
//! (see `docs/workflow/collect-as3.md`).
//!
//! - Every `.as` file must parse (compile-only *and* player/framework ones —
//!   they are all syntactically plain AS3).
//! - The `<mx:Script>` / `<fx:Script>` bodies of the 4 `.mxml` files must parse.
//! - Resolution runs over all `.as` sources plus the as3corelib JSON
//!   siblings (same repo/commit as samples 32–34, closing the
//!   `com.adobe.serialization.json` package). Compile-only files must
//!   resolve with no errors and no warnings, except one documented
//!   upstream-broken import (`17`: `rs.ruffle.CustomClass` exists only in
//!   the unpublished `.fla` library, so the lone `.as` cannot resolve it).
//!
//! Skipped (green) when the samples dir is absent, mirroring `abc`'s
//! `corpus_emit_ruffle` (the corpus is scratch, not a repo fixture;
//! recollect per `docs/workflow/collect-as3.md` to re-enable).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use asc_parser::parser::parse;
use asc_semantics::semantics::{Resolution, Resolver, Severity};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Fails on any resolve error except 17's documented upstream-broken import.
fn assert_no_unexpected_errors(resolution: &Resolution, is_compile_only: &dyn Fn(&str) -> bool) {
    // 17's `import rs.ruffle.CustomClass` is broken upstream: the class
    // exists only in the unpublished `.fla` library, so the lone `.as`
    // cannot resolve it. Everything else must be error-free.
    let mut errors: Vec<String> = Vec::new();
    for d in resolution.errors() {
        let known_broken =
            d.path == "17_vector_class.as" && d.message.contains("rs.ruffle.CustomClass");
        if !known_broken {
            errors.push(format!("{}:{}: {}", d.path, d.span.line, d.message));
        }
        assert!(
            !is_compile_only(&d.path) || known_broken,
            "unexpected resolve error in {}: {}",
            d.path,
            d.message
        );
    }
    assert!(errors.is_empty(), "resolve errors:\n{}", errors.join("\n"));
}

/// Lint-family warnings the resolver emits unconditionally but the CLI
/// only prints behind `-warnings`/`show-actionscript-warnings`
/// (`variable 'x' has no type declaration.` — the samples are full of
/// untyped vars, which the reference compiles silently by default).
fn is_gated_lint(message: &str) -> bool {
    message.contains("has no type declaration")
}

/// Fails on warnings inside compile-only files (JSON-sibling warnings are
/// allowlisted when the siblings are absent, as are gated lint warnings).
fn assert_no_compile_only_warnings(
    resolution: &Resolution,
    is_compile_only: &dyn Fn(&str) -> bool,
    siblings_loaded: bool,
) {
    let mut warnings: Vec<String> = Vec::new();
    for d in resolution.warnings() {
        if !is_compile_only(&d.path) || is_gated_lint(&d.message) {
            continue;
        }
        let json_sibling = d.message.contains("JSONEncoder")
            || d.message.contains("JSONTokenizer")
            || d.message.contains("JSONToken");
        if json_sibling && !siblings_loaded {
            continue;
        }
        warnings.push(format!("{}:{}: {}", d.path, d.span.line, d.message));
    }
    assert!(
        warnings.is_empty(),
        "resolve warnings:\n{}",
        warnings.join("\n")
    );
}

/// Compile-only samples (build column of `docs/workflow/collect-as3.md`):
/// parse *and* resolve cleanly.
const COMPILE_ONLY: &[&str] = &[
    "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12", "13", "14", "15", "16",
    "17", "18", "19", "21", "27", "28", "30", "31", "32", "33", "34", "35", "36",
];

fn samples_dir() -> PathBuf {
    std::env::var("FLEX_SAMPLES_DIR").map_or_else(
        |_| {
            let home = std::env::var("HOME").expect("HOME must be set");
            Path::new(&home).join("tmp/flex-samples/as3")
        },
        PathBuf::from,
    )
}

fn collect_dir() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME must be set");
    Path::new(&home).join("tmp/flex-collect")
}

/// `(file name, source text)` for every `.as` sample, sorted.
fn as_sources(dir: &Path) -> Vec<(String, String)> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("cannot read samples dir {}: {e}", dir.display()))
        .map(|e| e.expect("dir entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "as"))
        .collect();
    entries.sort();
    assert!(!entries.is_empty(), "no .as files in {}", dir.display());
    entries
        .into_iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            let mut src = std::fs::read_to_string(&p).expect("read sample");
            // Ruffle-authored samples carry a BOM.
            if let Some(stripped) = src.strip_prefix('\u{feff}') {
                src = stripped.to_string();
            }
            (name, src)
        })
        .collect()
}

/// Extract `<mx:Script>` / `<fx:Script>` CDATA bodies (test-only string scan;
// the real MXML grammar lives in `flex-mxml`).
fn mxml_scripts(dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("read samples dir")
        .map(|e| e.expect("dir entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "mxml"))
        .collect();
    entries.sort();
    assert!(!entries.is_empty(), "no .mxml files");
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let src = std::fs::read_to_string(&path).expect("read mxml");
        let mut rest = src.as_str();
        let mut n = 0;
        loop {
            let start = rest
                .find("<mx:Script>")
                .or_else(|| rest.find("<fx:Script>"));
            let Some(open) = start else { break };
            let after_open = &rest[open..];
            let cdata = after_open.find("<![CDATA[").expect("script CDATA");
            let body_start = open + cdata + "<![CDATA[".len();
            let close = rest[body_start..].find("]]>").expect("CDATA close");
            let body = rest[body_start..body_start + close].trim().to_string();
            if !body.is_empty() {
                out.push((format!("{name}#{n}"), body));
                n += 1;
            }
            rest = &rest[body_start + close + "]]>".len()..];
        }
    }
    out
}

/// as3corelib JSON siblings (same repo/commit as samples 32–34) that close
/// the `com.adobe.serialization.json` package. Missing files are skipped
/// (the JSON warnings are then allowlisted instead of resolved).
fn sibling_sources() -> Vec<(String, String)> {
    let base = collect_dir().join("as3corelib/src/com/adobe/serialization/json");
    let mut out = Vec::new();
    for file in [
        "JSONEncoder.as",
        "JSONToken.as",
        "JSONTokenType.as",
        "JSONTokenizer.as",
    ] {
        let path = base.join(file);
        if let Ok(src) = std::fs::read_to_string(&path) {
            out.push((file.to_string(), src));
        }
    }
    out
}

#[test]
fn all_as_samples_parse() {
    let dir = samples_dir();
    if !dir.is_dir() {
        return;
    }
    let sources = as_sources(&dir);
    assert_eq!(sources.len(), 38, "expected 38 .as samples");
    for (name, src) in &sources {
        parse(src).unwrap_or_else(|e| panic!("{name} must parse: {e}"));
    }
}

#[test]
fn mxml_script_bodies_parse() {
    let dir = samples_dir();
    if !dir.is_dir() {
        return;
    }
    let scripts = mxml_scripts(&dir);
    assert!(!scripts.is_empty(), "expected Script bodies");
    for (name, body) in &scripts {
        // Scriptlets land in the generated component class, so parse them
        // as class members (a bare `public` at top level is correctly
        // rejected: the reference requires a package there).
        let wrapped = format!("package {{ public class Scriptlet {{ {body} }} }}");
        parse(&wrapped).unwrap_or_else(|e| panic!("{name} script must parse: {e}"));
    }
}

#[test]
fn compile_only_samples_resolve() {
    let dir = samples_dir();
    if !dir.is_dir() {
        return;
    }
    let sources = as_sources(&dir);
    let siblings = sibling_sources();
    let siblings_loaded = !siblings.is_empty();

    let mut resolver = Resolver::new();
    for (name, src) in &sources {
        let program = parse(src).unwrap_or_else(|e| panic!("{name} must parse: {e}"));
        resolver.add_source(name, &program);
    }
    for (name, src) in &siblings {
        let program = parse(src).unwrap_or_else(|e| panic!("sibling {name} must parse: {e}"));
        resolver.add_source(name, &program);
    }
    let resolution: Resolution = resolver.finish();

    let compile_only: HashSet<&str> = COMPILE_ONLY.iter().copied().collect();
    let is_compile_only = |path: &str| compile_only.contains(&path.get(..2).unwrap_or_default());

    assert_no_unexpected_errors(&resolution, &is_compile_only);

    assert_no_compile_only_warnings(&resolution, &is_compile_only, siblings_loaded);

    // Spot-check the symbol tables the pass promises.
    let harness = &resolution.packages["com.adobe.test"];
    assert!(harness.classes.contains_key("Assert"));
    assert!(harness.classes.contains_key("Utils"));
    let json = &resolution.packages["com.adobe.serialization.json"];
    assert!(json.classes.contains_key("JSON"));
    assert!(json.classes.contains_key("JSONDecoder"));
    assert!(json.classes.contains_key("JSONParseError"));
    if siblings_loaded {
        assert!(json.classes.contains_key("JSONEncoder"));
        assert!(json.classes.contains_key("JSONTokenizer"));
    }
    // No diagnostic may complain about a warning-free compile-only sample
    // (gated lint warnings ride along unprinted, as above).
    if siblings_loaded {
        for d in &resolution.diagnostics {
            assert!(
                !(d.severity == Severity::Warning
                    && is_compile_only(&d.path)
                    && !is_gated_lint(&d.message)),
                "unexpected warning in {}: {}",
                d.path,
                d.message
            );
        }
    }
}
