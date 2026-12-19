//! Legacy `asc` adapter (FLEX-322, cli C4'): the compiler
//! pipeline — per-filespec compile, resolve, ABC/SWF/doc
//! emission — lives in the `flex-asc` library crate behind
//! `flex_asc::compile::compile_file`. This module is the
//! historical binary's front end only: the single-pass argv
//! grammar, the reference help text ([`help`]), the
//! missing-value/empty-token crash traces, and exit-code
//! rendering. Port of `macromedia.asc.embedding.Main`
//! (FLEX-36 slice 4), preserved verbatim.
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

pub mod help;

use flex_asc::compile::Flow;
use flex_asc::options::{
    Options, char_at, java_len, java_parse_int, java_trim, parse_config_var, substring_from,
};

use crate::asc::help::HELP_TEXT;

/// Run the tool over `args` (without argv[0]); returns the exit code.
#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    clippy::case_sensitive_file_extension_comparisons,
    reason = "single-pass switch mirroring Main.main; Java endsWith is case-sensitive"
)]
pub fn run(
    args: &[String],
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> std::process::ExitCode {
    let mut options = Options::default();
    // `Main.main`: zero args is the help path, not missing-filespec.
    let mut do_help = args.is_empty();
    let mut do_test = false;
    let mut filespec_found = false;
    let mut i = 0usize;
    while i < args.len() {
        let token = &args[i];
        if token.is_empty() {
            let _ = write!(err, "{SIOOBE_TRACE}");
            return std::process::ExitCode::from(1);
        }
        if token.starts_with('-') {
            if java_len(token) < 2 {
                do_help = true;
                i += 1;
                continue;
            }
            match char_at(token, 1) {
                Some('!') => options.use_static_semantics = true,
                Some('b') => options.show_bytes = true,
                Some('f') => options.show_flow = true,
                Some('p') => options.show_parsetrees = true,
                Some('i') => {
                    if token == "-in" {
                        match next_value(args, &mut i, 119, err) {
                            Ok(value) => options.include_filespecs.push(value),
                            Err(code) => return code,
                        }
                    } else if token == "-import" {
                        match next_value(args, &mut i, 125, err) {
                            Ok(value) => {
                                options.import_filespecs.push(java_trim(&value).to_string())
                            }
                            Err(code) => return code,
                        }
                    } else {
                        options.show_instructions = true;
                    }
                }
                Some('m') => {
                    if token == "-movieclip" {
                        options.make_movieclip = true;
                    } else if token == "-md" {
                        options.emit_metadata = true;
                    } else {
                        options.show_instructions = true;
                        options.show_machinecode = true;
                    }
                }
                Some('a') => {
                    if token == "-abcfuture" {
                        options.future_abc = true;
                    } else if token == "-avmtarget" {
                        i += 1;
                        match args.get(i).and_then(|v| java_parse_int(java_trim(v))) {
                            Some(1) => options.target = 1,
                            Some(2) => options.target = 2,
                            _ => do_help = true,
                        }
                    }
                }
                Some('c') => {
                    if token == "-coach" {
                        options.lint_mode = true;
                    } else if token == "-config" {
                        match next_value(args, &mut i, 187, err) {
                            Ok(value) => match parse_config_var(&value) {
                                Some(cv) => options.config_vars.push(cv),
                                None => do_help = true,
                            },
                            Err(code) => return code,
                        }
                    }
                }
                Some('w') => {
                    if token == "-warnings" {
                        options.lint_mode = true;
                    }
                }
                Some('s') => {
                    let len = java_len(token);
                    if len == 7 {
                        if token == "-strict" {
                            options.use_static_semantics = true;
                        } else if token == "-sanity" {
                            options.sanity_mode = true;
                        }
                    } else if len == 4 && token == "-swf" {
                        match next_value(args, &mut i, 218, err) {
                            Ok(value) => {
                                if value.contains("-g") {
                                    options.emit_debug_info = true;
                                }
                                options.swf_options = value;
                            }
                            Err(code) => return code,
                        }
                    }
                }
                Some('e') => {
                    if java_len(token) == 4 && token == "-exe" {
                        match next_value(args, &mut i, 230, err) {
                            Ok(value) => options.avmplus_exe = Some(value),
                            Err(code) => return code,
                        }
                    }
                }
                Some('d') => {
                    if java_len(token) == 4 && token == "-doc" {
                        options.emit_doc_info = true;
                    } else {
                        options.emit_debug_info = true;
                    }
                }
                Some('l') => {
                    if token == "-log" {
                        options.log = true;
                    } else if token == "-language" {
                        match next_value(args, &mut i, 253, err) {
                            Ok(value) => options.language = value,
                            Err(code) => return code,
                        }
                    } else {
                        options.show_linenums = true;
                    }
                }
                Some('t') => do_test = true,
                Some('h') => do_help = true,
                Some('o') => {
                    if token.eq_ignore_ascii_case("-O") {
                        options.optimize = true;
                    } else if token.len() >= 3 && token[..3].eq_ignore_ascii_case("-O2") {
                        let configs = options.optimizer_configs.get_or_insert_with(Vec::new);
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
                        options.dialect = 10;
                    }
                }
                Some('E') => {
                    if java_len(token) == 3 && token.eq_ignore_ascii_case("-ES") {
                        options.dialect = 9;
                    } else if java_len(token) == 4 && token.eq_ignore_ascii_case("-ES4") {
                        options.dialect = 11;
                    }
                }
                Some('u') => {
                    if java_len(token) == 4 && token == "-use" {
                        match next_value(args, &mut i, 317, err) {
                            Ok(value) => options.use_namespaces.push(java_trim(&value).to_string()),
                            Err(code) => return code,
                        }
                    }
                }
                _ => {
                    // Default: numeric dialect (`-1 * parseInt(flag)`).
                    match java_parse_int(token) {
                        Some(value) => {
                            options.dialect = value.wrapping_neg();
                            if options.dialect != 0 && !(7..=11).contains(&options.dialect) {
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

        // Filespec token: compiles immediately with current options.
        let filename = java_trim(token).to_string();
        let ext = flex_asc::filespec_ext(&filename);
        filespec_found = true;
        if do_help {
            let _ = write!(out, "{HELP_TEXT}");
            return std::process::ExitCode::from(1);
        }
        if !do_test {
            match flex_asc::compile::compile_file(&filename, ext, &options, out, err) {
                Flow::Continue => {}
                Flow::Stop(code) => {
                    return std::process::ExitCode::from(u8::try_from(code).unwrap_or(1));
                }
            }
        }
        i += 1;
    }

    if !do_help && !filespec_found {
        let _ = writeln!(err, "An AS source file was not specified.");
        return std::process::ExitCode::from(1);
    }
    if do_help {
        let _ = write!(out, "{HELP_TEXT}");
        return std::process::ExitCode::from(1);
    }
    let _ = &options.language;
    std::process::ExitCode::SUCCESS
}

/// Consume the next argv token (`++i; args[i]`); on overflow print
/// the reference `ArrayIndexOutOfBoundsException` trace for
/// `Main.main` line `line` and stop with exit 1.
fn next_value(
    args: &[String],
    i: &mut usize,
    line: i32,
    err: &mut dyn std::fmt::Write,
) -> Result<String, std::process::ExitCode> {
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
    Err(std::process::ExitCode::from(1))
}

/// OpenJDK 27 trace for an empty argv token (`flag.charAt(0)`).
const SIOOBE_TRACE: &str = "Exception in thread \"main\" java.lang.StringIndexOutOfBoundsException: Index 0 out of bounds for length 0\n\tat java.base/jdk.internal.util.Preconditions$1.apply(Preconditions.java:55)\n\tat java.base/jdk.internal.util.Preconditions$1.apply(Preconditions.java:52)\n\tat java.base/jdk.internal.util.Preconditions$4.apply(Preconditions.java:213)\n\tat java.base/jdk.internal.util.Preconditions$4.apply(Preconditions.java:210)\n\tat java.base/jdk.internal.util.Preconditions.outOfBounds(Preconditions.java:98)\n\tat java.base/jdk.internal.util.Preconditions.outOfBoundsCheckIndex(Preconditions.java:106)\n\tat java.base/jdk.internal.util.Preconditions.checkIndex(Preconditions.java:302)\n\tat java.base/java.lang.String.checkIndex(String.java:5279)\n\tat java.base/java.lang.StringLatin1.charAt(StringLatin1.java:58)\n\tat java.base/java.lang.String.charAt(String.java:1843)\n\tat macromedia.asc.embedding.Main.main(Main.java:93)\n";
