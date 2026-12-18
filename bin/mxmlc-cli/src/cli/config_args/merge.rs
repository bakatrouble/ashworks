//! Layered merge for [`super::mxmlc_args::MxmlcArgs`]: baked-in
//! defaults < `flex-config.xml` < TOML < env < CLI. defaults <
//! file < CLI is the existing `flex-config` order
//! (`FlexConfig::resolve`); file < TOML < CLI is the existing
//! `flex.toml` project order (`docs/workflow/toml-project.md`); env
//! sits between TOML and CLI (today only `FLEX_HOME` for `flexlib`).
//! Per-group merge/env methods are derive-generated; this module
//! composes them over the concrete `MxmlcArgs` groups (which is why
//! it lives beside the definitions in `mxmlc-cli`, not in the
//! generic runtime).

use flex_config::group::FlexConfigGroup;

use super::mxmlc_args::MxmlcArgs;

/// Layer `upper` over `base` in place, group by group (each group's
/// merge is derive-generated: lists concatenate/unions — except the
/// `locale` fields, which replace like Java plain layers, FLEX-163 —
/// scalars replace when set, bool flags OR; `file_specs` replaces
/// when the upper layer names any).
pub fn merge_over(base: &mut MxmlcArgs, upper: &MxmlcArgs) {
    base.invocation.merge_over(&upper.invocation);
    base.tokens.merge_over(&upper.tokens);
    base.output.merge_over(&upper.output);
    base.target_player.merge_over(&upper.target_player);
    base.output_extras.merge_over(&upper.output_extras);
    base.diagnostics.merge_over(&upper.diagnostics);
    base.diagnostics_extras
        .merge_over(&upper.diagnostics_extras);
    base.paths.merge_over(&upper.paths);
    base.compiler.merge_over(&upper.compiler);
    base.defaults.merge_over(&upper.defaults);
    base.swc_rsl.merge_over(&upper.swc_rsl);
    base.dotted.merge_over(&upper.dotted);
    base.optimizer.merge_over(&upper.optimizer);
    if !upper.file_specs.is_empty() {
        base.file_specs.clone_from(&upper.file_specs);
    }
}

/// The `flexlib` resolved software-wide: CLI over env
/// (`$FLEX_HOME/frameworks`) over TOML over `"."`. The CLI/env arms mirror
/// `flex_config::compat::resolve_flexlib` (the launcher passes
/// `+flexlib=$FLEX_HOME/frameworks`, so a raw `FLEX_HOME` gains the
/// `frameworks` segment while an explicit `--flexlib`/TOML value names
/// the frameworks directory itself).
#[must_use]
pub fn resolved_flexlib(cli: Option<&str>, toml: Option<&str>, env_home: Option<&str>) -> String {
    if cli.is_some() || env_home.is_some() {
        // Single owner for the CLI/env arms (env beats TOML, so the
        // TOML value is consulted only when both are absent).
        return flex_config::compat::resolve_flexlib(cli, env_home);
    }
    toml.map_or_else(|| ".".to_string(), ToString::to_string)
}

/// Apply the env layer on top of `args` (call after the TOML layer,
/// before merging the CLI layer): `$FLEX_HOME` sets the `flexlib`
/// field to `$FLEX_HOME/frameworks` (derive-generated
/// `apply_env` with the field's `env_suffix`), replacing any TOML
/// value. No other field reads the environment today (the only
/// env read in `mxmlc-cli` is `FLEX_HOME`; see
/// [`super::all_metadata`]).
pub fn apply_env(args: &mut MxmlcArgs, env_home: Option<&str>) {
    if let Some(home) = env_home {
        args.tokens
            .apply_env(&|name| (name == "FLEX_HOME").then(|| home.to_string()));
    }
}
