//! Config `<external-library-path>` (playerglobal) and the report's base
//! ancestor rule: public API only (`staging::swc_inputs`, `cli::run`).

use std::path::PathBuf;

use super::cli_basic::run_to_string;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-extcfg-{name}-{n}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

#[test]
fn commented_config_blocks_are_not_live_entries() {
    // Shipped `air-config.xml` comments out its theme/source-path
    // blocks with literal `string` placeholders; the staging scans must
    // not stage them (Java SAX never sees comment content). Likewise a
    // commented external-library-path contributes no entry.
    let air_like = "<flex-config><compiler>\n\
        <!--\n<theme><filename>string</filename><filename>string</filename></theme>\n-->\n\
        <!-- <external-library-path><path-element>string</path-element></external-library-path> -->\n\
        </compiler></flex-config>";
    let extra = flex_compiler::mxmlc::staging::config::parse_extra_config(&[air_like]);
    assert!(extra.themes.is_empty(), "themes: {:?}", extra.themes);
    let entries = flex_compiler::mxmlc::staging::swc_inputs::config_external_entries(
        &[air_like.to_string()],
        "/sdk",
        "11.1",
    );
    assert!(entries.is_empty(), "externals: {entries:?}");
    // Live entries after a comment still scan.
    let mixed = format!(
        "{air_like}<flex-config><compiler><theme><filename>real.css</filename></theme></compiler></flex-config>"
    );
    let extra = flex_compiler::mxmlc::staging::config::parse_extra_config(&[&mixed]);
    assert_eq!(extra.themes, vec!["real.css".to_string()]);
}

#[test]
fn config_preloader_scans_last_layer_wins() {
    // airmobile-config sets `<compiler><preloader>`; the staging scan
    // feeds `PreLink.getPreloaderClass` arm 2 under the CLI flag.
    let first = "<flex-config><compiler><preloader>spark.preloaders.SplashScreen</preloader></compiler></flex-config>";
    let extra = flex_compiler::mxmlc::staging::config::parse_extra_config(&[first]);
    assert_eq!(
        extra.preloader.as_deref(),
        Some("spark.preloaders.SplashScreen")
    );
    let second = "<flex-config><compiler><preloader>mx.preloaders.DownloadProgressBar</preloader></compiler></flex-config>";
    let extra = flex_compiler::mxmlc::staging::config::parse_extra_config(&[first, second]);
    assert_eq!(
        extra.preloader.as_deref(),
        Some("mx.preloaders.DownloadProgressBar")
    );
    let commented =
        "<flex-config><compiler><!-- <preloader>nope</preloader> --></compiler></flex-config>";
    let extra = flex_compiler::mxmlc::staging::config::parse_extra_config(&[commented]);
    assert_eq!(extra.preloader, None);
}

#[test]
fn runtime_homes_precedence_file_over_env() {
    // Java `expandRuntimeTokens` (`CompilerConfiguration.java:196-237`):
    // env.properties wins over the process env; unresolved air home
    // stays the verbatim `{airHome}` token, player home falls back to
    // the flexlib `libs/player` tree (port hermetic deviation).
    let none = |_: &str| None;
    let homes =
        flex_compiler::mxmlc::staging::env::resolve_runtime_homes("/sdk/frameworks", &[], &none);
    assert_eq!(homes.air, "{airHome}");
    assert_eq!(homes.playerglobal, "/sdk/frameworks/libs/player");
    let env = |key: &str| match key {
        "AIR_HOME" => Some("/env/air".to_string()),
        "PLAYERGLOBAL_HOME" => Some("/env/player".to_string()),
        _ => None,
    };
    let homes =
        flex_compiler::mxmlc::staging::env::resolve_runtime_homes("/sdk/frameworks", &[], &env);
    assert_eq!(homes.air, "/env/air");
    assert_eq!(homes.playerglobal, "/env/player");
    let props = vec![
        ("env.AIR_HOME".to_string(), "/file/air".to_string()),
        (
            "env.PLAYERGLOBAL_HOME".to_string(),
            "/file/player".to_string(),
        ),
    ];
    let homes =
        flex_compiler::mxmlc::staging::env::resolve_runtime_homes("/sdk/frameworks", &props, &env);
    assert_eq!(homes.air, "/file/air");
    assert_eq!(homes.playerglobal, "/file/player");
    // airconfig expansion composes: unresolved air stays verbatim.
    let air_config = "<flex-config><compiler><external-library-path>\n\
        <path-element>{airHome}/frameworks/libs/air/airglobal.swc</path-element>\n\
        </external-library-path></compiler></flex-config>";
    let entries = flex_compiler::mxmlc::staging::swc_inputs::config_external_entries(
        &[air_config.to_string()],
        "/sdk/frameworks",
        "27.0",
    );
    let air_home = flex_compiler::mxmlc::staging::env::runtime_homes("/sdk/frameworks").air;
    assert_eq!(
        entries,
        vec![format!("{air_home}/frameworks/libs/air/airglobal.swc")]
    );
}

#[test]
fn config_external_path_expands_playerglobal_tokens() {
    // `frameworks/flex-config.xml`: `{playerglobalHome}/{targetPlayerMajorVersion}.
    // {targetPlayerMinorVersion}/playerglobal.swc` for target 11.1.
    let config = "<flex-config><compiler><external-library-path>\n\
        <path-element>{playerglobalHome}/{targetPlayerMajorVersion}.{targetPlayerMinorVersion}/playerglobal.swc</path-element>\n\
        </external-library-path></compiler></flex-config>";
    let entries = flex_compiler::mxmlc::staging::swc_inputs::config_external_entries(
        &[config.to_string()],
        "/sdk/frameworks",
        "11.1",
    );
    let player_home =
        flex_compiler::mxmlc::staging::env::runtime_homes("/sdk/frameworks").playerglobal;
    assert_eq!(
        entries,
        vec![format!("{player_home}/11.1/playerglobal.swc")]
    );
    let none = flex_compiler::mxmlc::staging::swc_inputs::config_external_entries(
        &["<flex-config/>".to_string()],
        "/sdk/frameworks",
        "11.1",
    );
    assert!(none.is_empty());
}

/// Compile `source` (class `name`) against the real SDK with the playerglobal
/// external path from config, returning the link report. `None` (with a
/// notice) when `FLEX_HOME` does not point at a built SDK.
fn sdk_link_report(name: &str, source: &str) -> Option<String> {
    let Some(flex) = std::env::var_os("FLEX_HOME").map(PathBuf::from) else {
        eprintln!("skip: FLEX_HOME unset");
        return None;
    };
    let frameworks = flex.join("frameworks");
    if !frameworks
        .join("libs/player/11.1/playerglobal.swc")
        .is_file()
    {
        eprintln!("skip: playerglobal 11.1 absent under FLEX_HOME");
        return None;
    }
    let dir = scratch(name);
    let config = dir.join("config.xml");
    std::fs::write(
        &config,
        "<flex-config><compiler><external-library-path>\n\
         <path-element>{playerglobalHome}/{targetPlayerMajorVersion}.{targetPlayerMinorVersion}/playerglobal.swc</path-element>\n\
         </external-library-path></compiler></flex-config>",
    )
    .expect("write config");
    std::fs::write(dir.join(format!("{name}.as")), source).expect("write source");
    let report = dir.join("link.xml");
    let target = dir
        .join(format!("{name}.as"))
        .to_string_lossy()
        .into_owned();
    let config_arg = format!("--load-config={}", config.display());
    let report_arg = format!("-link-report={}", report.display());
    let output_arg = format!("-output={}", dir.join(format!("{name}.swf")).display());
    let flexlib = frameworks.to_string_lossy().into_owned();
    let (code, _, err) = run_to_string(&[
        "--flexlib",
        &flexlib,
        &config_arg,
        &report_arg,
        &output_arg,
        &target,
    ]);
    assert_eq!(code, 0, "stderr was: {err}");
    Some(std::fs::read_to_string(&report).expect("report written"))
}

#[test]
fn sprite_base_is_extern_and_has_no_ancestor_edges() {
    let Some(xml) = sdk_link_report(
        "Sub",
        "package {\nimport flash.display.Sprite;\npublic class Sub extends Sprite {\npublic function Sub() {}\n}\n}\n",
    ) else {
        return;
    };
    // The base is an extern (`ext`), never `missing` (the config's playerglobal
    // is type-check-only, so it is never linked).
    assert!(xml.contains("<ext id=\"flash.display:Sprite\""), "{xml}");
    assert!(
        !xml.contains("<missing id=\"flash.display:Sprite\""),
        "{xml}"
    );
    // The emitter splices the base chain into the pool; the report keeps only
    // the direct `pre`, never the ancestors as edges.
    for ancestor in [
        "flash.display:DisplayObject",
        "flash.events:EventDispatcher",
    ] {
        assert!(
            !xml.contains(&format!("<dep id=\"{ancestor}\"")),
            "{ancestor}: {xml}"
        );
    }
}

#[test]
fn primitive_signature_types_are_not_edges() {
    // `String` in a return type is a signature-only pool entry; the reference
    // records no edge for it (only code-level references and catch types).
    let Some(xml) = sdk_link_report(
        "Prim",
        "package {\npublic class Prim {\npublic function Prim() {}\npublic function run():String { return \"hi\"; }\n}\n}\n",
    ) else {
        return;
    };
    assert!(!xml.contains("<dep id=\"String\""), "{xml}");
    assert!(!xml.contains("<ext id=\"String\""), "{xml}");
}

#[test]
fn xml_literal_is_no_edge_but_explicit_xml_is() {
    // Java records explicit `XML` references as unresolved-set edges
    // (`As3Compiler.java:606-609`) but XML literals are constants
    // that construct the class without any source reference.
    let Some(literal) = sdk_link_report(
        "XmlLit",
        "package {\npublic class XmlLit {\npublic function XmlLit() { var x:* = <a>hit</a>; }\n}\n}\n",
    ) else {
        return;
    };
    assert!(!literal.contains("<dep id=\"XML\""), "{literal}");
    let Some(explicit) = sdk_link_report(
        "XmlNew",
        "package {\npublic class XmlNew {\npublic function XmlNew() { var x:XML = new XML('<a/>'); }\n}\n}\n",
    ) else {
        return;
    };
    assert!(explicit.contains("<dep id=\"XML\""), "{explicit}");
}
