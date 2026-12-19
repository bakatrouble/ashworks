//! TOML round-trip: the unified structs serialize to a flat TOML
//! document and deserialize back to identical values, with the
//! `flex.toml` key spellings pinned for the project-subset fields.

use flex_compiler::mxmlc::cli::config_args::mxmlc_args::MxmlcArgs;

use super::config_parse::argv;

#[test]
fn toml_roundtrip_rich_parse() {
    let raw = argv(&[
        "--output=out.swf",
        "--target-player=27.0",
        "--locale=en_US,ja_JP",
        "-source-path=a,b",
        "--debug=true",
        "--check",
        "--diagnostics-format=json",
        "--default-size",
        "800",
        "600",
        "--frames.frame=extra,Foo",
        "--optimizer.passes=a,b",
        "Main.mxml",
    ]);
    let parsed = MxmlcArgs::parse_compat(&raw).expect("parse");
    let text = toml::to_string(&parsed).expect("serialize");
    let back: MxmlcArgs = toml::from_str(&text).expect("deserialize");
    assert_eq!(parsed, back, "TOML:\n{text}");
}

#[test]
fn toml_roundtrip_defaults() {
    let parsed = MxmlcArgs::default();
    let text = toml::to_string(&parsed).expect("serialize");
    let back: MxmlcArgs = toml::from_str(&text).expect("deserialize");
    assert_eq!(parsed, back, "TOML:\n{text}");
}

#[test]
fn toml_keys_use_flex_spellings() {
    let raw = argv(&[
        "--source-path=src",
        "--compiler.library-path=libs",
        "--compiler.external-library-path=ext",
        "--locale=en_US",
        "--target-player=27.0",
        "--debug",
        "Main.mxml",
    ]);
    let parsed = MxmlcArgs::parse_compat(&raw).expect("parse");
    let text = toml::to_string(&parsed).expect("serialize");
    // flex.toml `[compiler]` spellings for the prefix-less fields.
    for key in ["source-path", "locale", "target-player", "debug"] {
        assert!(text.contains(key), "missing {key} in:\n{text}");
    }
    // Dotted CLI spellings stay distinct flat keys (quoted in TOML).
    assert!(text.contains("compiler.library-path"), "TOML:\n{text}");
    assert!(
        text.contains("compiler.external-library-path"),
        "TOML:\n{text}"
    );
    // The project-subset keys match `flex.toml` COMPILER_KEYS names
    // (docs/workflow/toml-project.md option table).
    let back: MxmlcArgs = toml::from_str(&text).expect("deserialize");
    assert_eq!(back.paths.source_path, vec!["src".to_string()]);
    assert_eq!(back.target_player.target_player.as_deref(), Some("27.0"));
}

#[test]
fn toml_group_roundtrip() {
    let paths = flex_compiler::mxmlc::cli::config_args::paths::Paths {
        source_path: vec!["a".to_string(), "b".to_string()],
        locale: vec!["en_US".to_string()],
        ..Default::default()
    };
    let text = toml::to_string(&paths).expect("serialize");
    let back: flex_compiler::mxmlc::cli::config_args::paths::Paths =
        toml::from_str(&text).expect("deserialize");
    assert_eq!(paths, back, "TOML:\n{text}");
}
