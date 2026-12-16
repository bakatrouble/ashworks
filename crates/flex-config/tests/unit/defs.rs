//! Shared-definition smoke tests (FLEX-152 slice 3a): the groups
//! lifted into `flex_config::defs` parse standalone with the same
//! shapes both CLIs accept, and carry the cross-surface metadata
//! (env fallback, possible values) the derive generates.

use clap::Parser;
use flex_config::defs::{Diagnostics, InvocationTokens, OutputFile, TargetPlayer};
use flex_config::group::FlexConfigGroup;

#[derive(Debug, Parser)]
#[command(
    name = "defs-smoke",
    disable_version_flag = true,
    disable_help_flag = true
)]
struct Smoke {
    #[command(flatten)]
    tokens: InvocationTokens,
    #[command(flatten)]
    output: OutputFile,
    #[command(flatten)]
    target_player: TargetPlayer,
    #[command(flatten)]
    diagnostics: Diagnostics,
}

fn parse(raw: &[&str]) -> Smoke {
    let argv: Vec<String> = std::iter::once("defs-smoke".to_string())
        .chain(raw.iter().map(|s| (*s).to_string()))
        .collect();
    Smoke::try_parse_from(argv).unwrap_or_else(|e| panic!("expected accept for {raw:?}: {e}"))
}

#[test]
fn shared_groups_parse_identical_shapes() {
    let parsed = parse(&[
        "--flexlib=/opt/fx",
        "--configname=air",
        "-o",
        "out.swc",
        "--target-player=27.0",
        "--diagnostics-format=json",
    ]);
    assert_eq!(parsed.tokens.flexlib.as_deref(), Some("/opt/fx"));
    assert_eq!(parsed.tokens.configname.as_deref(), Some("air"));
    assert_eq!(parsed.output.output.as_deref(), Some("out.swc"));
    assert_eq!(parsed.target_player.target_player.as_deref(), Some("27.0"));
    assert_eq!(
        parsed.diagnostics.diagnostics_format.as_deref(),
        Some("json")
    );
    // Per-consumer remainders are not part of the shared groups:
    // `--link-report`/`--diagnostics-output` are defined by each
    // CLI (PathBuf rejects empty values, String accepts them).
    assert!(Smoke::try_parse_from(["x", "--link-report=r.txt"]).is_err());
    assert!(Smoke::try_parse_from(["x", "--diagnostics-output=o.json"]).is_err());
    // Rejections shared by both tools: duplicates, missing values,
    // and values outside the diagnostics possible set.
    assert!(Smoke::try_parse_from(["x", "--output=a", "--output=b"]).is_err());
    assert!(Smoke::try_parse_from(["x", "--flexlib"]).is_err());
    assert!(Smoke::try_parse_from(["x", "--diagnostics-format=yaml"]).is_err());
    assert!(Smoke::try_parse_from(["x", "--check"]).is_err());
}

#[test]
fn shared_metadata_and_env() {
    let Some(flexlib) = InvocationTokens::field_meta()
        .iter()
        .find(|m| m.id == "flexlib")
    else {
        panic!("flexlib meta missing");
    };
    assert_eq!(flexlib.env, Some("FLEX_HOME"));
    assert_eq!(flexlib.canonical, "flexlib");
    let mut tokens = InvocationTokens::default();
    tokens.apply_env(&|name| (name == "FLEX_HOME").then(|| "/home".to_string()));
    assert_eq!(tokens.flexlib.as_deref(), Some("/home/frameworks"));
}
