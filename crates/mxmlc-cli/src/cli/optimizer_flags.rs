//! Stage 4 explicit ABC-optimizer opt-in flags (`-optimizer.*`).
//!
//! These are deliberately separate from the historic
//! `-optimize`/`-compiler.optimize` flag: that flag's *resolved*
//! value defaults to `true` (flex-config ships it on) and already
//! gates the PostLink merge shape, the Encoder peephole and the
//! `go_to_file` heuristic. Tying the ABC passes to the resolved
//! value would change default compiler output. Instead, an ABC
//! pass run requires an *explicit* request:
//!
//! - `-optimizer.optimize=true` (the new explicit switch), or
//! - `-optimizer.passes=<names>` (selecting passes implies the run),
//! - or an explicit CLI `-optimize=true` / `-compiler.optimize=true`
//!   (present on the command line, `Some(true)` — the Java meaning
//!   of the flag), with all passes selected.
//!
//! `-optimizer.optimize=false` is an explicit ABC-pass veto: combined
//! with `-optimizer.passes=…` it is a configuration error (the
//! selection would otherwise be silently ignored). Unknown pass
//! names are likewise a bounded configuration error. See
//! `docs/workflow/optimizer-stage4.md`.
//!
//! Stage 5 adds `tree-shaking` to the selectable names. Stage 5b
//! plumbs SWF reachability roots through the link layer
//! (`movie::optroots`): the document class plus the emitted
//! `SymbolClass`/`ExportAssets` bindings are passed to the
//! optimizer only when the whole movie is provably a closed
//! world (single merged ABC unit, no loader/RSL/registration/
//! extra-frame shapes); otherwise the pass is skipped with a
//! recorded not-closed reason and a stderr warning, and ABC
//! bytes stay unchanged. The pass is never part of the `ALL`
//! selection `-optimizer.optimize=true` implies. See
//! `docs/workflow/optimizer-stage5.md` and
//! `docs/workflow/optimizer-stage5b.md`.

use clap::Parser;

use abc::{OptimizeConfig, PassSelection};

use super::args::Args;

/// Explicit ABC-optimizer flags (stage 4; see module doc).
#[derive(Debug, Default, Parser)]
pub(crate) struct OptimizerFlags {
    /// Run the stage 3+ ABC passes on the merged PostLink ABCs
    /// (explicit opt-in; default off). Java has no such flag — the
    /// historic `-compiler.optimize` only implies it when passed
    /// explicitly on the command line.
    #[arg(
        long = "optimizer.optimize",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) optimizer_optimize: Option<bool>,

    /// Passes to run, comma-separated stable names
    /// (`nop-removal`, `jump-simplification`, `dead-code`,
    /// `tree-shaking`); repeatable. Naming passes implies
    /// `-optimizer.optimize`. `tree-shaking` runs only under the
    /// SWF roots the link layer proves closed (stage 5b); for
    /// open/multi-unit movies it reports a skip reason and
    /// leaves bytes unchanged.
    #[arg(long = "optimizer.passes", value_name = "pass,...")]
    pub(crate) optimizer_passes: Vec<String>,
}

/// Comma-split, trimmed pass names from every `-optimizer.passes`.
fn pass_names(flags: &OptimizerFlags) -> Vec<String> {
    flags
        .optimizer_passes
        .iter()
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(ToString::to_string)
        .collect()
}

/// Resolve the explicit ABC-optimizer request from the parsed CLI.
///
/// `Ok(None)` = not requested (optimizer off, byte-identical
/// default). `Ok(Some(config))` = run `config` on the merged ABCs.
/// `Err(message)` = configuration error (unknown pass, empty
/// selection, or the `optimizer.optimize=false` + passes conflict);
/// the caller renders it like other command-line config errors.
pub(crate) fn abc_optimizer_config(args: &Args) -> Result<Option<OptimizeConfig>, String> {
    let flags = &args.optimizer;
    let names = pass_names(flags);
    let passes_present = !flags.optimizer_passes.is_empty();
    if flags.optimizer_optimize == Some(false) && passes_present {
        return Err("configuration variable 'optimizer.passes' conflicts with \
             'optimizer.optimize=false' (passes would be ignored)"
            .to_string());
    }
    if passes_present && names.is_empty() {
        return Err("configuration variable 'optimizer.passes' names no passes \
             (known: nop-removal, jump-simplification, dead-code, tree-shaking)"
            .to_string());
    }
    let selection = |names: &[String]| -> Result<PassSelection, String> {
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        PassSelection::from_names(&refs)
            .map_err(|error| format!("configuration variable 'optimizer.passes': {error}"))
    };
    match flags.optimizer_optimize {
        Some(true) => Ok(Some(OptimizeConfig::with_passes(if names.is_empty() {
            PassSelection::ALL
        } else {
            selection(&names)?
        }))),
        Some(false) => Ok(None),
        None if passes_present => Ok(Some(OptimizeConfig::with_passes(selection(&names)?))),
        None => {
            // Historic explicit request only: a `-optimize=true`
            // present on the command line (never the resolved
            // config default, which is also true).
            let historic = args.optimize.or(args.swc.dotted.compiler_optimize);
            match historic {
                Some(true) => Ok(Some(OptimizeConfig::new(true))),
                _ => Ok(None),
            }
        }
    }
}

/// One stderr warning line for a requested-but-unavailable run, or
/// `None` when the report needs no driver-level warning (not
/// requested, ran clean). Successful/unchanged runs stay silent so
/// stdout/stderr of an explicit `-optimize=true` compile are
/// unchanged apart from the ABC bytes themselves.
pub(crate) fn unavailable_warning(report: &abc::OptimizeReport) -> Option<String> {
    if report.outcome != abc::OptimizeOutcome::Unavailable
        && !report.skipped.iter().any(|skip| {
            matches!(
                skip,
                abc::OptimizeSkip::PassSkipped { pass, .. } if *pass == "tree-shaking"
            )
        })
    {
        return None;
    }
    let reason = report
        .skipped
        .iter()
        .find(|skip| {
            matches!(skip, abc::OptimizeSkip::PassSkipped { pass, .. } if *pass == "tree-shaking")
        })
        .or_else(|| report.skipped.first())
        .map_or_else(|| "no reason recorded".to_string(), ToString::to_string);
    Some(format!(
        "ABC optimization requested but unavailable: {reason}; \
         emitting unoptimized ABC"
    ))
}
