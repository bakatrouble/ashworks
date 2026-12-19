//! Per-filespec compile (`Main.handleFile` → `Compiler.doCompile`):
//! import/include parsing, `asc-frontend` parse + resolve, ABC
//! emission, and the `.abc`/`.il`/`.p`/`.xml`/`.exe`/`.swf` outputs
//! with the reference stderr summaries.

use std::fmt::Write as _;
use std::path::Path;

use asc_frontend::ast::Program;
use asc_frontend::lexer::Span;
use asc_frontend::parser::ParseError;

use crate::asc::flags::Flags;
use crate::asc::outputs;
use crate::asc::report::{DiagRow, asc_code_number, message_code, render, render_coach};
use crate::asc::resolve::resolve_all;

/// Outcome of one filespec: keep scanning argv, or stop the run
/// with this exit code (help and uncaught-crash paths).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Stop(i32),
}

/// One `-import` filespec after its parse attempt (`.abc`
/// imports carry no program; their harvested names/types
/// register instead, `AbcParser.java` semantics).
pub struct Imported {
    pub display: String,
    pub text: String,
    pub program: Option<Program>,
    pub abc: Option<crate::asc::abc_import::AbcHarvest>,
}

/// One `-in` filespec: `(filespec, text, parsed program)`.
pub type Included = (String, String, Option<Program>);

pub(crate) fn source_line(text: &str, line: u32) -> String {
    if line == 0 {
        return String::new();
    }
    text.lines()
        .nth(usize::try_from(line - 1).unwrap_or(usize::MAX))
        .unwrap_or("")
        .to_string()
}

pub(crate) fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or("").to_string()
}

fn parse_row(error: &ParseError, file: &str, text: &str) -> DiagRow {
    let code = asc_code_number(error.code).or_else(|| message_code(&error.message));
    DiagRow::new(
        code,
        error.message.clone(),
        file,
        Span {
            offset: error.offset,
            len: 0,
            line: error.line,
            column: error.column,
        },
        &source_line(text, error.line),
    )
}

/// Append parse-error rows, dropping exact duplicates (file,
/// position, message) the frontend recovery emits twice; the
/// reference parser reports each distinct error once.
fn push_parse_rows(rows: &mut Vec<DiagRow>, errors: &[ParseError], file: &str, text: &str) {
    for error in errors {
        let row = parse_row(error, file, text);
        let dup = rows.iter().any(|existing| {
            existing.file == row.file
                && existing.line == row.line
                && existing.col == row.col
                && existing.message == row.message
        });
        if !dup {
            rows.push(row);
        }
    }
}

/// Append parse-phase check rows (`void` types, `void` bases,
/// package-after-statement) for one successfully parsed program.
fn push_checks(rows: &mut Vec<DiagRow>, program: &Program, file: &str, text: &str) {
    rows.extend(crate::asc::parse_checks::checks(program, file, text));
}

fn fnf_crash(display: &str, reason: &str, err: &mut dyn std::fmt::Write) {
    let _ = writeln!(
        err,
        "Exception in thread \"main\" java.io.FileNotFoundException: {display} ({reason})"
    );
    let _ = writeln!(
        err,
        "\tat java.base/java.io.FileInputStream.open0(Native Method)"
    );
    let _ = writeln!(
        err,
        "\tat java.base/java.io.FileInputStream.open(FileInputStream.java:185)"
    );
    let _ = writeln!(
        err,
        "\tat java.base/java.io.FileInputStream.<init>(FileInputStream.java:139)"
    );
    let _ = writeln!(
        err,
        "\tat macromedia.asc.embedding.Main.handleFile(Main.java:469)"
    );
    let _ = writeln!(
        err,
        "\tat macromedia.asc.embedding.Main.main(Main.java:364)"
    );
}

pub(crate) fn flush_sink(
    sink: &str,
    log_writer: &mut Option<std::io::BufWriter<std::fs::File>>,
    err: &mut dyn std::fmt::Write,
) {
    match log_writer {
        Some(writer) => {
            use std::io::Write as _;
            let _ = writer.write_all(sink.as_bytes());
        }
        None => {
            let _ = write!(err, "{sink}");
        }
    }
}

pub(crate) fn summary(sink: &mut String, errors: usize) {
    let _ = writeln!(sink);
    if errors == 1 {
        let _ = writeln!(sink, "1 error found");
    } else {
        let _ = writeln!(sink, "{errors} errors found");
    }
}

/// Parse `-import` filespecs (`.abc` validated, `.as` parsed);
/// diagnostics append to `rows` in filespec order.
#[allow(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "Java endsWith(\".abc\") is case-sensitive"
)]
fn parse_imports(
    specs: &[String],
    defines: &[(String, String)],
    rows: &mut Vec<DiagRow>,
) -> Vec<Imported> {
    let mut imported: Vec<Imported> = Vec::new();
    for spec in specs {
        if spec.ends_with(".abc") {
            match std::fs::read(spec) {
                Ok(abc_bytes) => {
                    if abc::UnifiedAbc::decode(&abc_bytes).is_err() {
                        rows.push(DiagRow::unpositioned(
                            Some(1111),
                            format!("The file {spec} is not a valid ABC file."),
                        ));
                    } else {
                        imported.push(Imported {
                            display: spec.clone(),
                            text: String::new(),
                            program: None,
                            abc: Some(crate::asc::abc_import::harvest(&abc_bytes)),
                        });
                    }
                }
                Err(_) => rows.push(DiagRow::unpositioned(
                    Some(1063),
                    format!("Unable to open file: {spec}."),
                )),
            }
            continue;
        }
        match std::fs::read(spec) {
            Ok(import_bytes) => {
                let import_text = flex_compiler_core::decode_source_text(&import_bytes);
                match asc_frontend::parser::parse_all_with_defines(&import_text, defines) {
                    Ok(program) => {
                        push_checks(rows, &program, spec, &import_text);
                        imported.push(Imported {
                            display: spec.clone(),
                            text: import_text,
                            program: Some(program),
                            abc: None,
                        });
                    }
                    Err(errors) => {
                        push_parse_rows(rows, &errors, spec, &import_text);
                        imported.push(Imported {
                            display: spec.clone(),
                            text: import_text,
                            program: None,
                            abc: None,
                        });
                    }
                }
            }
            Err(_) => rows.push(DiagRow::unpositioned(
                Some(1063),
                format!("Unable to open file: {spec}."),
            )),
        }
    }

    imported
}

/// Parse `-in` filespecs; diagnostics append to `rows`.
fn parse_includes(
    specs: &[String],
    defines: &[(String, String)],
    rows: &mut Vec<DiagRow>,
) -> Vec<Included> {
    let mut included: Vec<Included> = Vec::new();
    for spec in specs {
        let inc_text = std::fs::read(spec).map_or_else(
            |_| String::new(),
            |b| flex_compiler_core::decode_source_text(&b),
        );
        let program = match asc_frontend::parser::parse_all_with_defines(&inc_text, defines) {
            Ok(program) => {
                push_checks(rows, &program, spec, &inc_text);
                Some(program)
            }
            Err(errors) => {
                push_parse_rows(rows, &errors, spec, &inc_text);
                None
            }
        };
        included.push((spec.clone(), inc_text, program));
    }

    included
}

/// Compile one filespec with the flag snapshot taken at its token.
/// `display` is the trimmed argv token; `ext` its `.as`/`.es`/`.js`
/// suffix (or `""`).
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "one filespec pipeline in Main.handleFile order"
)]
pub fn compile_file(
    display: &str,
    ext: &str,
    flags: &Flags,
    _out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> Flow {
    let path = Path::new(display);
    if !path.exists() {
        let _ = writeln!(err, "Unable to open file: {display}");
        return Flow::Continue;
    }
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            let reason = if path.is_dir() {
                "Is a directory".to_string()
            } else {
                error.to_string()
            };
            fnf_crash(display, &reason, err);
            return Flow::Stop(1);
        }
    };
    let text = flex_compiler_core::decode_source_text(&bytes);
    let pathspec = outputs::canonical_parent(path);
    let file_name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let scriptname: String = file_name
        .chars()
        .take(
            file_name
                .chars()
                .count()
                .saturating_sub(ext.chars().count()),
        )
        .collect();

    // `-log` redirect: summaries go to the log file, diagnostics
    // stay on the real stderr (the handler captured it first).
    let mut sink = String::new();
    let mut log_writer: Option<std::io::BufWriter<std::fs::File>> = None;
    if flags.log {
        let stem_len = display.len().saturating_sub(ext.len());
        let log_display = format!("{}.log", &display[..stem_len]);
        let _ = writeln!(err, "Logging to {log_display}");
        if let Ok(file) = std::fs::File::create(&log_display) {
            log_writer = Some(std::io::BufWriter::new(file));
        }
    }

    // `-in` existence is checked in handleFile, before any compile.
    for spec in &flags.include_filespecs {
        if !Path::new(spec).exists() {
            let _ = writeln!(sink, "File not found");
            flush_sink(&sink, &mut log_writer, err);
            return Flow::Continue;
        }
    }

    let defines = flags.defines();
    let mut rows: Vec<DiagRow> = Vec::new();
    let imported = parse_imports(&flags.import_filespecs, &defines, &mut rows);

    // Main program, then includes (reference parse order).
    let main_program = match asc_frontend::parser::parse_all_with_defines(&text, &defines) {
        Ok(program) => {
            push_checks(&mut rows, &program, display, &text);
            Some(program)
        }
        Err(errors) => {
            push_parse_rows(&mut rows, &errors, display, &text);
            None
        }
    };
    let included = parse_includes(&flags.include_filespecs, &defines, &mut rows);

    if !rows.is_empty() {
        for row in &rows {
            render(row, flags.sanity_mode, err);
        }
        summary(&mut sink, rows.len());
        flush_sink(&sink, &mut log_writer, err);
        return Flow::Continue;
    }
    let Some(main_program) = main_program else {
        flush_sink(&sink, &mut log_writer, err);
        return Flow::Continue;
    };

    let outcome = resolve_all(display, &text, flags, &imported, &included, &main_program);
    if !outcome.error_rows.is_empty() {
        for row in &outcome.error_rows {
            render(row, flags.sanity_mode, err);
        }
        summary(&mut sink, outcome.error_rows.len());
        flush_sink(&sink, &mut log_writer, err);
        return Flow::Continue;
    }
    if flags.lint_mode && !outcome.lint_rows.is_empty() {
        render_coach(&outcome.lint_rows, err);
        if !flags.sanity_mode {
            // `LintEvaluator` also writes `{script}_warnings.txt`
            // (name = display up to the first `.`), relative to cwd.
            let stem = match display.find('.') {
                Some(dot) => &display[..dot],
                None => display,
            };
            let _ = std::fs::write(
                format!("{stem}_warnings.txt"),
                crate::asc::report::coach_text(&outcome.lint_rows),
            );
        }
    }

    // Merged program for output (includes spliced before main).
    let mut statements: Vec<asc_frontend::ast::Stmt> = Vec::new();
    for (_, _, program) in &included {
        if let Some(program) = program {
            statements.extend(program.statements.clone());
        }
    }
    statements.extend(main_program.statements.clone());
    let merged = Program {
        packages: main_program.packages.clone(),
        statements,
        span: main_program.span,
    };

    let doc_units = crate::asc::doc::units_for(&included, display, &text, &main_program);

    let out_dir = Path::new(&pathspec);
    crate::asc::emit::emit_outputs(
        &scriptname,
        &file_name,
        out_dir,
        flags,
        &merged,
        &doc_units,
        &mut sink,
        &mut log_writer,
        err,
    )
}
