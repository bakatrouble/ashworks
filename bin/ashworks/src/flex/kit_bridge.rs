//! Bridges between the `flex::run` surface (legacy
//! `fmt::Write` streams in, `std::process::ExitCode` out) and
//! the `flex-cli-kit` tool contract (`Invocation` over
//! `io::Write` streams in, kit `ExitCode` out) that the small
//! legacy tools' libraries implement (`flex-digest`,
//! `flex-fontswf`, `flex-swc-deps`, `flex-copylocale`,
//! `flex-asc`'s whole-job runner).
//!
//! [`FmtWriter`] is the adapter the pre-extraction
//! `ashworks-compat` dispatch used for the `io::Write` tools:
//! bytes buffer until `flush`, UTF-8 sequences are never split
//! across writes, any remainder flushes on drop. [`IoFmt`] is
//! the reverse bridge (a kit `io::Write` stream seen as
//! `fmt::Write`) for callback seams like copylocale's in-process
//! `compc` runner.
//!
//! [`run_kit`] streams a kit tool directly onto the caller's
//! writers; [`capture_kit`] runs one into memory (the `--json`
//! modes, where stdout is replaced by a JSON document while
//! stderr diagnostics are forwarded verbatim).

use std::io::Write as _;
use std::process::ExitCode;

/// Adapter letting an `io::Write`-taking library runner write
/// through the `fmt::Write` streams `flex::run` owns.
pub(crate) struct FmtWriter<'a> {
    inner: &'a mut dyn std::fmt::Write,
    buf: Vec<u8>,
}

impl<'a> FmtWriter<'a> {
    pub(crate) fn new(inner: &'a mut dyn std::fmt::Write) -> Self {
        Self {
            inner,
            buf: Vec::new(),
        }
    }

    fn emit(&mut self) -> std::io::Result<()> {
        let text = String::from_utf8_lossy(&self.buf).into_owned();
        self.buf.clear();
        self.inner
            .write_str(&text)
            .map_err(|_| std::io::Error::other("fmt::Write failed"))
    }
}

impl std::io::Write for FmtWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.emit()
    }
}

impl Drop for FmtWriter<'_> {
    fn drop(&mut self) {
        let _ = self.emit();
    }
}

/// Adapter letting a `fmt::Write` callback (the legacy pipeline
/// signature) write to a kit `io::Write` stream.
pub(crate) struct IoFmt<'a>(pub(crate) &'a mut dyn std::io::Write);

impl std::fmt::Write for IoFmt<'_> {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        self.0
            .write_all(text.as_bytes())
            .map_err(|_| std::fmt::Error)
    }
}

/// One kit tool entry point (the library `run` functions).
pub(crate) type KitTool = fn(&mut flex_cli_kit::Invocation<'_>) -> flex_cli_kit::ExitCode;

/// Run a kit tool over `argv` (without argv[0]) directly onto
/// the caller's streams; the kit exit code maps to the process
/// code verbatim. `diag` sets the invocation's diagnostics
/// format (the modern `ashworks` resolution; legacy standalone
/// binaries never route here and keep `JavaText`).
pub(crate) fn run_kit(
    tool: KitTool,
    argv: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: crate::flex::diag_render::ModernDiag,
) -> ExitCode {
    let mut out = FmtWriter::new(stdout);
    let mut err = FmtWriter::new(stderr);
    let os_args: Vec<std::ffi::OsString> = argv.iter().map(std::ffi::OsString::from).collect();
    let mut inv = flex_cli_kit::Invocation::new(os_args, &mut out, &mut err);
    let (format, color) = diag.kit();
    inv.set_report_format(format, color);
    let code = tool(&mut inv);
    let _ = out.flush();
    let _ = err.flush();
    code.into()
}

/// Run a kit tool over `argv` into memory; returns
/// `(exit_code, stdout, stderr)` as lossy text.
pub(crate) fn capture_kit(
    tool: KitTool,
    argv: &[String],
    diag: crate::flex::diag_render::ModernDiag,
) -> (u8, String, String) {
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let os_args: Vec<std::ffi::OsString> = argv.iter().map(std::ffi::OsString::from).collect();
    let mut inv = flex_cli_kit::Invocation::new(os_args, &mut out, &mut err);
    let (format, color) = diag.kit();
    inv.set_report_format(format, color);
    let code = tool(&mut inv).as_u8();
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

/// Interner-stats hook the former standalone `digest` /
/// `fontswf` / `swcdepends` / `asformat` / `aslint` binaries
/// applied after every run: with `FLEX_IDS_STATS` set, print
/// the process-wide `flex-ids` interner footprint to `err`.
/// Unset (the norm), it prints nothing.
pub(crate) fn report_ids_stats(err: &mut dyn std::fmt::Write) {
    if std::env::var_os("FLEX_IDS_STATS").is_some() {
        let _ = writeln!(
            err,
            "flex-ids stats: distinct_symbols={} arena_bytes={}",
            flex_ids::symbol::distinct_count(),
            flex_ids::symbol::arena_bytes()
        );
    }
}

/// Write one compact JSON document (plus trailing newline) to
/// stdout — the `--json` modes' replacement for the tool's own
/// stdout text (stderr diagnostics are forwarded separately,
/// verbatim, by the caller).
pub(crate) fn write_json_stdout(stdout: &mut dyn std::fmt::Write, value: &serde_json::Value) {
    let _ = writeln!(stdout, "{value}");
}

/// The lossless capture envelope for `--json` modes whose tool
/// output has no structured record shape of its own: the
/// captured stdout/stderr ride along verbatim as JSON strings.
pub(crate) fn envelope(tool: &str, code: u8, stdout: &str, stderr: &str) -> serde_json::Value {
    serde_json::json!({
        "tool": tool,
        "success": code == 0,
        "exit_code": code,
        "stdout": stdout,
        "stderr": stderr,
    })
}
