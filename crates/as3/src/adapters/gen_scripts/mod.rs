//! Generated-Script ASC analysis (`ImplementationCompiler.analyze*`):
//! resolver/flow diagnostics over the generated class filtered to
//! `<fx:Script>` embeds and remapped to MXML lines. Split from
//! `gen_errors` (generated-code parse errors) for the 400-line layout.

use ash_mxml::dom::Node;

use super::{embed, gen_errors::collect_scripts};
use ash_prelink::diag::{DiagnosticBlock, join_blocks, push_blocks};
use ash_resolve::{CompileError, ReportedCode, Source};

mod ctors;
pub(super) mod import_gate;
mod resolver;

pub(super) use import_gate::{
    is_external_family, path_family, provable_families, unresolved_import_package,
};

/// Inputs for [`check_generated_scripts`]: the MXML source plus its
/// generated AS3 text and parsed program.
#[derive(Clone, Copy)]
pub(crate) struct GeneratedScriptInput<'a> {
    pub(crate) source: &'a Source,
    pub(crate) text: &'a str,
    pub(crate) generated: &'a ash_mxml::r#gen::Generated,
    pub(crate) program: &'a ash_asc_parser::ast::Program,
    /// Compile source path fused into the resolution catalog,
    /// mirroring the ASC adapter (`adapters/asc/mod.rs`): a
    /// same-package sibling type used with no import resolves
    /// through `SourcePath.hasDefinition` (`CompilerAPI.java:
    /// 3398-3410`; `SourcePath.java:179-214`) exactly like an
    /// explicitly imported one does through the census seed.
    pub(crate) source_path: Option<&'a ash_resolve::SourcePath>,
    /// `-keep-generated-actionscript`: generated sources are parsed
    /// from text, so seed-import errors anchor at the root element
    /// line; AST-generated compiles anchor them position-free
    /// (`(-1)`, verified against the reference both ways).
    pub(crate) keep_generated: bool,
}

/// One Script segment in generated code: generated lines
/// `[gen_start, gen_start + lines)` map to MXML lines starting at
/// `mxml_start` (the script tag line; body segment `i` sits on MXML
/// line `mxml_start + i`, mirroring `gen_errors::remap_line`).
pub(super) struct ScriptSegment {
    gen_start: usize,
    lines: usize,
    mxml_start: u32,
}

/// Run the ASC resolver/flow checks over the generated program and
/// surface error diagnostics that land inside `<fx:Script>` embeds,
/// remapped to MXML lines (`ImplementationCompiler.analyze*` delegate
/// to `As3Compiler` over the generated AST,
/// `ImplementationCompiler.java:296-348`; the AST log adapter remaps
/// and de-duplicates, `AbstractSyntaxTreeLogAdapter.java:88-119`:
/// per (path, line) only the *last* message is remembered, so a
/// repeated diagnostic at the same line is suppressed unless a
/// different message intervened — the member-initializer double
/// evaluation (`ConstantEvaluator.java:2636` + `:3611`, already
/// duplicated by the resolver) collapses exactly like the reference).
/// Duplicate-definition diagnostics between Script members (across
/// blocks or within one block, `SyntaxTreeEvaluator` class-scope
/// binding over the merged generated AST,
/// `ImplementationCompiler.java:296-348`) surface like any other ASC
/// error at the later member's span; class/interface redefinitions
/// and import resolution stay with the driver. Lint-family warnings
/// surface the same way (remapped,
/// de-duplicated, suppressed when any error fires like the
/// reference Lint pass at `As3Compiler.java:792-811`).
pub(crate) fn check_generated_scripts(
    input: GeneratedScriptInput<'_>,
    symbols: &ash_resolve::SymbolTable,
    abc: &ash_resolve::resolve::AbcCache,
    strict: bool,
    strip_trace: bool,
    unit: &mut ash_resolve::CompilationUnit,
) -> Result<(), CompileError> {
    let Ok(doc) = ash_mxml::parser::parse(input.text) else {
        return Ok(());
    };
    let segments = script_segments(input.text, &input.generated.code, &doc.root);
    // No Script embeds and no bindings: the script diagnostics below
    // cannot surface (the generated-only read-only stores all
    // originate in binding reverses/initializers) — but generated
    // import resolution still runs: the reference resolves the
    // document's imports unconditionally (`InterfaceCompiler`
    // `resolveImportStatements`), so a script-less AIR document
    // against a stub airglobal still reports the missing AIR
    // packages. Thin catalogs filter those out in the render loop.
    // Multiple constructor definitions (`SyntaxTreeEvaluator.java:
    // 118-137`): the generated constructor is seen first; a second
    // constructor-shaped function (only reachable from `<Script/>`
    // code, which embeds after the generated constructor) errors
    // and pre-empts the ASC analysis diagnostics.
    if let Some(blocks) = ctors::multiple_constructor_blocks(&input, &segments) {
        let (body, records) = join_blocks(&blocks);
        return Err(CompileError::ReportedDiagnostics {
            source: input.source.name.clone(),
            errors: blocks.len(),
            body,
            records,
        });
    }
    render_script_diagnostics(
        &input,
        symbols,
        abc,
        strict,
        strip_trace,
        &segments,
        root_line(&doc),
        unit,
    )
}

/// Root element line for keep-generated seed-import anchors (`-1`
/// when the document has no usable root span).
fn root_line(doc: &ash_mxml::dom::Document) -> i32 {
    match &doc.root {
        Node::Application { tag, .. } if tag.line > 0 => {
            i32::try_from(tag.line).unwrap_or(i32::MAX)
        }
        _ => -1,
    }
}

/// `MultipleConstructorDefs` blocks for constructors after the
/// first whose name span lands inside a Script segment.
fn script_segments(text: &str, code: &str, root: &Node) -> Vec<ScriptSegment> {
    let mut scripts = Vec::new();
    collect_scripts(root, &mut scripts, false);
    let mut segments: Vec<ScriptSegment> = Vec::new();
    let mut cursor = 0usize;
    let mut source_cursor = 0usize;
    for (body, tag_line, in_private) in &scripts {
        if body.is_empty() {
            continue;
        }
        // Locate the embed occurrence: the templates insert Script
        // text verbatim at a line start, so prefer the first
        // line-anchored occurrence at/after the cursor (a plain
        // substring search misaligns tiny bodies like `s;`, which
        // occur inside earlier boilerplate identifiers).
        let anchored = {
            let mut search = cursor;
            let mut found = None;
            while let Some(rel) = code[search..].find(body.as_str()) {
                let at = search + rel;
                if at == 0 || code.as_bytes()[at - 1] == b'\n' {
                    found = Some(at);
                    break;
                }
                search = at + 1;
            }
            found
        };
        let Some(offset) =
            anchored.or_else(|| code[cursor..].find(body.as_str()).map(|rel| cursor + rel))
        else {
            continue;
        };
        cursor = offset + body.len();
        let gen_start = code[..offset].bytes().filter(|&b| b == b'\n').count() + 1;
        // MXML line of body segment 0: the verbatim body position in
        // the MXML source (the tag line alone is off when the CDATA
        // opener sits on a following line). CRLF sources embed the
        // LF-normalized body in generated code, so retry with the
        // CRLF form. Fall back to the tag line (the `remap_line`
        // rule) when the body is not verbatim in the source.
        let crlf_body = body.replace('\n', "\r\n");
        let found = text[source_cursor..]
            .find(body.as_str())
            .map(|at| (source_cursor + at, body.len()))
            .or_else(|| {
                text[source_cursor..]
                    .find(crlf_body.as_str())
                    .map(|at| (source_cursor + at, crlf_body.len()))
            });
        let (mxml_start, consumed) = match found {
            Some((at, matched_len)) => {
                let line = u32::try_from(text[..at].bytes().filter(|&b| b == b'\n').count() + 1)
                    .unwrap_or(*tag_line);
                (line, at + matched_len)
            }
            None => (*tag_line, source_cursor),
        };
        source_cursor = consumed.max(source_cursor);
        if !in_private {
            segments.push(ScriptSegment {
                gen_start,
                lines: body.split('\n').count(),
                mxml_start,
            });
        }
    }
    segments
}

/// Filter resolver diagnostics to the Script segments, remap them to
/// MXML lines, and apply the log-adapter last-message-per-line dedup.
#[expect(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    clippy::cognitive_complexity,
    reason = "diagnostic filtering/remapping pipeline over resolver-ordered diagnostics"
)]
fn render_script_diagnostics(
    input: &GeneratedScriptInput<'_>,
    symbols: &ash_resolve::SymbolTable,
    abc: &ash_resolve::resolve::AbcCache,
    strict: bool,
    strip_trace: bool,
    segments: &[ScriptSegment],
    root_anchor: i32,
    unit: &mut ash_resolve::CompilationUnit,
) -> Result<(), CompileError> {
    let (resolution, thin, provable) = resolver::run_generated_resolver(
        input.source,
        input.program,
        symbols,
        abc,
        strict,
        strip_trace,
        input.source_path,
    );
    let path = embed::display_path(input.source);
    let lines: Vec<&str> = input.text.lines().collect();
    let mut blocks: Vec<DiagnosticBlock> = Vec::new();
    let mut import_blocks: Vec<DiagnosticBlock> = Vec::new();
    let mut seen_import_pkgs: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut warning_blocks: Vec<DiagnosticBlock> = Vec::new();
    let mut last_by_line: std::collections::HashMap<u32, String> = std::collections::HashMap::new();
    let code_for = |code: ash_asc_parser::diag::AscCode| {
        if code == ash_asc_parser::diag::AscCode::Uncoded {
            ReportedCode::GeneratedCode.as_str().to_string()
        } else {
            code.as_str().to_string()
        }
    };
    for diag in &resolution.diagnostics {
        let is_error = diag.severity == ash_asc_semantics::semantics::Severity::Error;
        let is_lint_warning =
            diag.severity == ash_asc_semantics::semantics::Severity::Warning && diag.code.is_lint();
        if !is_error && !is_lint_warning {
            continue;
        }
        if thin
            && matches!(
                diag.code,
                ash_asc_parser::diag::AscCode::UnfoundProperty
                    | ash_asc_parser::diag::AscCode::UndefinedMethod
                    | ash_asc_parser::diag::AscCode::StrictUndefinedProperty
                    | ash_asc_parser::diag::AscCode::UnknownType
                    // Absence-based: stubs cannot prove no override slot.
                    | ash_asc_parser::diag::AscCode::OverrideNotFound
            )
        {
            continue;
        }
        let gen_line = usize::try_from(diag.span.line).unwrap_or(usize::MAX);
        let segment = segments
            .iter()
            .find(|s| gen_line >= s.gen_start && gen_line < s.gen_start + s.lines);
        // Generated-import resolution (`resolveImportStatements` against
        // the real SWC tables): with a full catalog, seed imports that
        // resolve nowhere (e.g. AIR packages absent from a stub
        // airglobal) are the reference's position-free
        // `{file}(-1): Error: Definition {pkg} could not be found.`
        // blocks. Script-segment imports keep the driver-resolved
        // path below; thin catalogs cannot prove absence.
        if diag.code == ash_asc_parser::diag::AscCode::UnresolvedImport {
            if thin || segment.is_some() {
                continue;
            }
            let Some(pkg) = unresolved_import_package(&diag.message) else {
                continue;
            };
            // Only external-prefix packages participate: source-path
            // imports keep their driver-resolved path (a generated
            // component import can be staged after generation).
            if !is_external_family(&pkg) || !provable.contains(path_family(&pkg)) {
                continue;
            }
            if seen_import_pkgs.insert(pkg.clone()) {
                let anchor = if input.keep_generated {
                    root_anchor
                } else {
                    -1
                };
                import_blocks.push(
                    DiagnosticBlock::error_line(
                        &path,
                        anchor,
                        format!("Definition {pkg} could not be found."),
                        &lines,
                    )
                    .with_code_id(Some(code_for(diag.code)))
                    .with_span(diag.span.offset, diag.span.end()),
                );
            }
            continue;
        }
        if matches!(
            diag.code,
            ash_asc_parser::diag::AscCode::DuplicateClassDefinition
                | ash_asc_parser::diag::AscCode::DuplicateInterfaceDefinition
        ) {
            continue;
        }
        let mxml_line = if let Some(segment) = segment {
            segment.mxml_start + u32::try_from(gen_line - segment.gen_start).unwrap_or(u32::MAX)
        } else if matches!(
            diag.code,
            ash_asc_parser::diag::AscCode::PropertyIsReadOnly
                | ash_asc_parser::diag::AscCode::InaccessiblePropertyReference
                | ash_asc_parser::diag::AscCode::AssignmentToConstVar
                | ash_asc_parser::diag::AscCode::AssignmentToDefinedFunction
                | ash_asc_parser::diag::AscCode::AssignmentToDefinedClass
                | ash_asc_parser::diag::AscCode::StrictUndefinedProperty
                | ash_asc_parser::diag::AscCode::UndefinedMethod
                | ash_asc_parser::diag::AscCode::InaccessibleMethodReference
        ) {
            // Generated-only stores/loads: owning element line via the
            // compile-only line map (`AbstractSyntaxTreeLogAdapter.java:88-119`).
            let Ok(gen_line_u32) = u32::try_from(gen_line) else {
                continue;
            };
            let Some(mapped) =
                super::gen_errors::remap_line(input.text, input.generated, gen_line_u32)
            else {
                continue;
            };
            mapped
        } else {
            continue;
        };
        let message = diag.message.split(" [at ").next().unwrap_or(&diag.message);
        if last_by_line
            .get(&mxml_line)
            .is_some_and(|last| last == message)
        {
            continue;
        }
        last_by_line.insert(mxml_line, message.to_string());
        if is_error {
            blocks.push(
                DiagnosticBlock::error_line(
                    &path,
                    i32::try_from(mxml_line).unwrap_or(i32::MAX),
                    message,
                    &lines,
                )
                .with_code_id(Some(code_for(diag.code)))
                .with_span(diag.span.offset, diag.span.end()),
            );
        } else {
            warning_blocks.push(
                DiagnosticBlock::generic(
                    &path,
                    i32::try_from(mxml_line).unwrap_or(i32::MAX),
                    true,
                    message,
                    &lines,
                )
                .with_code_id(Some(code_for(diag.code)))
                .with_span(diag.span.offset, diag.span.end()),
            );
        }
    }
    // Workflow gating: generated-import resolution failures are
    // parse1-shaped — the reference skips the unit's later analysis
    // passes, so only the import blocks surface (an AIR compile
    // against a stub airglobal reports the missing packages, not
    // cascaded possibly-undefined uses through the broken imports).
    if !import_blocks.is_empty() {
        let errors = import_blocks.len();
        let (body, records) = join_blocks(&import_blocks);
        return Err(CompileError::ReportedDiagnostics {
            source: input.source.name.clone(),
            body,
            errors,
            records,
        });
    }
    if blocks.is_empty() {
        // The Lint pass runs only with a clean ConstantEvaluator pass
        // (`As3Compiler.java:792-811`): warnings surface only if no error fired.
        push_blocks(&mut unit.diags, warning_blocks);
        return Ok(());
    }
    let (body, records) = join_blocks(&blocks);
    Err(CompileError::ReportedDiagnostics {
        source: input.source.name.clone(),
        body,
        errors: blocks.len(),
        records,
    })
}
