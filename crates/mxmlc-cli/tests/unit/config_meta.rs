//! Single-definition coherence: the metadata registry must name
//! exactly the fields the generated `Command` carries (no more, no
//! fewer), list flags must be exactly the `LIST_VARS` canonical set,
//! and only `flexlib` may claim an env fallback.

use std::collections::BTreeSet;

use mxmlc_cli::cli::config_args::all_metadata;
use mxmlc_cli::cli::config_args::mxmlc_args::MxmlcArgs;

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
    let longs: BTreeSet<String> = command
        .get_arguments()
        .filter_map(|arg| arg.get_long().map(ToString::to_string))
        .collect();
    for want in [
        "output",
        "target-player",
        "compiler.debug",
        "compiler.library-path",
        "compiler.source-path",
        "locale",
        "check",
        "diagnostics-format",
        "optimizer.optimize",
        "frames.frame",
    ] {
        assert!(
            longs.contains(want),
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
