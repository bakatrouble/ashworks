//! Tool-name dispatch: the thin `[[bin]]` mains call
//! [`run_named`] with their historical binary name and forward
//! real stdio; each arm delegates to the owning tool module's
//! own `run` entry, preserving argv and exit-code semantics
//! exactly (including the `i32`-returning tools, whose codes
//! map through the same `u8` conversion their old mains used).

use std::process::ExitCode;

/// All binary names served by this crate (the historical
/// `bin/<tool>-cli` outputs, preserved verbatim).
pub const TOOL_NAMES: &[&str] = &[
    "acompc-cli",
    "amxmlc-cli",
    "asc",
    "asdoc",
    "asformat",
    "aslint",
    "compc-cli",
    "copylocale",
    "digest",
    "fdb",
    "flex",
    "fontswf",
    "mxmlc-cli",
    "swcdepends",
];

/// Adapter letting an `std::io::Write`-taking tool (the
/// formatter/linter CLIs) write through a `fmt::Write` stream.
/// Bytes buffer until `flush` (UTF-8 sequences are never split
/// across writes) and any remainder flushes on drop.
struct FmtWriter<'a> {
    inner: &'a mut dyn std::fmt::Write,
    buf: Vec<u8>,
}

impl FmtWriter<'_> {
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

fn code_of(code: i32) -> ExitCode {
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}

/// Run the tool named `name` (a historical binary name such as
/// `mxmlc-cli` or `digest`) over `args` (without argv[0]),
/// writing to the given streams. Unknown names print the tool
/// list to `err` and exit 2.
pub fn run_named(
    name: &str,
    args: &[String],
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> ExitCode {
    match name {
        "asc" => code_of(crate::asc::run(args, out, err)),
        "asdoc" => crate::asdoc::run(args, out, err),
        "asformat" => crate::asformat::cli::run(
            args,
            &mut FmtWriter {
                inner: &mut *out,
                buf: Vec::new(),
            },
            &mut FmtWriter {
                inner: &mut *err,
                buf: Vec::new(),
            },
        ),
        "aslint" => crate::asformat::lint_cli::run(
            args,
            &mut FmtWriter {
                inner: &mut *out,
                buf: Vec::new(),
            },
            &mut FmtWriter {
                inner: &mut *err,
                buf: Vec::new(),
            },
        ),
        "acompc-cli" => crate::compc::run_air(args, out, err),
        "amxmlc-cli" => crate::mxmlc::cli::run_air(args, out, err),
        "compc-cli" => crate::compc::run(args, out, err),
        "copylocale" => code_of(crate::copylocale::run(args, out, err)),
        "digest" => code_of(crate::digest::run(args, out, err)),
        "fdb" => {
            let stdin = std::io::stdin();
            let locked = stdin.lock();
            let mut lines = std::io::BufRead::lines(locked).map_while(Result::ok);
            crate::fdb::run(args, &mut lines, out, err)
        }
        "flex" => crate::flex::run(args, out, err),
        "fontswf" => code_of(crate::fontswf::run(args, out, err)),
        "mxmlc-cli" => crate::mxmlc::cli::run(args, out, err),
        "swcdepends" => code_of(crate::swcdepends::run(args, out, err)),
        _ => {
            let _ = writeln!(err, "unknown flex-sdk tool '{name}'");
            let _ = writeln!(err, "available tools: {}", TOOL_NAMES.join(", "));
            ExitCode::from(2)
        }
    }
}
