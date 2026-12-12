//! Command-line front end: argument parsing, exit codes, stdio.
//!
//! Exit codes: `0` success/equal, `1` diff found different, `2` any
//! error (usage, I/O, parse). Malformed input is an error value —
//! this module never panics on bad SWFs.

use std::path::Path;

use crate::diff::diff_files;
use crate::dump::{AbcSection, DumpOptions, render};
use crate::model::parse_file;

/// Usage text (stdout for `--help`, stderr for usage errors).
pub const USAGE: &str = "\
swf-inspect — read-only SWF inspection/diff tool

Usage:
  swf-inspect dump <file.swf> [--tags] [--abc] [--abc-symbolic] [--json]
      List the tag stream (code, length, key payload fields) and,
      for DoABC/DoAbc2, an ABC header summary plus per-method body
      sizes keyed by unit/method/body. With no section flag both
      sections print; --tags/--abc select one. --abc-symbolic prints
      an order-independent symbolic rendering of each ABC unit
      (pool indices resolved, methods keyed by owner/content)
      instead of the summary. --json prints the full structured dump.

  swf-inspect diff <a.swf> <b.swf> [--json]
      Semantic comparison. Volatile fields are canonicalized
      (ProductInfo build/date, Metadata <dc:date>, DebugId,
      EnableDebugger, file length/compression). Reports the first
      tag divergence and, for DoABC, the first differing method
      body with byte offsets plus a per-method size table.
      Exit 0 = equal, 1 = different, 2 = error.

  swf-inspect --help
";

struct FlagSet {
    positionals: Vec<String>,
    dump: DumpOptions,
    help: bool,
}

fn parse_flags(args: &[String]) -> Result<FlagSet, String> {
    let mut flags = FlagSet {
        positionals: Vec::new(),
        dump: DumpOptions::default(),
        help: false,
    };
    for arg in args {
        match arg.as_str() {
            "--tags" => flags.dump.tags = true,
            // Symbolic wins over summary regardless of flag order.
            "--abc" => {
                if flags.dump.abc != AbcSection::Symbolic {
                    flags.dump.abc = AbcSection::Summary;
                }
            }
            "--abc-symbolic" => flags.dump.abc = AbcSection::Symbolic,
            "--json" => flags.dump.json = true,
            "--help" | "-h" => flags.help = true,
            other if other.starts_with('-') => {
                return Err(format!("unknown option: {other}"));
            }
            other => flags.positionals.push(other.to_owned()),
        }
    }
    Ok(flags)
}

fn write_out(out: &mut dyn std::fmt::Write, text: &str) {
    let _ = out.write_str(text);
}

fn write_err(err: &mut dyn std::fmt::Write, text: &str) {
    let _ = err.write_str(text);
}

/// Run the tool over `args` (without argv[0]). Returns the exit code.
pub fn run(args: &[String], out: &mut dyn std::fmt::Write, err: &mut dyn std::fmt::Write) -> u8 {
    let Some((command, rest)) = args.split_first() else {
        write_err(err, USAGE);
        return 2;
    };
    match command.as_str() {
        "--help" | "-h" => {
            write_out(out, USAGE);
            0
        }
        "dump" => run_dump(rest, out, err),
        "diff" => run_diff(rest, out, err),
        other => {
            let _ = writeln!(err, "swf-inspect: unknown command: {other}");
            write_err(err, USAGE);
            2
        }
    }
}

fn run_dump(args: &[String], out: &mut dyn std::fmt::Write, err: &mut dyn std::fmt::Write) -> u8 {
    let flags = match parse_flags(args) {
        Ok(f) => f,
        Err(msg) => {
            let _ = writeln!(err, "swf-inspect dump: {msg}");
            write_err(err, USAGE);
            return 2;
        }
    };
    if flags.help {
        write_out(out, USAGE);
        return 0;
    }
    if flags.positionals.len() != 1 {
        let _ = writeln!(err, "swf-inspect dump: expected exactly one <file.swf>");
        write_err(err, USAGE);
        return 2;
    }
    let path = &flags.positionals[0];
    match parse_file(Path::new(path)) {
        Ok(swf) => {
            let options = flags.dump;
            write_out(out, &render(&swf, path, options));
            0
        }
        Err(e) => {
            let _ = writeln!(err, "swf-inspect dump: {path}: {e}");
            2
        }
    }
}

fn run_diff(args: &[String], out: &mut dyn std::fmt::Write, err: &mut dyn std::fmt::Write) -> u8 {
    let flags = match parse_flags(args) {
        Ok(f) => f,
        Err(msg) => {
            let _ = writeln!(err, "swf-inspect diff: {msg}");
            write_err(err, USAGE);
            return 2;
        }
    };
    if flags.help {
        write_out(out, USAGE);
        return 0;
    }
    if flags.positionals.len() != 2 {
        let _ = writeln!(err, "swf-inspect diff: expected <a.swf> <b.swf>");
        write_err(err, USAGE);
        return 2;
    }
    let (path_a, path_b) = (&flags.positionals[0], &flags.positionals[1]);
    match diff_files(Path::new(path_a), Path::new(path_b)) {
        Ok(report) => {
            if flags.dump.json {
                write_out(out, &crate::diff_render::render_json(&report));
            } else {
                write_out(out, &crate::diff_render::render_text(&report));
            }
            u8::from(!report.equal)
        }
        Err(e) => {
            let _ = writeln!(err, "swf-inspect diff: {e}");
            2
        }
    }
}
