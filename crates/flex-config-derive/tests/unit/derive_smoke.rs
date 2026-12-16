//! Derive smoke test: one annotated struct generates clap
//! parsing, TOML round-trip, field metadata, layered merge, and
//! the env layer — against `::clap`/`::serde`/`::flex_config`
//! (a proc-macro crate cannot export those runtime surfaces
//! itself; see `docs/workflow/config-crate.md`).

use std::path::PathBuf;

use clap::{CommandFactory, FromArgMatches, Parser};
use flex_config::group::FlexConfigGroup;
use flex_config_derive::FlexConfig;

/// Dummy config group proving every supported field shape.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
struct Dummy {
    /// Switch flag.
    #[flex(compat = "flag")]
    pub flag: bool,

    /// Optional-value bool (Java pattern).
    #[flex(compat = "enabled", value_name = "bool")]
    pub enabled: Option<bool>,

    /// Name with an env fallback.
    #[flex(
        compat = "name",
        value_name = "name",
        env = "DUMMY_HOME",
        env_suffix = "/sub"
    )]
    pub name: Option<String>,

    /// Output path.
    #[flex(compat = "path", value_name = "path")]
    pub path: Option<PathBuf>,

    /// Mode with possible values.
    #[flex(compat = "mode", value_name = "mode", possible = ["a", "b"])]
    pub mode: Option<String>,

    /// Repeatable items.
    #[flex(compat = "item", value_name = "item", list)]
    pub items: Vec<String>,

    /// Union-merged names.
    #[flex(compat = "tag", value_name = "tag", union)]
    pub tags: Vec<String>,

    /// Pair of values in one occurrence.
    #[flex(compat = "pair", value_names = ["l", "r"], num_args = "1..=2")]
    pub pair: Option<Vec<String>>,

    /// Invocation state: no clap arg, no TOML key.
    #[flex(skip)]
    pub state: bool,

    /// Multi-spelling scalar (FLEX-161 `aliases`): dotted compat,
    /// leaf `gnu`, plus a further alias.
    #[flex(
        compat = "compiler.aliased",
        gnu = "aliased",
        aliases = ["al"],
        toml = "aliased",
        value_name = "v"
    )]
    pub aliased: Option<String>,
}

/// Top-level consumer shape: the group flattened into a Parser.
#[derive(Debug, Default, Parser)]
#[command(name = "dummy", disable_version_flag = true)]
struct Cli {
    #[command(flatten)]
    dummy: Dummy,
}

fn parse(raw: &[&str]) -> Dummy {
    let argv: Vec<String> = std::iter::once("dummy".to_string())
        .chain(raw.iter().map(std::string::ToString::to_string))
        .collect();
    Cli::try_parse_from(argv).expect("parse").dummy
}

#[test]
fn clap_surface_from_one_definition() {
    let parsed = parse(&[
        "--flag",
        "--enabled=false",
        "--name=n1",
        "--path=p.bin",
        "--mode=a",
        "--item=x",
        "--item=y",
        "--tag=t1",
        "--pair",
        "l1",
        "r1",
    ]);
    assert!(parsed.flag);
    assert_eq!(parsed.enabled, Some(false));
    assert_eq!(parsed.name.as_deref(), Some("n1"));
    assert_eq!(parsed.path, Some(PathBuf::from("p.bin")));
    assert_eq!(parsed.mode.as_deref(), Some("a"));
    assert_eq!(parsed.items, vec!["x".to_string(), "y".to_string()]);
    assert_eq!(parsed.pair, Some(vec!["l1".to_string(), "r1".to_string()]));
    assert!(!parsed.state);
    // Bare optional bool does not eat the next value.
    let parsed = parse(&["--enabled", "--name=n2"]);
    assert_eq!(parsed.enabled, Some(true));
    assert_eq!(parsed.name.as_deref(), Some("n2"));
    // Possible-values rejection and unknown flags still reject.
    assert!(Cli::try_parse_from(["dummy", "--mode=z"]).is_err());
    assert!(Cli::try_parse_from(["dummy", "--nope=1"]).is_err());
}

/// Multi-spelling scalar (FLEX-161 `aliases`): every declared
/// spelling lands on the one field; a second occurrence through
/// any spelling rejects (single-set).
#[test]
fn aliased_spellings_land_on_one_field() {
    for form in ["--compiler.aliased=x", "--aliased=x", "--al=x"] {
        assert_eq!(parse(&[form]).aliased.as_deref(), Some("x"), "{form}");
    }
    assert!(Cli::try_parse_from(["dummy", "--aliased=a", "--al=b"]).is_err());
}

#[test]
fn command_factory_and_from_arg_matches() {
    let command = Cli::command();
    let longs: Vec<String> = command
        .get_arguments()
        .filter_map(|arg| arg.get_long().map(ToString::to_string))
        .collect();
    for want in [
        "flag",
        "enabled",
        "name",
        "path",
        "mode",
        "item",
        "tag",
        "pair",
        "compiler.aliased",
    ] {
        assert!(longs.iter().any(|long| long == want), "missing --{want}");
    }
    let matches = Cli::command()
        .try_get_matches_from(["dummy", "--name=n3"])
        .expect("matches");
    let cli = Cli::from_arg_matches(&matches).expect("from_arg_matches");
    assert_eq!(cli.dummy.name.as_deref(), Some("n3"));
}

/// Optional-value string toggle (compc `-strict` shape): bare
/// occurrence reads as `None`, a value reads as `Some`, and a
/// second occurrence still rejects.
#[derive(Debug, Default, Parser)]
#[command(name = "dummy2", disable_version_flag = true)]
struct Cli2 {
    /// Toggle.
    #[command(flatten)]
    dummy: Toggle,
}

/// Toggle group with a `0..=1` string field.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
struct Toggle {
    /// Optional string.
    #[flex(compat = "strict", value_name = "bool", num_args = "0..=1")]
    pub strict: Option<String>,
}

#[test]
fn opt_string_optional_value_shape() {
    let parse = |raw: &[&str]| {
        let argv: Vec<String> = std::iter::once("dummy2".to_string())
            .chain(raw.iter().map(|s| (*s).to_string()))
            .collect();
        Cli2::try_parse_from(argv)
    };
    assert_eq!(parse(&["--strict"]).expect("bare").dummy.strict, None);
    assert_eq!(
        parse(&["--strict", "maybe"])
            .expect("space")
            .dummy
            .strict
            .as_deref(),
        Some("maybe")
    );
    assert_eq!(
        parse(&["--strict=maybe"])
            .expect("equals")
            .dummy
            .strict
            .as_deref(),
        Some("maybe")
    );
    assert_eq!(parse(&[]).expect("absent").dummy.strict, None);
    assert!(parse(&["--strict=a", "--strict=b"]).is_err());
}

#[test]
fn toml_round_trip_and_keys() {
    let parsed = parse(&["--name=n1", "--item=x", "--enabled=true", "--al=v1"]);
    let text = toml::to_string(&parsed).expect("serialize");
    assert!(text.contains("name = \"n1\""), "TOML:\n{text}");
    assert!(text.contains("aliased = \"v1\""), "TOML:\n{text}");
    assert!(!text.contains("state"), "skip field leaked:\n{text}");
    let back: Dummy = toml::from_str(&text).expect("deserialize");
    assert_eq!(parsed, back);
    // Missing keys default; unknown keys ignored.
    let back: Dummy = toml::from_str("name = \"x\"\nunknown = 1\n").expect("deserialize");
    assert_eq!(back.name.as_deref(), Some("x"));
    assert_eq!(back.items, Vec::<String>::new());
}

/// Replace-merged group (FLEX-163 locale semantics at the group
/// layer): a non-empty upper layer replaces instead of extending.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
struct ReplaceDummy {
    /// Replace-merged locales.
    #[flex(compat = "loc", value_name = "locale", list, replace)]
    pub locales: Vec<String>,
}

#[test]
fn replace_merge_replaces_when_upper_nonempty() {
    let mut base = ReplaceDummy {
        locales: vec!["en_US".to_string()],
    };
    base.merge_over(&ReplaceDummy {
        locales: vec!["ja_JP".to_string()],
    });
    assert_eq!(base.locales, ["ja_JP"]);
    // Empty upper layer keeps the base.
    base.merge_over(&ReplaceDummy::default());
    assert_eq!(base.locales, ["ja_JP"]);
}

#[test]
fn metadata_merge_and_env_glue() {
    let meta = Dummy::field_meta();
    assert_eq!(meta.len(), 10);
    let name = meta
        .iter()
        .find(|entry| entry.id == "name")
        .expect("name meta");
    assert_eq!(name.env, Some("DUMMY_HOME"));
    assert!(
        meta.iter()
            .find(|entry| entry.id == "items")
            .expect("items meta")
            .list
    );
    assert!(
        meta.iter()
            .find(|entry| entry.id == "state")
            .expect("state meta")
            .skip
    );

    let mut base = parse(&["--item=x", "--tag=a", "--tag=b", "--name=toml"]);
    let upper = parse(&["--item=y", "--tag=b", "--tag=c", "--enabled=true"]);
    base.merge_over(&upper);
    assert_eq!(base.items, vec!["x".to_string(), "y".to_string()]);
    assert_eq!(
        base.tags,
        vec!["a".to_string(), "b".to_string(), "c".to_string()],
        "union merge dedups"
    );
    assert_eq!(
        base.name.as_deref(),
        Some("toml"),
        "absent scalar keeps base"
    );
    assert_eq!(base.enabled, Some(true));

    base.apply_env(&|name| (name == "DUMMY_HOME").then(|| "/home".to_string()));
    assert_eq!(
        base.name.as_deref(),
        Some("/home/sub"),
        "env suffix appended"
    );
}
