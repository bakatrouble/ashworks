//! `flex doc`: the modern front end for the legacy `asdoc`
//! tool (and `aasdoc`, the AIR launcher variant) (FLEX-308).
//!
//! The legacy variable table is `flex_asdoc::args::AsdocArgs`
//! as surfaced by the legacy adapter's clap mirror
//! (`flex-sdk-cli` `asdoc/clap_args.rs`): the modern spellings
//! below are the same variable names in GNU form (prefix-less
//! primaries with the dotted canonicals as aliases, the
//! `--library-path` precedent from `flex build`). The parsed
//! args become the library's typed config directly — comma /
//! path-list expansion mirrors the legacy adapter's
//! conversion — and run `flex_asdoc::generate`, so selection,
//! extraction and every output byte are the library's own.
//!
//! Outcome rendering (start banner, error lines, help suffix,
//! exit codes) mirrors the legacy adapter's mapping of
//! `flex_asdoc::Outcome`; the two banner/suffix strings are
//! the reference texts (`ASDoc_en.properties`,
//! `compiler_en.properties`, as in the legacy adapter's help
//! module) restated here because the dependency-direction
//! rule (FLEX-306) forbids importing the legacy adapter.
//!
//! `--air` is `aasdoc`: it sets `configname=air` unless an
//! explicit `--configname` was given (the launcher's
//! `+configname=air` injection, last-set-wins there; an
//! explicit modern flag wins here).
//!
//! `--json` replaces stdout with one JSON document
//! (`outcome`, `output_dir`, `error`, `error_count`, `html`);
//! stderr diagnostics forward verbatim (the config-error
//! start banner is suppressed in json mode; the error line
//! rides in the document and on stderr).
//!
//! Unrepresented on the modern surface (listed explicitly):
//! arbitrary `+token` definitions (the special `flexlib` /
//! `configname` tokens have flags), the `-help` keyword search
//! and `-version` trigger (clap `--help`/`--version`), `-ds`/
//! `-dc`/`-dn`/`-sp`/`-el` short aliases as separate spellings
//! (present as visible aliases), and space-separated boolean
//! values (use `--flag=false`).

use std::process::ExitCode;

use flex_asdoc::args::AsdocArgs;

pub mod args;

pub use args::DocArgs;

use args::library_config;

/// `ASDoc.StartMessage` (`ASDoc_en.properties:21`), as in the
/// legacy adapter's help module.
const START_MESSAGE: &str = "Apache Flex ASDoc \nVersion 4.16.1 build 20171115\nCopyright 2017 The Apache Software Foundation.\n\n";

/// `compiler.CommandLineHelp` suffix (`compiler_en.properties:22`).
const HELP_SUFFIX: &str = "\nUse 'asdoc -help' for information about using the command line.\n";

/// Render one library outcome in the legacy adapter's shapes
/// (text mode) or as one JSON document (json mode; the caller
/// passes a sink for the pipeline's stdout in json mode).
fn render(
    outcome: &flex_asdoc::Outcome,
    config: &AsdocArgs,
    json: bool,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let output_dir = config.output_dir().to_string();
    let document = |kind: &str, error: Option<String>, count: Option<usize>| {
        serde_json::json!({
            "tool": "doc",
            "success": matches!(outcome, flex_asdoc::Outcome::Success),
            "outcome": kind,
            "output_dir": output_dir,
            "error": error,
            "error_count": count,
            "html": !config.skip_xsl,
        })
    };
    match outcome {
        flex_asdoc::Outcome::Success => {
            if json {
                super::kit_bridge::write_json_stdout(stdout, &document("success", None, None));
            }
            ExitCode::SUCCESS
        }
        flex_asdoc::Outcome::ConfigError(line) => {
            if json {
                super::kit_bridge::write_json_stdout(
                    stdout,
                    &document("config-error", Some(line.clone()), None),
                );
                let _ = writeln!(stderr, "{line}");
                let _ = write!(stderr, "{HELP_SUFFIX}");
            } else {
                let _ = write!(stdout, "{START_MESSAGE}");
                let _ = writeln!(stderr, "{line}");
                let _ = write!(stderr, "{HELP_SUFFIX}");
            }
            ExitCode::from(1)
        }
        flex_asdoc::Outcome::LoadError(message) => {
            if json {
                super::kit_bridge::write_json_stdout(
                    stdout,
                    &document("load-error", Some(message.clone()), None),
                );
            }
            let _ = writeln!(stderr, "Error: {message}");
            let _ = writeln!(stderr);
            ExitCode::from(1)
        }
        flex_asdoc::Outcome::CompileError(line) => {
            if json {
                super::kit_bridge::write_json_stdout(
                    stdout,
                    &document("compile-error", Some(line.clone()), None),
                );
            }
            let _ = writeln!(stderr, "{line}");
            let _ = writeln!(stderr);
            ExitCode::from(1)
        }
        flex_asdoc::Outcome::Aborted(count) => {
            if json {
                super::kit_bridge::write_json_stdout(
                    stdout,
                    &document("aborted", None, Some(*count)),
                );
            }
            ExitCode::from(u8::try_from(*count).unwrap_or(u8::MAX))
        }
        flex_asdoc::Outcome::OutputError { error, warnings } => {
            if json {
                super::kit_bridge::write_json_stdout(
                    stdout,
                    &document("output-error", Some(error.clone()), None),
                );
            }
            let _ = writeln!(stderr, "Error: {error}");
            for warning in warnings {
                let _ = writeln!(stderr, "Warning: {warning}");
                let _ = writeln!(stderr);
            }
            ExitCode::from(1)
        }
    }
}

/// Run `flex doc` through the `flex-asdoc` library.
pub(crate) fn run(
    args: &DocArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let config = library_config(args);
    if args.json {
        // Pipeline progress goes to a sink; stdout carries only
        // the JSON document, stderr renders as in text mode.
        let mut sink = String::new();
        let outcome = flex_asdoc::generate(&config, &[], &mut sink, stderr);
        return render(&outcome, &config, true, stdout, stderr);
    }
    let outcome = flex_asdoc::generate(&config, &[], stdout, stderr);
    render(&outcome, &config, false, stdout, stderr)
}
