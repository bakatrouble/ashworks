//! Tool-name dispatch: the thin `[[bin]]` mains call
//! [`run_named`] with their historical binary name and forward
//! real stdio; each arm delegates to the owning tool module's
//! own `run` entry, preserving argv and exit-code semantics
//! exactly (including the `i32`-returning tools, whose codes
//! map through the same `u8` conversion their old mains used).

use std::process::ExitCode;

/// All binary names served by this crate (the historical
/// `bin/<tool>-cli` outputs, preserved verbatim).
pub const TOOL_NAMES: &[&str] = &["asc", "copylocale", "digest", "fontswf", "swcdepends"];

/// Adapter letting an `std::io::Write`-taking tool (the
/// formatter/linter CLIs) write through a `fmt::Write` stream.
struct FmtWriter<'a>(&'a mut dyn std::fmt::Write);

impl std::io::Write for FmtWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let text = String::from_utf8_lossy(buf);
        self.0
            .write_str(&text)
            .map_err(|_| std::io::Error::other("fmt::Write failed"))?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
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
        "copylocale" => code_of(crate::copylocale::run(args, out, err)),
        "digest" => code_of(crate::digest::run(args, out, err)),
        "fontswf" => code_of(crate::fontswf::run(args, out, err)),
        "swcdepends" => code_of(crate::swcdepends::run(args, out, err)),
        _ => {
            let _ = writeln!(err, "unknown flex-sdk tool '{name}'");
            let _ = writeln!(err, "available tools: {}", TOOL_NAMES.join(", "));
            ExitCode::from(2)
        }
    }
}
