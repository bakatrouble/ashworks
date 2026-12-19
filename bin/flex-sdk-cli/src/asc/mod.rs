//! `asc-cli`: `bin/asc` equivalent — port of
//! `macromedia.asc.embedding.Main` (FLEX-36 slice 4).
//!
//! A single-pass argv scan mirrors `Main.main`: switches mutate
//! one flag set, each filespec compiles immediately with the
//! state accumulated up to its token, `-h` (and every other
//! help-causing token) stops at the next filespec or at end of
//! argv with the help text on stdout and exit 1. Compile errors
//! exit 0; help, missing filespec, and the uncaught-crash shapes
//! (missing flag values, directory inputs, `-swf` number parsing,
//! empty `-o2` optimizer configs) exit 1. See
//! `docs/workflow/small-tools.md` for the behavior map and gaps.

pub mod abc_import;
pub mod alone;
pub mod classify;
pub mod compile;
pub mod doc;
pub mod doc_comment;
pub mod doc_elements;
pub mod emit;
pub mod flags;
pub mod names;
pub mod outputs;
pub mod parse_checks;
pub mod registration;
pub mod report;
pub mod resolve;
pub mod strict_calls;
pub mod strict_walk;
pub mod swf;

use crate::asc::compile::Flow;
use crate::asc::flags::{
    Flags, HELP_TEXT, char_at, java_len, java_parse_int, java_trim, parse_config_var,
    substring_from,
};

/// Run the tool over `args` (without argv[0]); returns the exit code.
#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    clippy::case_sensitive_file_extension_comparisons,
    reason = "single-pass switch mirroring Main.main; Java endsWith is case-sensitive"
)]
pub fn run(args: &[String], out: &mut dyn std::fmt::Write, err: &mut dyn std::fmt::Write) -> i32 {
    let mut flags = Flags::default();
    // `Main.main`: zero args is the help path, not missing-filespec.
    let mut do_help = args.is_empty();
    let mut do_test = false;
    let mut filespec_found = false;
    let mut i = 0usize;
    while i < args.len() {
        let token = &args[i];
        if token.is_empty() {
            let _ = write!(err, "{SIOOBE_TRACE}");
            return 1;
        }
        if token.starts_with('-') {
            if java_len(token) < 2 {
                do_help = true;
                i += 1;
                continue;
            }
            match char_at(token, 1) {
                Some('!') => flags.use_static_semantics = true,
                Some('b') => flags.show_bytes = true,
                Some('f') => flags.show_flow = true,
                Some('p') => flags.show_parsetrees = true,
                Some('i') => {
                    if token == "-in" {
                        match next_value(args, &mut i, 119, err) {
                            Ok(value) => flags.include_filespecs.push(value),
                            Err(code) => return code,
                        }
                    } else if token == "-import" {
                        match next_value(args, &mut i, 125, err) {
                            Ok(value) => flags.import_filespecs.push(java_trim(&value).to_string()),
                            Err(code) => return code,
                        }
                    } else {
                        flags.show_instructions = true;
                    }
                }
                Some('m') => {
                    if token == "-movieclip" {
                        flags.make_movieclip = true;
                    } else if token == "-md" {
                        flags.emit_metadata = true;
                    } else {
                        flags.show_instructions = true;
                        flags.show_machinecode = true;
                    }
                }
                Some('a') => {
                    if token == "-abcfuture" {
                        flags.future_abc = true;
                    } else if token == "-avmtarget" {
                        i += 1;
                        match args.get(i).and_then(|v| java_parse_int(java_trim(v))) {
                            Some(1) => flags.target = 1,
                            Some(2) => flags.target = 2,
                            _ => do_help = true,
                        }
                    }
                }
                Some('c') => {
                    if token == "-coach" {
                        flags.lint_mode = true;
                    } else if token == "-config" {
                        match next_value(args, &mut i, 187, err) {
                            Ok(value) => match parse_config_var(&value) {
                                Some(cv) => flags.config_vars.push(cv),
                                None => do_help = true,
                            },
                            Err(code) => return code,
                        }
                    }
                }
                Some('w') => {
                    if token == "-warnings" {
                        flags.lint_mode = true;
                    }
                }
                Some('s') => {
                    let len = java_len(token);
                    if len == 7 {
                        if token == "-strict" {
                            flags.use_static_semantics = true;
                        } else if token == "-sanity" {
                            flags.sanity_mode = true;
                        }
                    } else if len == 4 && token == "-swf" {
                        match next_value(args, &mut i, 218, err) {
                            Ok(value) => {
                                if value.contains("-g") {
                                    flags.emit_debug_info = true;
                                }
                                flags.swf_options = value;
                            }
                            Err(code) => return code,
                        }
                    }
                }
                Some('e') => {
                    if java_len(token) == 4 && token == "-exe" {
                        match next_value(args, &mut i, 230, err) {
                            Ok(value) => flags.avmplus_exe = Some(value),
                            Err(code) => return code,
                        }
                    }
                }
                Some('d') => {
                    if java_len(token) == 4 && token == "-doc" {
                        flags.emit_doc_info = true;
                    } else {
                        flags.emit_debug_info = true;
                    }
                }
                Some('l') => {
                    if token == "-log" {
                        flags.log = true;
                    } else if token == "-language" {
                        match next_value(args, &mut i, 253, err) {
                            Ok(value) => flags.language = value,
                            Err(code) => return code,
                        }
                    } else {
                        flags.show_linenums = true;
                    }
                }
                Some('t') => do_test = true,
                Some('h') => do_help = true,
                Some('o') => {
                    if token.eq_ignore_ascii_case("-O") {
                        flags.optimize = true;
                    } else if token.len() >= 3 && token[..3].eq_ignore_ascii_case("-O2") {
                        let configs = flags.optimizer_configs.get_or_insert_with(Vec::new);
                        if java_len(token) > 4 {
                            let rest = substring_from(token, 4);
                            let (name, value) = match rest.find('=') {
                                Some(eq) => (&rest[..eq], &rest[eq + 1..]),
                                None => (rest, ""),
                            };
                            configs.push((name.to_string(), value.to_string()));
                        }
                    }
                }
                Some('A') => {
                    if java_len(token) == 4 && token.eq_ignore_ascii_case("-AS3") {
                        flags.dialect = 10;
                    }
                }
                Some('E') => {
                    if java_len(token) == 3 && token.eq_ignore_ascii_case("-ES") {
                        flags.dialect = 9;
                    } else if java_len(token) == 4 && token.eq_ignore_ascii_case("-ES4") {
                        flags.dialect = 11;
                    }
                }
                Some('u') => {
                    if java_len(token) == 4 && token == "-use" {
                        match next_value(args, &mut i, 317, err) {
                            Ok(value) => flags.use_namespaces.push(java_trim(&value).to_string()),
                            Err(code) => return code,
                        }
                    }
                }
                _ => {
                    // Default: numeric dialect (`-1 * parseInt(flag)`).
                    match java_parse_int(token) {
                        Some(value) => {
                            flags.dialect = value.wrapping_neg();
                            if flags.dialect != 0 && !(7..=11).contains(&flags.dialect) {
                                do_help = true;
                            }
                        }
                        None => do_help = true,
                    }
                }
            }
            i += 1;
            continue;
        }

        // Filespec token: compiles immediately with current flags.
        let filename = java_trim(token).to_string();
        let ext = if filename.ends_with(".as") {
            ".as"
        } else if filename.ends_with(".es") {
            ".es"
        } else if filename.ends_with(".js") {
            ".js"
        } else {
            ""
        };
        filespec_found = true;
        if do_help {
            let _ = write!(out, "{HELP_TEXT}");
            return 1;
        }
        if !do_test {
            match compile::compile_file(&filename, ext, &flags, out, err) {
                Flow::Continue => {}
                Flow::Stop(code) => return code,
            }
        }
        i += 1;
    }

    if !do_help && !filespec_found {
        let _ = writeln!(err, "An AS source file was not specified.");
        return 1;
    }
    if do_help {
        let _ = write!(out, "{HELP_TEXT}");
        return 1;
    }
    let _ = &flags.language;
    0
}

/// Consume the next argv token (`++i; args[i]`); on overflow print
/// the reference `ArrayIndexOutOfBoundsException` trace for
/// `Main.main` line `line` and stop with exit 1.
fn next_value(
    args: &[String],
    i: &mut usize,
    line: i32,
    err: &mut dyn std::fmt::Write,
) -> Result<String, i32> {
    *i += 1;
    if let Some(value) = args.get(*i) {
        return Ok(value.clone());
    }
    let _ = writeln!(
        err,
        "Exception in thread \"main\" java.lang.ArrayIndexOutOfBoundsException: Index {} out of bounds for length {}",
        *i,
        args.len()
    );
    let _ = writeln!(
        err,
        "\tat macromedia.asc.embedding.Main.main(Main.java:{line})"
    );
    Err(1)
}

/// OpenJDK 27 trace for an empty argv token (`flag.charAt(0)`).
const SIOOBE_TRACE: &str = "Exception in thread \"main\" java.lang.StringIndexOutOfBoundsException: Index 0 out of bounds for length 0\n\tat java.base/jdk.internal.util.Preconditions$1.apply(Preconditions.java:55)\n\tat java.base/jdk.internal.util.Preconditions$1.apply(Preconditions.java:52)\n\tat java.base/jdk.internal.util.Preconditions$4.apply(Preconditions.java:213)\n\tat java.base/jdk.internal.util.Preconditions$4.apply(Preconditions.java:210)\n\tat java.base/jdk.internal.util.Preconditions.outOfBounds(Preconditions.java:98)\n\tat java.base/jdk.internal.util.Preconditions.outOfBoundsCheckIndex(Preconditions.java:106)\n\tat java.base/jdk.internal.util.Preconditions.checkIndex(Preconditions.java:302)\n\tat java.base/java.lang.String.checkIndex(String.java:5279)\n\tat java.base/java.lang.StringLatin1.charAt(StringLatin1.java:58)\n\tat java.base/java.lang.String.charAt(String.java:1843)\n\tat macromedia.asc.embedding.Main.main(Main.java:93)\n";
