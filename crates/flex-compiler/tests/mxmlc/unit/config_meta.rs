//! Single-definition coherence: the metadata registry must name
//! exactly the fields the generated `Command` carries (no more, no
//! fewer), list flags must be exactly the `LIST_VARS` canonical set,
//! and only `flexlib` may claim an env fallback.

use std::collections::BTreeSet;

use flex_compiler::mxmlc::cli::config_args::all_metadata;
use flex_compiler::mxmlc::cli::config_args::all_option_defs;
use flex_compiler::mxmlc::cli::config_args::mxmlc_args::MxmlcArgs;
use flex_config::option_def::{Arity, Merge, ValueKind};

#[test]
fn metadata_ids_equal_command_arg_ids() {
    let metadata = all_metadata();
    let command = MxmlcArgs::compat_command();
    let arg_ids: BTreeSet<String> = command
        .get_arguments()
        .map(|arg| arg.get_id().to_string())
        .collect();
    // The top-level `file-spec` positional belongs to `MxmlcArgs`,
    // not a config group, so it has a clap arg but no metadata row.
    let mut arg_ids = arg_ids;
    arg_ids.remove("file_specs");
    // Skipped invocation-state fields carry metadata but no clap arg.
    let meta_ids: BTreeSet<String> = metadata
        .iter()
        .filter(|e| !e.skip)
        .map(|e| e.id.to_string())
        .collect();
    assert_eq!(arg_ids, meta_ids, "metadata/command field drift");
    // No duplicate registrations (skip fields included).
    let all_ids: BTreeSet<String> = metadata.iter().map(|e| e.id.to_string()).collect();
    assert_eq!(metadata.len(), all_ids.len());
}

// FLEX-310 phase 0: derive-emitted OptionDef rows must agree
// with FieldMeta on every shared fact, in the same order.
#[test]
fn option_defs_agree_with_all_metadata() {
    let metadata = all_metadata();
    let defs = all_option_defs();
    assert_eq!(defs.len(), metadata.len(), "option-def row count");
    for (def, meta) in defs.iter().zip(metadata.iter()) {
        assert_eq!(def.id, meta.id, "id");
        assert_eq!(def.canonical, meta.canonical, "canonical for {}", def.id);
        assert_eq!(def.toml, meta.toml, "toml for {}", def.id);
        assert_eq!(def.env, meta.env, "env for {}", def.id);
        assert_eq!(def.list, meta.list, "list for {}", def.id);
        assert_eq!(def.skip, meta.skip, "skip for {}", def.id);
    }
    spot_check_option_def_shapes(&defs);
}

fn spot_check_option_def_shapes(defs: &[flex_config::option_def::OptionDef]) {
    spot_check_scalar_shapes(defs);
    spot_check_list_shapes(defs);
}

fn spot_check_scalar_shapes(defs: &[flex_config::option_def::OptionDef]) {
    let by_id = |id: &str| defs.iter().find(|d| d.id == id).expect("def present");
    let jobs = by_id("jobs");
    assert_eq!(jobs.kind, ValueKind::OptionalAutoString);
    assert_eq!(jobs.arity, Arity::OptionalEquals);
    assert_eq!(jobs.default_missing, Some("auto"));
    assert_eq!(jobs.short, Some('j'));
    let version = by_id("version");
    assert_eq!(version.kind, ValueKind::FlagBool);
    assert_eq!(version.merge, Merge::OrBool);
    let append = by_id("load_config_append");
    assert!(append.skip);
    assert_eq!(append.kind, ValueKind::FlagBool);
}

fn spot_check_list_shapes(defs: &[flex_config::option_def::OptionDef]) {
    let by_id = |id: &str| defs.iter().find(|d| d.id == id).expect("def present");
    let locale = by_id("locale");
    assert_eq!(locale.kind, ValueKind::ListString);
    assert_eq!(locale.merge, Merge::ReplaceListWhenNonEmpty);
    assert!(locale.list);
    let default_size = by_id("default_size");
    assert_eq!(default_size.kind, ValueKind::PairString);
    assert_eq!(default_size.arity, Arity::OneToTwo);
    assert_eq!(default_size.value_names, &["width", "height"]);
    let help = by_id("help");
    assert_eq!(help.kind, ValueKind::ListString);
    assert_eq!(help.arity, Arity::ZeroOrMore);
}

#[test]
fn list_flags_are_exactly_the_list_vars() {
    let canonicals: BTreeSet<&str> = flex_config::normalize::LIST_VARS
        .iter()
        .map(|(_, canonical)| *canonical)
        .collect();
    for entry in &all_metadata() {
        if entry.list {
            assert!(
                canonicals.contains(entry.canonical),
                "{} marked list but {} not in LIST_VARS",
                entry.id,
                entry.canonical
            );
        }
    }
    // Every LIST_VARS canonical has at least one metadata entry.
    let metadata = all_metadata();
    for canonical in &canonicals {
        assert!(
            metadata.iter().any(|e| e.canonical == *canonical),
            "LIST_VARS canonical {canonical} has no metadata entry"
        );
    }
}

#[test]
fn only_flexlib_claims_env() {
    let metadata = all_metadata();
    let with_env: Vec<&str> = metadata
        .iter()
        .filter(|e| e.env.is_some())
        .map(|e| e.id)
        .collect();
    assert_eq!(with_env, vec!["flexlib"]);
    assert_eq!(
        metadata.iter().find(|e| e.id == "flexlib").unwrap().env,
        Some("FLEX_HOME")
    );
}

#[test]
fn compat_command_carries_java_spellings() {
    let command = MxmlcArgs::compat_command();
    // Collapsed pairs (FLEX-161) carry one spelling as the long and
    // the leaf as a clap alias; accept either surface.
    let mut spellings: BTreeSet<String> = BTreeSet::new();
    for arg in command.get_arguments() {
        if let Some(long) = arg.get_long() {
            spellings.insert(long.to_string());
        }
        if let Some(aliases) = arg.get_aliases() {
            spellings.extend(aliases.into_iter().map(ToString::to_string));
        }
    }
    for want in [
        "output",
        "target-player",
        "compiler.debug",
        "debug",
        "compiler.library-path",
        "library-path",
        "compiler.source-path",
        "source-path",
        "compiler.locale",
        "locale",
        "check",
        "diagnostics-format",
        "optimizer.optimize",
        "frames.frame",
    ] {
        assert!(
            spellings.contains(want),
            "missing --{want} in generated command"
        );
    }
    // `-o` short survives on the output arg.
    let output = command
        .get_arguments()
        .find(|arg| arg.get_id() == "output")
        .expect("output arg");
    assert_eq!(output.get_short(), Some('o'));
}
