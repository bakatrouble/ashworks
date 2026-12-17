//! `flex_config` layering tests (moved from `src/lib.rs`, public API only).

use flex_config::{CliOverrides, ConfigError, FlexConfig, Source, TokenContext, stub};

fn tokens() -> TokenContext {
    TokenContext::new("/sdk/frameworks", "flex")
}

const MINIMAL_XML: &str = r#"<?xml version="1.0"?>
<flex-config>
   <target-player>27.0</target-player>
   <swf-version>38</swf-version>
   <compiler>
  <accessible>true</accessible>
  <strict>false</strict>
  <omit-trace-statements>true</omit-trace-statements>
  <locale>
     <locale-element>en_US</locale-element>
  </locale>
  <library-path>
     <path-element>libs</path-element>
     <path-element>${flexlib}/libs/playerglobal.swc</path-element>
  </library-path>
   </compiler>
   <metadata>
  <title>Ignored by the spike subset</title>
   </metadata>
</flex-config>
"#;

#[test]
fn mobile_layers_and_dumps() {
    // `compiler.mobile` (airmobile preset): field default false,
    // file layer sets it, CLI wins, dump renders the value.
    let mut config = FlexConfig::defaults();
    assert!(!config.compiler.mobile.value);
    config
        .apply_file(
            "<flex-config><compiler><mobile>true</mobile></compiler></flex-config>",
            &tokens(),
        )
        .expect("apply mobile file");
    assert!(config.compiler.mobile.value);
    assert_eq!(config.compiler.mobile.source, Source::File);
    let cli = CliOverrides {
        mobile: Some(false),
        ..CliOverrides::default()
    };
    config.apply_cli(&cli);
    assert!(!config.compiler.mobile.value);
    assert_eq!(config.compiler.mobile.source, Source::Cli);
    config
        .apply_file(
            "<flex-config><compiler><mobile>true</mobile></compiler></flex-config>",
            &tokens(),
        )
        .expect("re-apply mobile file");
    let dumped = config.dump_xml();
    assert!(
        dumped.contains("<mobile>true</mobile>"),
        "dump must render mobile=true"
    );
}

#[test]
fn allow_source_path_overlap_layers() {
    // Java field default false (`CompilerConfiguration.java:436`).
    let mut config = FlexConfig::defaults();
    assert!(!config.compiler.allow_source_path_overlap.value);
    config
        .apply_file(
            "<flex-config><compiler><allow-source-path-overlap>true</allow-source-path-overlap></compiler></flex-config>",
            &tokens(),
        )
        .unwrap();
    assert!(config.compiler.allow_source_path_overlap.value);
    assert_eq!(
        config.compiler.allow_source_path_overlap.source,
        Source::File
    );
    let cli = CliOverrides {
        allow_source_path_overlap: Some(false),
        ..Default::default()
    };
    config.apply_cli(&cli);
    assert!(!config.compiler.allow_source_path_overlap.value);
    assert_eq!(
        config.compiler.allow_source_path_overlap.source,
        Source::Cli
    );
    assert!(
        config
            .dump_xml()
            .contains("<allow-source-path-overlap>false</allow-source-path-overlap>")
    );
}

#[test]
fn stub_returns_crate_name() {
    assert_eq!(stub(), "flex-config");
}

#[test]
fn defaults_match_java_load_defaults_for_covered_fields() {
    let config = FlexConfig::defaults();
    assert_eq!(config.target_player.value, "11.1");
    assert_eq!(config.swf_version.value, "14");
    assert!(!config.compiler.accessible.value);
    assert!(config.compiler.strict.value);
    assert!(config.compiler.as3.value);
    assert!(!config.compiler.es.value);
    assert!(config.compiler.optimize.value);
    assert!(config.compiler.omit_trace_statements.value);
    assert!(!config.compiler.debug.value);
    assert!(config.compiler.show_actionscript_warnings.value);
    assert!(config.output.is_none());
}

#[test]
fn file_overrides_defaults_and_expands_flexlib() {
    let mut config = FlexConfig::defaults();
    config.apply_file(MINIMAL_XML, &tokens()).unwrap();
    assert_eq!(config.target_player.value, "27.0");
    assert_eq!(config.target_player.source, Source::File);
    assert!(config.compiler.accessible.value);
    // Untouched field keeps defaults + source.
    assert!(!config.compiler.debug.value);
    assert_eq!(config.compiler.debug.source, Source::Defaults);
    // Token expansion in path lists.
    assert_eq!(
        config.compiler.library_path.value,
        vec![
            "libs".to_string(),
            "/sdk/frameworks/libs/playerglobal.swc".to_string()
        ]
    );
}

#[test]
fn cli_overrides_file_and_later_files_win() {
    let second = r"<flex-config><target-player>27.1</target-player></flex-config>";
    let cli = CliOverrides {
        debug: Some(true),
        ..Default::default()
    };
    let config =
        FlexConfig::resolve(&[(MINIMAL_XML, &tokens()), (second, &tokens())], &cli).unwrap();
    // Later file wins over earlier file.
    assert_eq!(config.target_player.value, "27.1");
    assert_eq!(config.target_player.source, Source::File);
    // CLI wins over both files.
    assert!(config.compiler.debug.value);
    assert_eq!(config.compiler.debug.source, Source::Cli);
    // File-only field untouched by CLI keeps file source.
    assert_eq!(config.swf_version.value, "38");
    assert_eq!(config.swf_version.source, Source::File);
}

#[test]
fn omit_trace_statements_cli_wins_over_file() {
    // Default on (`CompilerConfiguration.java:1444-1457`); the file
    // layer sets it, the CLI layer wins over the file.
    let config =
        FlexConfig::resolve(&[(MINIMAL_XML, &tokens())], &CliOverrides::default()).unwrap();
    assert!(config.compiler.omit_trace_statements.value);
    assert_eq!(config.compiler.omit_trace_statements.source, Source::File);
    let cli = CliOverrides {
        omit_trace_statements: Some(false),
        ..Default::default()
    };
    let config = FlexConfig::resolve(&[(MINIMAL_XML, &tokens())], &cli).unwrap();
    assert!(!config.compiler.omit_trace_statements.value);
    assert_eq!(config.compiler.omit_trace_statements.source, Source::Cli);
}

#[test]
fn invalid_bool_is_an_error() {
    let mut config = FlexConfig::defaults();
    let err = config
        .apply_file(
            "<flex-config><compiler><strict>yes</strict></compiler></flex-config>",
            &tokens(),
        )
        .unwrap_err();
    assert!(matches!(err, ConfigError::Bool(_)), "got: {err}");
}

#[test]
fn dump_round_trips_through_parse() {
    let cli = CliOverrides {
        target_player: Some("27.0".to_string()),
        output: Some("Main.swf".to_string()),
        ..Default::default()
    };
    let config = FlexConfig::resolve(&[(MINIMAL_XML, &tokens())], &cli).unwrap();
    let dumped = config.dump_xml();
    assert!(dumped.contains("<target-player>27.0</target-player>"));
    assert!(dumped.contains("<output>Main.swf</output>"));
    assert!(dumped.contains("<!-- output: the filename of the SWF movie to create-->"));

    let mut reparsed = FlexConfig::defaults();
    reparsed
        .apply_file(&dumped, &tokens())
        .expect("dump must re-parse");
    assert_eq!(reparsed.target_player.value, "27.0");
    assert!(reparsed.compiler.accessible.value);
    assert_eq!(
        reparsed.compiler.library_path.value,
        config.compiler.library_path.value
    );
}

#[test]
fn keep_generated_layers_file_then_cli() {
    // Shipped flex-config.xml pins false; a file layer can turn it on
    // and the CLI flag wins over both.
    let file = "<flex-config><compiler><keep-generated-actionscript>true\
                </keep-generated-actionscript></compiler></flex-config>";
    let mut config = FlexConfig::defaults();
    assert!(!config.compiler.keep_generated_actionscript.value);
    config.apply_file(file, &tokens()).unwrap();
    assert!(config.compiler.keep_generated_actionscript.value);
    assert_eq!(
        config.compiler.keep_generated_actionscript.source,
        Source::File
    );
    let cli = CliOverrides {
        keep_generated_actionscript: Some(false),
        ..Default::default()
    };
    let config = FlexConfig::resolve(&[(file, &tokens())], &cli).unwrap();
    assert!(!config.compiler.keep_generated_actionscript.value);
    assert_eq!(
        config.compiler.keep_generated_actionscript.source,
        Source::Cli
    );
}

#[test]
fn keep_as3_metadata_defaults_empty_and_layers_union() {
    // Java: `as3metadata` starts null; file and CLI layers union
    // (`cfgKeepAs3Metadata`), rather than replacing.
    assert!(
        FlexConfig::defaults()
            .compiler
            .keep_as3_metadata
            .value
            .is_empty()
    );
    let file = "<flex-config><compiler><keep-as3-metadata>\
                <metadata name=\"Bindable\"/><metadata name=\"Custom\"/>\
                </keep-as3-metadata></compiler></flex-config>";
    let cli = CliOverrides {
        keep_as3_metadata: Some(vec!["Custom".to_string(), "Embed".to_string()]),
        ..Default::default()
    };
    let config = FlexConfig::resolve(&[(file, &tokens())], &cli).unwrap();
    assert_eq!(
        config.compiler.keep_as3_metadata.value,
        vec![
            "Bindable".to_string(),
            "Custom".to_string(),
            "Embed".to_string()
        ]
    );
    assert_eq!(config.compiler.keep_as3_metadata.source, Source::Cli);
}

#[test]
fn token_context_default_config_path() {
    assert_eq!(
        tokens().default_config_path(),
        "/sdk/frameworks/flex-config.xml"
    );
}

#[test]
fn system_property_tokens_carry_real_values() {
    use flex_config::{TokenContext, expand_tokens, system_property};

    let cwd = std::env::current_dir()
        .expect("cwd")
        .to_string_lossy()
        .into_owned();
    assert_eq!(system_property("user.dir").as_deref(), Some(cwd.as_str()));
    let home = std::env::var("HOME").expect("HOME on this host");
    assert_eq!(system_property("user.home").as_deref(), Some(home.as_str()));
    assert!(
        system_property("java.home").is_some_and(|value| !value.is_empty()),
        "java.home must be a usable path, not a presence marker"
    );
    let ctx = TokenContext::new("/sdk/frameworks", "flex");
    assert_eq!(ctx.token_value("user.dir").as_deref(), Some(cwd.as_str()));
    assert_eq!(
        expand_tokens("${user.dir}/Hello.as", &ctx),
        format!("{cwd}/Hello.as")
    );
}
