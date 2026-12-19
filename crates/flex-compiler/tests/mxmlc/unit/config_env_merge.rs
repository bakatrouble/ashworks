//! Env layer and layered merge: precedence
//! defaults < flex-config.xml < TOML < env < CLI, with lists
//! concatenating and scalars replacing (keep-as3-metadata unions;
//! `locale` replaces, the Java plain-layer rule — FLEX-163).

use flex_compiler::mxmlc::cli::config_args::merge::{apply_env, merge_over, resolved_flexlib};
use flex_compiler::mxmlc::cli::config_args::mxmlc_args::MxmlcArgs;

use super::config_parse::argv;

#[test]
fn resolved_flexlib_precedence_table() {
    // CLI names the frameworks dir itself.
    assert_eq!(
        resolved_flexlib(Some("/cli"), Some("/toml"), Some("/home")),
        "/cli"
    );
    // Env beats TOML; raw FLEX_HOME gains the `frameworks` segment
    // (launcher `+flexlib=$FLEX_HOME/frameworks` semantics).
    assert_eq!(
        resolved_flexlib(None, Some("/toml"), Some("/home")),
        "/home/frameworks"
    );
    assert_eq!(resolved_flexlib(None, Some("/toml"), None), "/toml");
    assert_eq!(
        resolved_flexlib(None, None, Some("/home")),
        "/home/frameworks"
    );
    assert_eq!(resolved_flexlib(None, None, None), ".");
}

#[test]
fn apply_env_fills_flexlib_only() {
    let mut args = MxmlcArgs::default();
    args.tokens.flexlib = Some("/toml".to_string());
    apply_env(&mut args, None);
    assert_eq!(args.tokens.flexlib.as_deref(), Some("/toml"));
    apply_env(&mut args, Some("/home"));
    assert_eq!(args.tokens.flexlib.as_deref(), Some("/home/frameworks"));
}

#[test]
fn merge_lists_concat_scalars_replace() {
    let mut base = MxmlcArgs::parse_compat(&argv(&[
        "--locale=en_US",
        "-source-path=a",
        "--output=toml.swf",
        "--flexlib=/toml-fx",
        "Base.mxml",
    ]))
    .expect("base parse");
    let upper = MxmlcArgs::parse_compat(&argv(&[
        "--locale=ja_JP",
        "-source-path=b",
        "--debug=true",
        "Upper.mxml",
    ]))
    .expect("upper parse");
    merge_over(&mut base, &upper);
    // Locale is the Java plain-layer exception: the upper layer
    // replaces (no `+=` in the parsed fields; appends fold in
    // `flex-config`, FLEX-163).
    assert_eq!(base.paths.locale, vec!["ja_JP".to_string()]);
    assert_eq!(
        base.paths.source_path,
        vec!["a".to_string(), "b".to_string()]
    );
    // Scalar absent in upper keeps base; present replaces.
    assert_eq!(base.output.output.as_deref(), Some("toml.swf"));
    assert_eq!(base.compiler.debug_value(), Some(true));
    assert_eq!(base.tokens.flexlib.as_deref(), Some("/toml-fx"));
    // Positional replaces when upper non-empty.
    assert_eq!(base.file_specs, vec!["Upper.mxml".to_string()]);
}

#[test]
fn merge_keep_as3_metadata_unions() {
    let mut base = MxmlcArgs::parse_compat(&argv(&[
        "--compiler.keep-as3-metadata=A",
        "--compiler.keep-as3-metadata=B",
        "Main.mxml",
    ]))
    .expect("base parse");
    let upper = MxmlcArgs::parse_compat(&argv(&[
        "--compiler.keep-as3-metadata=B",
        "--compiler.keep-as3-metadata=C",
        "Main.mxml",
    ]))
    .expect("upper parse");
    merge_over(&mut base, &upper);
    assert_eq!(
        base.compiler.compiler_keep_as3_metadata,
        vec!["A".to_string(), "B".to_string(), "C".to_string()]
    );
}

#[test]
fn locale_field_occurrences_dotted_first_short_leads() {
    // Fallback occurrence order (no raw scan): dotted field first,
    // short field second, so the short spelling leads the fold.
    let parsed = MxmlcArgs::parse_compat(&argv(&[
        "--compiler.locale=ja_JP",
        "--locale=en_US,fr_FR",
        "Main.mxml",
    ]))
    .expect("parse");
    assert_eq!(
        parsed.paths.locale_occurrences(),
        Some(vec![
            flex_config::LocaleOccurrence::plain(vec!["ja_JP".to_string()]),
            flex_config::LocaleOccurrence::plain(vec!["en_US".to_string(), "fr_FR".to_string()]),
        ])
    );
}

#[test]
fn full_layer_stack_cli_beats_env_beats_toml() {
    // TOML layer (as parsed CLI-shaped values), then env, then CLI.
    let mut args =
        MxmlcArgs::parse_compat(&argv(&["--flexlib=/toml-fx", "Main.mxml"])).expect("toml parse");
    apply_env(&mut args, Some("/home"));
    assert_eq!(args.tokens.flexlib.as_deref(), Some("/home/frameworks"));
    let cli =
        MxmlcArgs::parse_compat(&argv(&["--flexlib=/cli-fx", "Main.mxml"])).expect("cli parse");
    merge_over(&mut args, &cli);
    assert_eq!(args.tokens.flexlib.as_deref(), Some("/cli-fx"));
    assert_eq!(
        resolved_flexlib(
            args.tokens.flexlib.as_deref().filter(|v| *v == "/cli-fx"),
            Some("/toml-fx"),
            Some("/home")
        ),
        "/cli-fx"
    );
}
