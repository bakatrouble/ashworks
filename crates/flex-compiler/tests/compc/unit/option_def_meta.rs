// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-310 phase 0/1: derive-emitted `OptionDef` rows for the
//! compc phase-1 groups (`Toggles`, `Invocation`) agree with
//! `FieldMeta`, and the TOML interpreter over those rows matches
//! the generated serde surface.

use flex_compiler::compc::config_args::invocation::Invocation;
use flex_compiler::compc::config_args::toggles::Toggles;
use flex_config::group::FlexConfigGroup;
use flex_config::option_def::{Arity, Merge, ValueKind};
use flex_config::option_loader::{Value, load_toml};

fn assert_meta_agrees<G: FlexConfigGroup>(group: &str) {
    let metas = G::field_meta();
    let defs = G::option_defs();
    assert_eq!(defs.len(), metas.len(), "{group}: row count");
    for (def, meta) in defs.iter().zip(metas.iter()) {
        assert_eq!(def.id, meta.id, "{group} id");
        assert_eq!(def.canonical, meta.canonical, "{} canonical", def.id);
        assert_eq!(def.toml, meta.toml, "{} toml", def.id);
        assert_eq!(def.env, meta.env, "{} env", def.id);
        assert_eq!(def.list, meta.list, "{} list", def.id);
        assert_eq!(def.skip, meta.skip, "{} skip", def.id);
        assert_eq!(def.group, group, "{} group", def.id);
    }
}

#[test]
fn compc_toggles_and_invocation_option_defs_agree() {
    assert_meta_agrees::<Toggles>("Toggles");
    assert_meta_agrees::<Invocation>("Invocation");

    let toggles = Toggles::option_defs();
    let by_id = |id: &str| toggles.iter().find(|d| d.id == id).expect("def present");

    let jobs = by_id("jobs");
    assert_eq!(jobs.kind, ValueKind::OptionalAutoString);
    assert_eq!(jobs.arity, Arity::OptionalEquals);
    assert_eq!(jobs.default_missing, Some("auto"));
    assert_eq!(jobs.short, Some('j'));
    assert!(!jobs.repeatable());

    let strict = by_id("strict");
    assert_eq!(strict.kind, ValueKind::OptionalString);
    assert_eq!(strict.arity, Arity::OptionalSpace);

    let debug = by_id("debug");
    assert_eq!(debug.kind, ValueKind::TriBool);
    assert_eq!(debug.arity, Arity::OptionalEquals);
    assert_eq!(debug.compat, "debug");
    assert_eq!(debug.canonical, "debug");
    assert_eq!(debug.aliases, &["compiler.debug"]);
    assert_eq!(debug.merge, Merge::ReplaceScalar);
}

#[test]
fn compc_invocation_option_def_shapes() {
    let invocation = Invocation::option_defs();
    let load_config = invocation
        .iter()
        .find(|d| d.id == "load_config")
        .expect("def present");
    assert_eq!(load_config.kind, ValueKind::ListString);
    assert_eq!(load_config.arity, Arity::OptionalSpace);
    assert_eq!(load_config.merge, Merge::ConcatList);
    assert!(load_config.repeatable());

    let version = invocation
        .iter()
        .find(|d| d.id == "version")
        .expect("def present");
    assert_eq!(version.kind, ValueKind::TriBool);
}

#[test]
#[allow(clippy::unwrap_used, reason = "test fixtures are tiny and local")]
fn toml_interpreter_matches_serde_for_compc_groups() {
    let toggles = Toggles {
        compute_digest: Some(true),
        jobs: Some("auto".to_string()),
        strict: Some("true".to_string()),
        ..Default::default()
    };
    let text = toml::to_string(&toggles).unwrap();
    let (buffer, unknown) = load_toml(Toggles::option_defs(), &text).unwrap();
    assert!(unknown.is_empty(), "unknown keys: {unknown:?}");
    assert_eq!(
        buffer.get("compute_digest").map(|t| &t.value),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        buffer.get("jobs").map(|t| &t.value),
        Some(&Value::Str("auto".to_string()))
    );
    assert_eq!(
        buffer.get("strict").map(|t| &t.value),
        Some(&Value::Str("true".to_string()))
    );
    // Absent fields stay absent (serde defaults to None fields,
    // which serialize away; the interpreter sees no key).
    assert!(!buffer.is_present("debug"));
}
