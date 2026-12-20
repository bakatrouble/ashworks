//! Tool-name dispatch for the `ashworks-compat` multicall
//! binary (FLEX-347): the single thin `[[bin]]` main calls
//! [`run_multicall`], which picks the tool by invoked program
//! name (argv[0] file stem, `.exe` stripped) or by an explicit
//! first argument, and forwards the remaining argv exactly.
//! Each arm delegates to the owning tool module's own `run`
//! entry, preserving argv and exit-code semantics exactly.
//!
//! Only legacy-compatible Apache Flex SDK tools are served
//! here. `asformat`/`aslint` are not Apache SDK tools; since
//! FLEX-301 they are thin mains in the modern `flex-fmt-cli`
//! crate over the `flex-format`/`flex-lint` libraries (see
//! `docs/workflow/arch-review-cli.md` section 3.7). Since
//! FLEX-302 `digest`/`fontswf`/`swcdepends` are thin mains in
//! `flex-small-cli` over library crates on the
//! `flex-cli-kit` contract; none of them route through this
//! dispatch.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flex_cli_kit::Invocation;

/// The multicall binary's Cargo name (the single constant to
/// rename under FLEX-345 if the provisional name changes).
pub const MULTICALL_NAME: &str = "ashworks-compat";

/// Classic tool names served by the multicall binary, in
/// link-name spelling.
pub const TOOL_NAMES: &[&str] = &[
    "acompc",
    "amxmlc",
    "asc",
    "asdoc",
    "compc",
    "copylocale",
    "fdb",
    "mxmlc",
];

/// Write the multicall usage listing (unknown-invocation and
/// `--help` forms) to `w`.
fn write_usage(w: &mut dyn std::fmt::Write) {
    let _ = writeln!(w, "Usage: {MULTICALL_NAME} <tool> [args...]");
    let _ = writeln!(
        w,
        "       {MULTICALL_NAME} install-links [--dir <dir>] [--copy]"
    );
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Legacy Apache Flex SDK tools (invoke through a link named"
    );
    let _ = writeln!(
        w,
        "after the tool, or with the explicit first-argument form):"
    );
    let _ = writeln!(w, "  {}", TOOL_NAMES.join(", "));
}

/// Invoked-program stem: argv[0]'s file stem (`.exe` stripped
/// by construction), case-insensitively folded on Windows.
fn tool_stem(argv0: &std::ffi::OsStr) -> String {
    let stem = Path::new(argv0)
        .file_stem()
        .unwrap_or(argv0)
        .to_string_lossy()
        .into_owned();
    if cfg!(windows) {
        stem.to_ascii_lowercase()
    } else {
        stem
    }
}

/// Adapter letting the kit-based `copylocale` entry write
/// through the dispatch's `fmt::Write` streams.
struct FmtIo<'a>(&'a mut dyn std::fmt::Write);

impl std::io::Write for FmtIo<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let text = String::from_utf8_lossy(buf);
        std::fmt::Write::write_str(self.0, &text)
            .map_err(|_| std::io::Error::other("fmt write failed"))?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Run the multicall binary: dispatch on argv[0]'s stem when
/// it names a tool; otherwise accept the explicit
/// first-argument form (`ashworks-compat <tool> ...`,
/// `ashworks-compat install-links ...`). `exe` is the running
/// binary's path (the target `install-links` links to).
/// Unknown invocations print the usage listing and exit 2.
pub fn run_multicall(
    argv0: &std::ffi::OsStr,
    args: &[OsString],
    exe: &Path,
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> ExitCode {
    let stem = tool_stem(argv0);
    if TOOL_NAMES.contains(&stem.as_str()) {
        return run_tool_os(&stem, args, out, err);
    }
    let Some(first) = args.first() else {
        write_usage(err);
        return ExitCode::from(2);
    };
    let first = first.to_string_lossy();
    if TOOL_NAMES.contains(&first.as_ref()) {
        run_tool_os(&first, &args[1..], out, err)
    } else if first == "install-links" {
        install_links(exe, &args[1..], out, err)
    } else if first == "--help" || first == "-h" || first == "help" {
        write_usage(out);
        ExitCode::SUCCESS
    } else {
        let _ = writeln!(err, "unknown tool '{first}'");
        write_usage(err);
        ExitCode::from(2)
    }
}

/// Run one named tool over raw (OS-string) arguments. The
/// `fmt::Write`-signature tools take lossy strings, exactly as
/// their former thin mains collected `std::env::args()`;
/// `copylocale` keeps its kit `Invocation` over the raw
/// OS strings, as its former `run_main` collected them.
fn run_tool_os(
    name: &str,
    args: &[OsString],
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> ExitCode {
    if name == "copylocale" {
        return run_copylocale(args, out, err);
    }
    let string_args: Vec<String> = args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    run_named(name, &string_args, out, err)
}

/// The kit-signature `copylocale` entry over bridged streams.
/// Its `run` already applies the ids-stats post-run hook, so
/// the dispatch must not apply it a second time.
fn run_copylocale(
    args: &[OsString],
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> ExitCode {
    let mut out_io = FmtIo(out);
    let mut err_io = FmtIo(err);
    let mut invocation = Invocation::new(args.to_vec(), &mut out_io, &mut err_io);
    crate::copylocale::run(&mut invocation).into()
}

/// Run the tool named `name` (a classic tool name such as
/// `mxmlc`) over `args` (without argv[0]), writing to the
/// given streams. Unknown names print the usage listing to
/// `err` and exit 2.
pub fn run_named(
    name: &str,
    args: &[String],
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> ExitCode {
    let code = match name {
        "asc" => crate::asc::run(args, out, err),
        "asdoc" => crate::asdoc::run(args, out, err),
        "acompc" => flex_compiler::compc::run_air(args, out, err),
        "amxmlc" => flex_compiler::mxmlc::cli::run_air(args, out, err),
        "compc" => flex_compiler::compc::run(args, out, err),
        "copylocale" => {
            let os_args: Vec<OsString> = args.iter().map(OsString::from).collect();
            return run_copylocale(&os_args, out, err);
        }
        "fdb" => {
            let stdin = std::io::stdin();
            let locked = stdin.lock();
            let mut lines = std::io::BufRead::lines(locked).map_while(Result::ok);
            crate::fdb::run(args, &mut lines, out, err)
        }
        "mxmlc" => flex_compiler::mxmlc::cli::run(args, out, err),
        _ => {
            let _ = writeln!(err, "unknown flex-sdk tool '{name}'");
            write_usage(err);
            ExitCode::from(2)
        }
    };
    report_ids_stats(err);
    code
}

/// `ashworks-compat install-links [--dir <dir>] [--copy]`:
/// create a link named after each classic tool pointing at
/// `exe`, in `--dir` or next to `exe` itself. Links are
/// symlinks, falling back to hardlinks then copies; `--copy`
/// (and Windows, where symlinks need elevation) always copy.
/// Existing paths at the link locations are replaced. Prints
/// each created link path; exits 1 if any link failed.
pub fn install_links(
    exe: &Path,
    args: &[OsString],
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> ExitCode {
    let mut dir: Option<PathBuf> = None;
    let mut copy = false;
    let mut iter = args.iter().map(|arg| arg.to_string_lossy().into_owned());
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--copy" => copy = true,
            "--dir" => {
                if let Some(value) = iter.next() {
                    dir = Some(PathBuf::from(value));
                } else {
                    write_usage(err);
                    return ExitCode::from(2);
                }
            }
            "--help" | "-h" | "help" => {
                write_usage(out);
                return ExitCode::SUCCESS;
            }
            _ if arg.starts_with("--dir=") => {
                dir = Some(PathBuf::from(
                    arg.strip_prefix("--dir=").unwrap_or_default(),
                ));
            }
            _ => {
                let _ = writeln!(err, "unknown install-links argument '{arg}'");
                write_usage(err);
                return ExitCode::from(2);
            }
        }
    }
    let dir = match dir {
        Some(dir) => dir,
        None => exe
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf),
    };
    if let Err(error) = std::fs::create_dir_all(&dir) {
        let _ = writeln!(
            err,
            "install-links: cannot create {}: {error}",
            dir.display()
        );
        return ExitCode::from(1);
    }
    let mut failed = false;
    for name in TOOL_NAMES {
        let link = dir.join(link_filename(name));
        match remove_existing(&link) {
            Ok(()) => {}
            Err(error) => {
                let _ = writeln!(err, "install-links: {}: {error}", link.display());
                failed = true;
                continue;
            }
        }
        match create_link(exe, &link, copy) {
            Ok(()) => {
                let _ = writeln!(out, "{}", link.display());
            }
            Err(error) => {
                let _ = writeln!(err, "install-links: {}: {error}", link.display());
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// Link file name for a tool: the classic name, with `.exe`
/// on Windows.
fn link_filename(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// Remove a pre-existing path at `link` (a stale link or copy
/// from an earlier install); a missing path is fine.
fn remove_existing(link: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(link) {
        Ok(_) => std::fs::remove_file(link),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Create one link: copy when requested (or on Windows),
/// else symlink with hardlink then copy fallbacks.
fn create_link(exe: &Path, link: &Path, copy: bool) -> std::io::Result<()> {
    if copy || cfg!(windows) {
        std::fs::copy(exe, link)?;
        return Ok(());
    }
    #[cfg(unix)]
    {
        if std::os::unix::fs::symlink(exe, link).is_ok() {
            return Ok(());
        }
    }
    #[cfg(windows)]
    {
        if std::os::windows::fs::symlink_file(exe, link).is_ok() {
            return Ok(());
        }
    }
    if std::fs::hard_link(exe, link).is_ok() {
        return Ok(());
    }
    std::fs::copy(exe, link)?;
    Ok(())
}

/// S0 measurement hook (design section 6): with `FLEX_IDS_STATS`
/// set in the environment, print the process-wide `flex-ids`
/// interner footprint (`distinct_count`/`arena_bytes`) to `err`
/// after the tool ran. Unset (the norm), this prints nothing and
/// compiled behavior is unchanged.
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
