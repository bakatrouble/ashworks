//! `flex locale`: the modern front end for the legacy
//! `copylocale` tool (FLEX-308).
//!
//! The legacy tool has no configuration buffer and no options:
//! exactly two positional arguments (`src_locale`, `dst_locale`)
//! plus the SDK home read from the `application.home` system
//! property, else `$FLEX_HOME`. The modern surface keeps the
//! two positionals and adds `--flexlib`, which sets the
//! invocation's `FLEX_HOME` view (the same frameworks directory
//! the other subcommands name with `--flexlib`; the system
//! property still wins inside the library, as on the legacy
//! binary where `-Dapplication.home` outranks the launcher's
//! `$FLEX_HOME` injection).
//!
//! The run delegates to the `flex-copylocale` library with the
//! in-process bundle compile wired to `flex-compiler`'s `compc`
//! pipeline exactly as the legacy adapter wires it (its result
//! is dropped by the reference tool; see
//! `flex_copylocale::compile`), so copy logs, compile
//! diagnostics and exit codes (0 on every handled path, 1 only
//! on the reference's uncaught-NPE shapes) are the legacy
//! tool's own.
//!
//! Unrepresented on the modern surface (listed explicitly):
//! the wrong-arity fallback (`Usage: copylocale …` printed to
//! stdout with exit 0 — clap requires both positionals and
//! exits 2 instead), and `-Dapplication.home` JVM properties
//! (modeled by `--flexlib` / `$FLEX_HOME`).

use std::io::Write as _;
use std::process::ExitCode;

use clap::Args as ClapArgs;

use super::kit_bridge::FmtWriter;
use super::kit_bridge::IoFmt;

/// `flex locale` arguments.
#[derive(Debug, ClapArgs)]
pub struct LocaleArgs {
    /// Source locale to copy from (e.g. `en_US`).
    #[arg(value_name = "SRC-LOCALE", required = true)]
    pub src_locale: String,

    /// Destination locale to copy to (e.g. `de_DE`).
    #[arg(value_name = "DST-LOCALE", required = true)]
    pub dst_locale: String,

    /// Flex SDK home (its `frameworks/` tree supplies the
    /// locale bundles); sets the invocation's `FLEX_HOME`.
    /// Falls back to `$FLEX_HOME` when absent.
    #[arg(long = "flexlib", value_name = "path")]
    pub flexlib: Option<String>,

    /// Diagnostics render format (modern `flex` surface,
    /// FLEX-325; consumed by this front end, never forwarded
    /// to the library argv).
    #[arg(long = "diagnostics-format", value_name = "format", value_parser = ["pretty", "short", "json", "text"])]
    pub diagnostics_format: Option<String>,
}

/// Run `flex locale`: delegate to the `flex-copylocale`
/// library with `compc` as its bundle compiler.
pub(crate) fn run(
    args: &LocaleArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: super::diag_render::ModernDiag,
) -> ExitCode {
    let mut out = FmtWriter::new(stdout);
    let mut err = FmtWriter::new(stderr);
    let os_args: Vec<std::ffi::OsString> = vec![
        std::ffi::OsString::from(&args.src_locale),
        std::ffi::OsString::from(&args.dst_locale),
    ];
    let env = match &args.flexlib {
        Some(flexlib) => flex_cli_kit::Env::default().with_var("FLEX_HOME", flexlib.clone()),
        None => flex_cli_kit::Env::default(),
    };
    let mut inv = flex_cli_kit::Invocation::with_env(os_args, &mut out, &mut err, env);
    let (format, color) = diag.kit();
    inv.set_report_format(format, color);
    let mut compc =
        |cargs: &[String], cout: &mut dyn std::io::Write, cerr: &mut dyn std::io::Write| {
            // `CopyLocale.compileSWC` drops the compc result
            // (errors are only logged), exactly as the legacy
            // adapter does.
            let _ = flex_compiler::compc::run(cargs, &mut IoFmt(cout), &mut IoFmt(cerr));
        };
    let code = flex_copylocale::run(&mut inv, &mut compc);
    let _ = out.flush();
    let _ = err.flush();
    code.into()
}
