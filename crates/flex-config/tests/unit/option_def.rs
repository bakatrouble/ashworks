// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-310 phase 0/1 tests: derive-emitted `OptionDef` rows
//! agree with `FieldMeta` on the shared defs groups, and the
//! TOML/env/merge interpreters over those rows match the
//! generated serde/env/merge surfaces.

use flex_config::defs::{Diagnostics, InvocationTokens, OutputFile, TargetPlayer};
use flex_config::group::FlexConfigGroup;
use flex_config::option_def::{Arity, Merge, OptionDef, ValueKind};
use flex_config::option_loader::{ConfigBuffer, Layer, Value, apply_env, load_toml};

fn assert_meta_agrees<G: FlexConfigGroup>(group: &str) {
    let metas = G::field_meta();
    let defs = G::option_defs();
    assert_eq!(defs.len(), metas.len(), "{group}: row count");
    for (def, meta) in defs.iter().zip(metas.iter()) {
        assert_eq!(def.id, meta.id, "{group} id");
        assert_eq!(def.canonical, meta.canonical, "{group} canonical");
        assert_eq!(def.toml, meta.toml, "{group} toml");
        assert_eq!(def.env, meta.env, "{group} env");
        assert_eq!(def.list, meta.list, "{group} list");
        assert_eq!(def.skip, meta.skip, "{group} skip");
        assert_eq!(def.group, group, "{group} group name");
    }
}

fn def<'a>(defs: &'a [OptionDef], id: &str) -> &'a OptionDef {
    defs.iter().find(|d| d.id == id).unwrap()
}

#[test]
fn defs_option_defs_agree_with_field_meta() {
    assert_meta_agrees::<InvocationTokens>("InvocationTokens");
    assert_meta_agrees::<OutputFile>("OutputFile");
    assert_meta_agrees::<TargetPlayer>("TargetPlayer");
    assert_meta_agrees::<Diagnostics>("Diagnostics");

    let tokens = InvocationTokens::option_defs();
    let flexlib = def(tokens, "flexlib");
    assert_eq!(flexlib.kind, ValueKind::SingleString);
    assert_eq!(flexlib.arity, Arity::Exact1);
    assert_eq!(flexlib.env, Some("FLEX_HOME"));
    assert_eq!(flexlib.env_suffix, "/frameworks");
    assert_eq!(flexlib.merge, Merge::ReplaceScalar);
    assert_eq!(flexlib.compat, "flexlib");
    assert_eq!(flexlib.canonical, "flexlib");

    let output = def(OutputFile::option_defs(), "output");
    assert_eq!(output.short, Some('o'));
    assert!(output.aliases.is_empty(), "gnu == compat emits no alias");
    assert_eq!(output.value_names, &["filename"]);

    let diagnostics = def(Diagnostics::option_defs(), "diagnostics_format");
    assert_eq!(diagnostics.kind, ValueKind::SingleString);
    assert_eq!(
        diagnostics.possible,
        &["text", "json", "sarif", "pretty", "short"]
    );
}

#[test]
fn toml_interpreter_matches_serde_for_defs_groups() {
    // Diagnostics: possible-values row.
    let diagnostics = Diagnostics {
        diagnostics_format: Some("json".to_string()),
    };
    let text = toml::to_string(&diagnostics).unwrap();
    let (buffer, unknown) = load_toml(Diagnostics::option_defs(), &text).unwrap();
    assert!(unknown.is_empty(), "unknown keys: {unknown:?}");
    assert_eq!(
        buffer.get("diagnostics_format").map(|t| &t.value),
        Some(&Value::Str("json".to_string()))
    );
    assert_eq!(
        buffer.get("diagnostics_format").map(|t| t.layer),
        Some(Layer::Toml)
    );

    // InvocationTokens: env-backed string + plain string.
    let tokens = InvocationTokens {
        flexlib: Some("/opt/flex".to_string()),
        configname: Some("flex".to_string()),
    };
    let text = toml::to_string(&tokens).unwrap();
    let (buffer, unknown) = load_toml(InvocationTokens::option_defs(), &text).unwrap();
    assert!(unknown.is_empty(), "unknown keys: {unknown:?}");
    assert_eq!(
        buffer.get("flexlib").map(|t| &t.value),
        Some(&Value::Str("/opt/flex".to_string()))
    );
    assert_eq!(
        buffer.get("configname").map(|t| &t.value),
        Some(&Value::Str("flex".to_string()))
    );

    // Unknown keys are reported, not silently dropped.
    let (_buffer, unknown) = load_toml(
        Diagnostics::option_defs(),
        "diagnostics-format = \"text\"\nbogus = 1\n",
    )
    .unwrap();
    assert_eq!(unknown, vec!["bogus".to_string()]);

    // Possible-values violations error like the serde surface.
    let err = load_toml(
        Diagnostics::option_defs(),
        "diagnostics-format = \"yaml\"\n",
    )
    .unwrap_err();
    assert!(
        err.contains("invalid value 'yaml'"),
        "possible violation: {err}"
    );
}

#[test]
fn env_interpreter_matches_generated_apply_env() {
    // Generated glue path.
    let mut generated = InvocationTokens::default();
    generated.apply_env(&|name| (name == "FLEX_HOME").then(|| "/home".to_string()));
    assert_eq!(generated.flexlib.as_deref(), Some("/home/frameworks"));

    // Interpreter path over the same rows.
    let mut buffer = ConfigBuffer::new();
    apply_env(InvocationTokens::option_defs(), &mut buffer, &|name| {
        (name == "FLEX_HOME").then(|| "/home".to_string())
    });
    assert_eq!(
        buffer.get("flexlib").map(|t| &t.value),
        Some(&Value::Str("/home/frameworks".to_string()))
    );
    assert_eq!(buffer.get("flexlib").map(|t| t.layer), Some(Layer::Env));
}

#[test]
fn merge_interpreter_matches_generated_merge_over() {
    // Generated path: upper scalar replaces when set.
    let mut generated = Diagnostics {
        diagnostics_format: Some("text".to_string()),
    };
    let upper = Diagnostics {
        diagnostics_format: Some("sarif".to_string()),
    };
    generated.merge_over(&upper);
    assert_eq!(generated.diagnostics_format.as_deref(), Some("sarif"));

    // Interpreter path over the same rows.
    let defs = Diagnostics::option_defs();
    let mut lower = ConfigBuffer::new();
    lower.set(&defs[0], Value::Str("text".to_string()), Layer::Default);
    let mut upper_buffer = ConfigBuffer::new();
    upper_buffer.set(&defs[0], Value::Str("sarif".to_string()), Layer::Toml);
    lower.apply_layer(&upper_buffer, defs);
    assert_eq!(
        lower.get("diagnostics_format").map(|t| &t.value),
        Some(&Value::Str("sarif".to_string()))
    );
    assert_eq!(
        lower.get("diagnostics_format").map(|t| t.layer),
        Some(Layer::Toml)
    );
}
