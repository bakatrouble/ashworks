//! Single-definition coherence: the metadata registry must name
//! exactly the fields the generated `Command` carries (no more, no
//! fewer), list flags must be exactly the `LIST_VARS` canonical set,
//! and only `flexlib` may claim an env fallback.

use std::collections::BTreeSet;

use flex_sdk_cli::mxmlc::cli::config_args::all_metadata;
use flex_sdk_cli::mxmlc::cli::config_args::mxmlc_args::MxmlcArgs;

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
