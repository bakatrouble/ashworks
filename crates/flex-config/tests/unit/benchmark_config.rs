//! Top-level `<benchmark>` / `<benchmark-compiler-details>` layering
//! (FLEX-74 slice 12): Java field defaults false/0
//! (`Configuration.java:368,393`), file layer sets them, CLI layer
//! wins in both directions.

use flex_config::{CliOverrides, FlexConfig, Source, TokenContext};

fn tokens() -> TokenContext {
    TokenContext::new("/sdk/frameworks", "flex")
}

const BENCH_XML: &str = "<flex-config>\
    <benchmark>true</benchmark>\
    <benchmark-compiler-details>5</benchmark-compiler-details>\
    </flex-config>";

#[test]
fn benchmark_defaults_off() {
    let config = FlexConfig::defaults();
    assert!(!config.benchmark.value);
    assert_eq!(config.benchmark.source, Source::Defaults);
    assert_eq!(config.benchmark_compiler_details.value, 0);
    assert_eq!(config.benchmark_compiler_details.source, Source::Defaults);
}

#[test]
fn benchmark_file_layer_sets_both() {
    let mut config = FlexConfig::defaults();
    config.apply_file(BENCH_XML, &tokens()).unwrap();
    assert!(config.benchmark.value);
    assert_eq!(config.benchmark.source, Source::File);
    assert_eq!(config.benchmark_compiler_details.value, 5);
    assert_eq!(config.benchmark_compiler_details.source, Source::File);
    assert!(
        config.dump_xml().contains("<benchmark>true</benchmark>"),
        "dump renders the file-set benchmark element"
    );
}

#[test]
fn benchmark_cli_overrides_file_both_ways() {
    let mut config = FlexConfig::defaults();
    config.apply_file(BENCH_XML, &tokens()).unwrap();
    // CLI off + lower details win over file true/5.
    config.apply_cli(&CliOverrides {
        benchmark: Some(false),
        benchmark_compiler_details: Some(1),
        ..Default::default()
    });
    assert!(!config.benchmark.value);
    assert_eq!(config.benchmark.source, Source::Cli);
    assert_eq!(config.benchmark_compiler_details.value, 1);
    // CLI on + higher details win over file-off defaults.
    let mut config = FlexConfig::defaults();
    config.apply_cli(&CliOverrides {
        benchmark: Some(true),
        benchmark_compiler_details: Some(5),
        ..Default::default()
    });
    assert!(config.benchmark.value);
    assert_eq!(config.benchmark_compiler_details.value, 5);
}

#[test]
fn benchmark_file_bad_int_rejects() {
    let mut config = FlexConfig::defaults();
    let err = config
        .apply_file(
            "<flex-config><benchmark-compiler-details>abc</benchmark-compiler-details></flex-config>",
            &tokens(),
        )
        .expect_err("non-integer details must reject");
    assert!(
        err.to_string().contains("benchmark-compiler-details"),
        "error names the element: {err}"
    );
}

#[test]
fn benchmark_resolve_layers_file_under_cli() {
    let tokens = tokens();
    let resolved = FlexConfig::resolve(
        &[(BENCH_XML, &tokens)],
        &CliOverrides {
            benchmark_compiler_details: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        resolved.benchmark.value,
        "file benchmark kept when CLI absent"
    );
    assert_eq!(resolved.benchmark_compiler_details.value, 1);
}
