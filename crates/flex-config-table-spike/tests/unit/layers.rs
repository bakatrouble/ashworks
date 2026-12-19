//! TOML/env layering, modern clap builder, and typed-view
//! checks. The oracle for layering is the generated serde +
//! `FlexConfigGroup` glue semantics (`config-crate.md`):
//! defaults < file < TOML < env < CLI.

use flex_config_table_spike::buffer::{ConfigBuffer, Source, Value};
use flex_config_table_spike::clap_build::{modern_command, parse_modern};
use flex_config_table_spike::legacy::parse_legacy;
use flex_config_table_spike::table::{PROTOTYPE_TABLE, row};
use flex_config_table_spike::toml_env::{apply_env, load_toml};
use flex_config_table_spike::view::{PrototypeView, benchmark_enabled};

fn argv(raw: &[&str]) -> Vec<String> {
    raw.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn toml_loads_flat_document() {
    let (buffer, unknown) = load_toml(
        PROTOTYPE_TABLE,
        "debug = false\noutput = \"o.swc\"\ndiagnostics-format = \"json\"\njobs = \"4\"\nload-config = [\"a.xml\", \"b.xml\"]\nextra-key = 1\n",
    )
    .expect("toml");
    assert_eq!(unknown, ["extra-key"]);
    let view = PrototypeView::from_buffer(&buffer).expect("view");
    assert_eq!(view.toggles.debug, Some(false));
    assert_eq!(view.shared.output.as_deref(), Some("o.swc"));
    assert_eq!(view.shared.diagnostics_format.as_deref(), Some("json"));
    assert_eq!(view.shared.load_config, ["a.xml", "b.xml"]);
    assert_eq!(buffer.get("debug").map(|t| t.source), Some(Source::Toml));
}

#[test]
fn toml_rejects_wrong_types_and_values() {
    assert!(load_toml(PROTOTYPE_TABLE, "debug = \"yes\"\n").is_err());
    assert!(load_toml(PROTOTYPE_TABLE, "diagnostics-format = \"yaml\"\n").is_err());
    assert!(load_toml(PROTOTYPE_TABLE, "load-config = \"a.xml\"\n").is_err());
}

#[test]
fn env_fills_flexlib_with_suffix() {
    let mut buffer = ConfigBuffer::new();
    apply_env(PROTOTYPE_TABLE, &mut buffer, &|name| {
        (name == "FLEX_HOME").then(|| "/opt/flex".to_string())
    });
    let view = PrototypeView::from_buffer(&buffer).expect("view");
    assert_eq!(view.shared.flexlib.as_deref(), Some("/opt/flex/frameworks"));
    assert_eq!(buffer.get("flexlib").map(|t| t.source), Some(Source::Env));
}

#[test]
fn layers_apply_toml_then_env_then_cli() {
    let (mut base, _) =
        load_toml(PROTOTYPE_TABLE, "flexlib = \"/toml\"\ndebug = false\n").expect("toml");
    apply_env(PROTOTYPE_TABLE, &mut base, &|_| Some("/env".to_string()));
    let cli = parse_legacy(PROTOTYPE_TABLE, &argv(&["+flexlib=/cli"])).expect("cli");
    base.apply_layer(&cli, PROTOTYPE_TABLE);
    let view = PrototypeView::from_buffer(&base).expect("view");
    assert_eq!(view.shared.flexlib.as_deref(), Some("/cli"));
    // debug came only from TOML and survives the (flexlib-only) CLI layer.
    assert_eq!(view.toggles.debug, Some(false));

    // Without CLI, env beats TOML.
    let (mut base, _) = load_toml(PROTOTYPE_TABLE, "flexlib = \"/toml\"\n").expect("toml");
    apply_env(PROTOTYPE_TABLE, &mut base, &|_| Some("/env".to_string()));
    let view = PrototypeView::from_buffer(&base).expect("view");
    assert_eq!(view.shared.flexlib.as_deref(), Some("/env/frameworks"));
}

#[test]
fn modern_command_builds_and_parses_same_values() {
    let buffer = parse_modern(
        PROTOTYPE_TABLE,
        &argv(&[
            "--debug=false",
            "--output=o.swc",
            "--jobs=4",
            "--diagnostics-format=json",
            "--load-config=a.xml",
            "--load-config=b.xml",
            "main.as",
        ]),
    )
    .expect("modern");
    let view = PrototypeView::from_buffer(&buffer).expect("view");
    assert_eq!(view.toggles.debug, Some(false));
    assert_eq!(view.shared.output.as_deref(), Some("o.swc"));
    assert_eq!(view.toggles.jobs.as_deref(), Some("4"));
    assert_eq!(view.shared.diagnostics_format.as_deref(), Some("json"));
    assert_eq!(view.shared.load_config, ["a.xml", "b.xml"]);
    assert_eq!(buffer.positionals(), ["main.as"]);

    // Bare optional toggle on the modern surface: present, no value.
    let buffer = parse_modern(PROTOTYPE_TABLE, &argv(&["--benchmark"])).expect("modern");
    assert!(buffer.is_present("benchmark"));
    assert_eq!(
        buffer.get("benchmark").map(|t| &t.value),
        Some(&Value::PresentNoValue)
    );

    // Help is generated from the same rows.
    let help = modern_command(PROTOTYPE_TABLE).render_help().to_string();
    assert!(help.contains("--debug"), "help:\n{help}");
    assert!(help.contains("--output"), "help:\n{help}");
    assert!(help.contains("--diagnostics-format"), "help:\n{help}");
}

#[test]
fn modern_rejects_bad_enum_and_unknown() {
    assert!(parse_modern(PROTOTYPE_TABLE, &argv(&["--diagnostics-format=yaml"])).is_err());
    assert!(parse_modern(PROTOTYPE_TABLE, &argv(&["--bogus=1"])).is_err());
    assert!(parse_modern(PROTOTYPE_TABLE, &argv(&["--debug=maybe"])).is_err());
}

#[test]
fn typed_view_rejects_wrong_variant() {
    let mut buffer = ConfigBuffer::new();
    let debug = row("debug").expect("row");
    buffer.set(debug, Value::Str("not-a-bool".to_string()), Source::Cli);
    assert!(PrototypeView::from_buffer(&buffer).is_err());
}

#[test]
fn benchmark_tolerant_reading() {
    assert!(benchmark_enabled(None, true));
    assert!(benchmark_enabled(Some("true"), false));
    assert!(benchmark_enabled(Some("1"), false));
    assert!(!benchmark_enabled(Some("false"), false));
    assert!(!benchmark_enabled(Some("0"), false));
    assert!(!benchmark_enabled(Some("xyz"), false));
    assert!(!benchmark_enabled(None, false));
}
