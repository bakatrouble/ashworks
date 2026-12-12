//! Command-line front end: argument parsing, exit codes, stdio.
//!
//! Exit codes: `0` success/equal, `1` diff found different, `2` any
//! error (usage, I/O, parse). Malformed input is an error value —
//! this module never panics on bad SWFs.

use std::path::Path;

use crate::diff::diff_files;
use crate::dump::{render, AbcSection, DumpOptions};
use crate::model::parse_bytes;
use crate::swc::{diff_parsed_swcs, diff_swc_files, parse_swc_bytes, parse_swc_file};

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

  swf-inspect swc dump <file.swc> [--json]
  swc-inspect dump <file.swc> [--json]
      List a SWC archive: entries (sizes/compression), catalog
      (versions, features, components, libraries/scripts, digests),
      and a tag/ABC summary per library.swf.

  swf-inspect swc diff <a.swc> <b.swc> [--json]
  swf-inspect diff <a.swc> <b.swc> [--json]   (auto-detected)
      Compare two SWCs: catalog first divergence (mod times
      ignored), other-entry sizes, then each library.swf with the
      semantic SWF diff above.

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
        "swc" => run_swc(rest, out, err),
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
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) => {
            let _ = writeln!(err, "swf-inspect dump: {path}: I/O error: {e}");
            return 2;
        }
    };
    if looks_like_swc(&bytes, path) {
        return match parse_swc_bytes(&bytes, path) {
            Ok(swc) => {
                write_out(out, &swc_dump_text(&swc, flags.dump.json));
                0
            }
            Err(e) => {
                let _ = writeln!(err, "swf-inspect dump: {path}: {e}");
                2
            }
        };
    }
    match parse_bytes(&bytes) {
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

fn looks_like_swc(bytes: &[u8], path: &str) -> bool {
    bytes.starts_with(b"PK\x03\x04")
        || bytes.starts_with(b"PK\x05\x06")
        || path.to_ascii_lowercase().ends_with(".swc")
}

fn swc_dump_text(swc: &crate::swc::ParsedSwc, json: bool) -> String {
    if json {
        crate::swc_json::render_dump_json(swc)
    } else {
        crate::swc_render::render_dump_text(swc)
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
    if let Some(code) = run_diff_auto(path_a, path_b, flags.dump.json, out, err) {
        return code;
    }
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

/// SWC-aware diff dispatch: `Some(code)` when either side looks
/// like a SWC (handled here, including the mixed SWF/SWC error),
/// `None` to fall through to the plain SWF diff.
fn run_diff_auto(
    path_a: &str,
    path_b: &str,
    json: bool,
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> Option<u8> {
    let bytes_a = std::fs::read(path_a).ok()?;
    let bytes_b = std::fs::read(path_b).ok()?;
    let (a_is_swc, b_is_swc) = (
        looks_like_swc(&bytes_a, path_a),
        looks_like_swc(&bytes_b, path_b),
    );
    if !a_is_swc && !b_is_swc {
        return None;
    }
    if a_is_swc != b_is_swc {
        let _ = writeln!(
            err,
            "swf-inspect diff: cannot diff SWF against SWC: {path_a} vs {path_b}"
        );
        return Some(2);
    }
    let parsed_a = match parse_swc_bytes(&bytes_a, path_a) {
        Ok(swc) => swc,
        Err(e) => {
            let _ = writeln!(err, "swf-inspect diff: {path_a}: {e}");
            return Some(2);
        }
    };
    let parsed_b = match parse_swc_bytes(&bytes_b, path_b) {
        Ok(swc) => swc,
        Err(e) => {
            let _ = writeln!(err, "swf-inspect diff: {path_b}: {e}");
            return Some(2);
        }
    };
    let report = diff_parsed_swcs(&parsed_a, &parsed_b);
    if json {
        write_out(out, &crate::swc_json::render_diff_json(&report));
    } else {
        write_out(out, &crate::swc_render::render_diff_text(&report));
    }
    Some(u8::from(!report.equal))
}

fn run_swc(args: &[String], out: &mut dyn std::fmt::Write, err: &mut dyn std::fmt::Write) -> u8 {
    let Some((command, rest)) = args.split_first() else {
        write_err(err, USAGE);
        return 2;
    };
    match command.as_str() {
        "--help" | "-h" => {
            write_out(out, USAGE);
            0
        }
        "dump" => run_swc_dump(rest, out, err),
        "diff" => run_swc_diff(rest, out, err),
        other => {
            let _ = writeln!(err, "swf-inspect swc: unknown command: {other}");
            write_err(err, USAGE);
            2
        }
    }
}

fn run_swc_dump(
    args: &[String],
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> u8 {
    let flags = match parse_flags(args) {
        Ok(f) => f,
        Err(msg) => {
            let _ = writeln!(err, "swf-inspect swc dump: {msg}");
            write_err(err, USAGE);
            return 2;
        }
    };
    if flags.help {
        write_out(out, USAGE);
        return 0;
    }
    if flags.positionals.len() != 1 {
        let _ = writeln!(err, "swf-inspect swc dump: expected exactly one <file.swc>");
        write_err(err, USAGE);
        return 2;
    }
    let path = &flags.positionals[0];
    match parse_swc_file(Path::new(path)) {
        Ok(swc) => {
            write_out(out, &swc_dump_text(&swc, flags.dump.json));
            0
        }
        Err(e) => {
            let _ = writeln!(err, "swf-inspect swc dump: {path}: {e}");
            2
        }
    }
}

fn run_swc_diff(
    args: &[String],
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> u8 {
    let flags = match parse_flags(args) {
        Ok(f) => f,
        Err(msg) => {
            let _ = writeln!(err, "swf-inspect swc diff: {msg}");
            write_err(err, USAGE);
            return 2;
        }
    };
    if flags.help {
        write_out(out, USAGE);
        return 0;
    }
    if flags.positionals.len() != 2 {
        let _ = writeln!(err, "swf-inspect swc diff: expected <a.swc> <b.swc>");
        write_err(err, USAGE);
        return 2;
    }
    let (path_a, path_b) = (&flags.positionals[0], &flags.positionals[1]);
    match diff_swc_files(Path::new(path_a), Path::new(path_b)) {
        Ok(report) => {
            if flags.dump.json {
                write_out(out, &crate::swc_json::render_diff_json(&report));
            } else {
                write_out(out, &crate::swc_render::render_diff_text(&report));
            }
            u8::from(!report.equal)
        }
        Err(e) => {
            let _ = writeln!(err, "swf-inspect swc diff: {e}");
            2
        }
    }
}
