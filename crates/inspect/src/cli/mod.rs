//! Command-line front end: argument parsing, exit codes, stdio.
//!
//! Exit codes: `0` success/equal, `1` diff found different, `2` any
//! error (usage, I/O, parse). Malformed input is an error value —
//! this module never panics on bad SWFs.

use std::path::Path;

use crate::diff::diff_files;
use crate::dump::render;
use crate::model::parse_bytes;
use crate::swc::{diff_parsed_swcs, diff_swc_files, parse_swc_bytes, parse_swc_file};

pub mod args;

pub use args::{LeafInvocation, ParseFailure, ParsedCommand, parse_argv};

/// Usage text (stdout for `--help`, stderr for usage errors).
pub const USAGE: &str = "\
ashworks inspect — read-only SWF inspection/diff tool

Usage:
  ashworks inspect dump <file.swf> [--tags] [--abc] [--abc-symbolic] [--disasm] [--disasm-stats] [--json]
      List the tag stream (code, length, key payload fields) and,
      for DoABC/DoAbc2, an ABC header summary plus per-method body
      sizes keyed by unit/method/body. With no section flag both
      sections print; --tags/--abc select one. --abc-symbolic prints
      an order-independent symbolic rendering of each ABC unit
      (pool indices resolved, methods keyed by owner/content)
      instead of the summary. --disasm prints objdump-style
      listings of every ABC unit and AVM1 action stream instead
      (address, raw bytes, mnemonic + resolved operands).
      --disasm-stats appends per-instruction stack/scope stats
      in the disassembly section. --json prints the full
      structured dump.

  ashworks inspect diff <a.swf> <b.swf> [--json]
      Semantic comparison. Volatile fields are canonicalized
      (ProductInfo build/date, Metadata <dc:date>, DebugId,
      EnableDebugger, file length/compression). Reports the first
      tag divergence and, for DoABC, the first differing method
      body with byte offsets plus a per-method size table.
      Exit 0 = equal, 1 = different, 2 = error.

  ashworks inspect linked <report.xml> [--root <def>]...
  ashworks inspect linked <before.xml> <after.xml> [--root <def>]...
      Why-linked size/dependency analysis of a saved link-report
      XML (the `-link-report` output): per-script pulling roots
      and shortest chains, per-root and per-package size rollups.
      --root names a root def/script (repeatable); without it,
      in-degree-zero scripts are inferred as roots. With two
      files, prints the size delta (before -> after) instead;
      exit 0 = no delta, 1 = delta, 2 = error.

  ashworks inspect swc dump <file.swc> [--json]
      List a SWC archive: entries (sizes/compression), catalog
      (versions, features, components, libraries/scripts, digests),
      and a tag/ABC summary per library.swf.

  ashworks inspect swc diff <a.swc> <b.swc> [--json]
  ashworks inspect diff <a.swc> <b.swc> [--json]   (auto-detected by magic bytes)
      Compare two SWCs: catalog first divergence (mod times
      ignored), other-entry sizes, then each library.swf with the
      semantic SWF diff above.

  ashworks inspect --help
";

fn write_out(out: &mut dyn std::fmt::Write, text: &str) {
    let _ = out.write_str(text);
}

fn write_err(err: &mut dyn std::fmt::Write, text: &str) {
    let _ = err.write_str(text);
}

/// Run the tool over `args` (without argv[0]). Returns the exit code.
pub fn run(args: &[String], out: &mut dyn std::fmt::Write, err: &mut dyn std::fmt::Write) -> u8 {
    match parse_argv(args) {
        Err(ParseFailure::Empty) => {
            write_err(err, USAGE);
            2
        }
        Err(ParseFailure::Help) => {
            write_out(out, USAGE);
            0
        }
        Err(ParseFailure::UnknownCommand { name, swc }) => {
            if swc {
                let _ = writeln!(err, "ashworks inspect swc: unknown command: {name}");
            } else {
                let _ = writeln!(err, "ashworks inspect: unknown command: {name}");
            }
            write_err(err, USAGE);
            2
        }
        Err(ParseFailure::UnknownOption(option)) => {
            let _ = writeln!(err, "{}: unknown option: {option}", args::leaf_prefix(args));
            write_err(err, USAGE);
            2
        }
        Ok(ParsedCommand::Dump(leaf)) => run_dump(&leaf, out, err),
        Ok(ParsedCommand::Diff(leaf)) => run_diff(&leaf, out, err),
        Ok(ParsedCommand::Linked(leaf)) => run_linked(&leaf, out, err),
        Ok(ParsedCommand::SwcDump(leaf)) => run_swc_dump(&leaf, out, err),
        Ok(ParsedCommand::SwcDiff(leaf)) => run_swc_diff(&leaf, out, err),
    }
}

fn run_dump(
    flags: &LeafInvocation,
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> u8 {
    if flags.help {
        write_out(out, USAGE);
        return 0;
    }
    if flags.files.len() != 1 {
        let _ = writeln!(
            err,
            "ashworks inspect dump: expected exactly one <file.swf>"
        );
        write_err(err, USAGE);
        return 2;
    }
    let path = &flags.files[0];
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) => {
            let _ = writeln!(err, "ashworks inspect dump: {path}: I/O error: {e}");
            return 2;
        }
    };
    if looks_like_swc(&bytes) {
        return match parse_swc_bytes(&bytes, path) {
            Ok(swc) => {
                write_out(out, &swc_dump_text(&swc, flags.options.json));
                0
            }
            Err(e) => {
                let _ = writeln!(err, "ashworks inspect dump: {path}: {e}");
                2
            }
        };
    }
    match parse_bytes(&bytes) {
        Ok(swf) => {
            write_out(out, &render(&swf, path, flags.options));
            0
        }
        Err(e) => {
            let _ = writeln!(err, "ashworks inspect dump: {path}: {e}");
            2
        }
    }
}

/// SWC magic: a `PK` zip header. SWF inputs carry the `FWS`/`CWS`/`ZWS`
/// signatures instead and fall through to the SWF parser; detection is
/// by magic bytes only (never the file name).
fn looks_like_swc(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
        || bytes.starts_with(b"PK\x05\x06")
        || bytes.starts_with(b"PK\x07\x08")
}

fn swc_dump_text(swc: &crate::swc::ParsedSwc, json: bool) -> String {
    if json {
        crate::swc_json::render_dump_json(swc)
    } else {
        crate::swc_render::render_dump_text(swc)
    }
}

fn run_diff(
    flags: &LeafInvocation,
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> u8 {
    if flags.help {
        write_out(out, USAGE);
        return 0;
    }
    if flags.files.len() != 2 {
        let _ = writeln!(err, "ashworks inspect diff: expected <a.swf> <b.swf>");
        write_err(err, USAGE);
        return 2;
    }
    let (path_a, path_b) = (&flags.files[0], &flags.files[1]);
    if let Some(code) = run_diff_auto(path_a, path_b, flags.options.json, out, err) {
        return code;
    }
    match diff_files(Path::new(path_a), Path::new(path_b)) {
        Ok(report) => {
            if flags.options.json {
                write_out(out, &crate::diff_render::render_json(&report));
            } else {
                write_out(out, &crate::diff_render::render_text(&report));
            }
            u8::from(!report.equal)
        }
        Err(e) => {
            let _ = writeln!(err, "ashworks inspect diff: {e}");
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
    let (a_is_swc, b_is_swc) = (looks_like_swc(&bytes_a), looks_like_swc(&bytes_b));
    if !a_is_swc && !b_is_swc {
        return None;
    }
    if a_is_swc != b_is_swc {
        let _ = writeln!(
            err,
            "ashworks inspect diff: cannot diff SWF against SWC: {path_a} vs {path_b}"
        );
        return Some(2);
    }
    let parsed_a = match parse_swc_bytes(&bytes_a, path_a) {
        Ok(swc) => swc,
        Err(e) => {
            let _ = writeln!(err, "ashworks inspect diff: {path_a}: {e}");
            return Some(2);
        }
    };
    let parsed_b = match parse_swc_bytes(&bytes_b, path_b) {
        Ok(swc) => swc,
        Err(e) => {
            let _ = writeln!(err, "ashworks inspect diff: {path_b}: {e}");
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

/// Read + parse one saved link-report for `linked`, writing the
/// `ashworks inspect linked: <path>: …` error line on failure.
fn read_link_report(path: &str, err: &mut dyn std::fmt::Write) -> Option<ash_linker::LinkReport> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) => {
            let _ = writeln!(err, "ashworks inspect linked: {path}: I/O error: {e}");
            return None;
        }
    };
    match ash_linker::parse_link_report(&text) {
        Ok(report) => Some(report),
        Err(e) => {
            let _ = writeln!(err, "ashworks inspect linked: {path}: {e}");
            None
        }
    }
}

/// `linked <report.xml>`: why-linked rendering of a saved
/// link-report (see `ash_linker::render_why_linked`).
/// `linked <before.xml> <after.xml>`: size delta between the two
/// (see `ash_linker::render_why_linked_delta`); exit 1 when the
/// delta is non-empty, mirroring `diff`.
fn run_linked(
    flags: &LeafInvocation,
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> u8 {
    if flags.help {
        write_out(out, USAGE);
        return 0;
    }
    if flags.files.len() != 1 && flags.files.len() != 2 {
        let _ = writeln!(
            err,
            "ashworks inspect linked: expected <report.xml> or <before.xml> <after.xml>"
        );
        write_err(err, USAGE);
        return 2;
    }
    let Some(first) = read_link_report(&flags.files[0], err) else {
        return 2;
    };
    if flags.files.len() == 1 {
        let analysis = ash_linker::analyze_why_linked(&first, &flags.roots);
        write_out(out, &ash_linker::render_why_linked(&analysis));
        return 0;
    }
    let Some(second) = read_link_report(&flags.files[1], err) else {
        return 2;
    };
    let before = ash_linker::analyze_why_linked(&first, &flags.roots);
    let after = ash_linker::analyze_why_linked(&second, &flags.roots);
    let delta = ash_linker::diff_why_linked(&before, &after);
    write_out(out, &ash_linker::render_why_linked_delta(&delta));
    u8::from(!delta.equal)
}

fn run_swc_dump(
    flags: &LeafInvocation,
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> u8 {
    if flags.help {
        write_out(out, USAGE);
        return 0;
    }
    if flags.files.len() != 1 {
        let _ = writeln!(
            err,
            "ashworks inspect swc dump: expected exactly one <file.swc>"
        );
        write_err(err, USAGE);
        return 2;
    }
    let path = &flags.files[0];
    match parse_swc_file(Path::new(path)) {
        Ok(swc) => {
            write_out(out, &swc_dump_text(&swc, flags.options.json));
            0
        }
        Err(e) => {
            let _ = writeln!(err, "ashworks inspect swc dump: {path}: {e}");
            2
        }
    }
}

fn run_swc_diff(
    flags: &LeafInvocation,
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> u8 {
    if flags.help {
        write_out(out, USAGE);
        return 0;
    }
    if flags.files.len() != 2 {
        let _ = writeln!(err, "ashworks inspect swc diff: expected <a.swc> <b.swc>");
        write_err(err, USAGE);
        return 2;
    }
    let (path_a, path_b) = (&flags.files[0], &flags.files[1]);
    match diff_swc_files(Path::new(path_a), Path::new(path_b)) {
        Ok(report) => {
            if flags.options.json {
                write_out(out, &crate::swc_json::render_diff_json(&report));
            } else {
                write_out(out, &crate::swc_render::render_diff_text(&report));
            }
            u8::from(!report.equal)
        }
        Err(e) => {
            let _ = writeln!(err, "ashworks inspect swc diff: {e}");
            2
        }
    }
}
