//! `compiler.debug` resolution for compc: the tool default is on
//! (`DefaultsConfigurator.loadCompcDefaults:81` — `compiler.debug=true`
//! below the file/CLI layers, unlike mxmlc's `false` at `:73`), and
//! debug mode is what puts `Debug*` ops, method/parameter debug names
//! and `__go_to_*_definition_help` metadata into library ABCs
//! (`As3Compiler.java:671-679`, `BytecodeEmitter`).

use std::path::PathBuf;

use flex_compiler::compc::args::CompcArgs;
use flex_compiler::compc::config::{Config, token_context};
use flex_compiler::compc::library;
use flex_compiler::compc::roots::{RootSource, Roots};

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("compc-debug-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Resolve `compiler.debug` against a one-file flexlib (`xml` = the
/// `flex-config.xml` body) plus extra CLI tokens.
fn resolve_debug(tag: &str, xml: &str, extra: &[&str]) -> bool {
    let dir = scratch(tag);
    let flexlib = dir.join("frameworks");
    std::fs::create_dir_all(&flexlib).unwrap();
    std::fs::write(flexlib.join("flex-config.xml"), xml).unwrap();
    let mut cli: Vec<String> = vec![
        "-output=out.swc".to_string(),
        format!("-flexlib={}", flexlib.display()),
    ];
    cli.extend(extra.iter().map(|s| (*s).to_string()));
    let args = CompcArgs::parse(&cli).unwrap();
    let tokens = token_context(&args);
    let mut stdout = String::new();
    let mut stderr = String::new();
    let config =
        flex_compiler::compc::config::resolve(&args, &tokens, &mut stdout, &mut stderr).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    config.debug
}

#[test]
fn compc_debug_defaults_on() {
    // No <debug> element in the file layer: the compc default (on)
    // applies, not the resolver's baked-in mxmlc default (off).
    assert!(resolve_debug(
        "unset",
        "<flex-config><compiler><strict>true</strict></compiler></flex-config>",
        &[]
    ));
    // An explicit file value wins over the tool default.
    assert!(!resolve_debug(
        "fileoff",
        "<flex-config><compiler><debug>false</debug></compiler></flex-config>",
        &[]
    ));
    assert!(resolve_debug(
        "fileon",
        "<flex-config><compiler><debug>true</debug></compiler></flex-config>",
        &[]
    ));
    // CLI wins over both (`-debug` and `-compiler.debug` spellings).
    assert!(!resolve_debug(
        "clioff",
        "<flex-config><compiler><strict>true</strict></compiler></flex-config>",
        &["-debug=false"]
    ));
    assert!(resolve_debug(
        "clion",
        "<flex-config><compiler><debug>false</debug></compiler></flex-config>",
        &["-compiler.debug=true"]
    ));
}

/// Resolve `compiler.omit-trace-statements` like [`resolve_debug`].
fn resolve_omit(tag: &str, xml: &str, extra: &[&str]) -> bool {
    let dir = scratch(tag);
    let flexlib = dir.join("frameworks");
    std::fs::create_dir_all(&flexlib).unwrap();
    std::fs::write(flexlib.join("flex-config.xml"), xml).unwrap();
    let mut cli: Vec<String> = vec![
        "-output=out.swc".to_string(),
        format!("-flexlib={}", flexlib.display()),
    ];
    cli.extend(extra.iter().map(|s| (*s).to_string()));
    let args = CompcArgs::parse(&cli).unwrap();
    let tokens = token_context(&args);
    let mut stdout = String::new();
    let mut stderr = String::new();
    let config =
        flex_compiler::compc::config::resolve(&args, &tokens, &mut stdout, &mut stderr).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    config.omit_trace_statements
}

#[test]
fn compc_omit_trace_statements_resolves_layers() {
    // Default on; file layer sets it; both CLI spellings win over files.
    assert!(resolve_omit(
        "omit-unset",
        "<flex-config><compiler><strict>true</strict></compiler></flex-config>",
        &[]
    ));
    assert!(!resolve_omit(
        "omit-fileoff",
        "<flex-config><compiler><omit-trace-statements>false</omit-trace-statements>\
         </compiler></flex-config>",
        &[]
    ));
    assert!(!resolve_omit(
        "omit-clioff",
        "<flex-config><compiler><omit-trace-statements>true</omit-trace-statements>\
         </compiler></flex-config>",
        &["-compiler.omit-trace-statements=false"]
    ));
    assert!(!resolve_omit(
        "omit-aliasoff",
        "<flex-config><compiler><strict>true</strict></compiler></flex-config>",
        &["-omit-trace-statements=false"]
    ));
    assert!(resolve_omit(
        "omit-bareon",
        "<flex-config><compiler><omit-trace-statements>false</omit-trace-statements>\
         </compiler></flex-config>",
        &["-compiler.omit-trace-statements"]
    ));
}

/// Build a one-class library and return the Helper ABC payload.
fn helper_payload(tag: &str, debug: bool) -> Vec<u8> {
    let dir = scratch(tag);
    let src_dir = dir.join("com/dir");
    std::fs::create_dir_all(&src_dir).unwrap();
    let helper = src_dir.join("Helper.as");
    std::fs::write(
        &helper,
        "package com.dir { public class Helper { public function Helper() {} \
         public function triple(n:int):int { return n * 3; } } }\n",
    )
    .unwrap();
    // An (empty) flexlib `libs/` keeps the payload driver in its
    // same-file fallback instead of bailing on the libpath scan.
    std::fs::create_dir_all(dir.join("flexlib/libs")).unwrap();
    let out = dir.join("out");
    let args = CompcArgs {
        output: Some(out.to_string_lossy().into_owned()),
        directory: true,
        ..CompcArgs::default()
    };
    let config = Config {
        flexlib: dir.join("flexlib").to_string_lossy().into_owned(),
        target_player: "11.1".to_string(),
        locales: Vec::new(),
        library_path: Vec::new(),
        keep_as3_metadata: Vec::new(),
        debug,
        omit_trace_statements: true,
        optimize: true,
        strict: true,
        allow_source_path_overlap: false,
        benchmark: false,
        benchmark_compiler_details: 0,
        texts: Vec::new(),
    };
    let roots = Roots {
        sources: vec![RootSource {
            path: helper,
            qname: "com.dir:Helper".to_string(),
            source_name: "com/dir/Helper".to_string(),
        }],
        components: Vec::new(),
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    library::build(&args, &config, &roots, &mut stdout, &mut stderr).unwrap();
    let swf = std::fs::read(out.join("library.swf")).unwrap();
    let payloads = flex_swc::library_script_payloads(&swf);
    let payload = payloads
        .into_iter()
        .find(|(name, _)| name == "com/dir/Helper")
        .map_or_default(|(_, abc)| abc);
    let _ = std::fs::remove_dir_all(&dir);
    payload
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

#[test]
fn library_abc_debug_gate() {
    let debug = helper_payload("on", true);
    // Go-to-definition metadata, the colon-qualified method debug
    // name, and the plain `DebugFile` operand path (no `;` splice).
    assert!(contains(&debug, "__go_to_definition_help"));
    assert!(contains(&debug, "com.dir:Helper/Helper"));
    assert!(contains(&debug, "com/dir/Helper.as"));
    assert!(!contains(&debug, ";com/dir;Helper.as"));
    let stripped = helper_payload("off", false);
    assert!(!stripped.is_empty(), "library must still carry an ABC");
    assert!(!contains(&stripped, "__go_to_definition_help"));
    assert!(!contains(&stripped, "com/dir/Helper.as"));
}
