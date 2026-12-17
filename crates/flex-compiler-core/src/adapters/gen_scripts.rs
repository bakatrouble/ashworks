//! Generated-Script ASC analysis (`ImplementationCompiler.analyze*`):
//! resolver/flow diagnostics over the generated class filtered to
//! `<fx:Script>` embeds and remapped to MXML lines. Split from
//! `gen_errors` (generated-code parse errors) for the 400-line layout.

use flex_mxml::dom::Node;

use super::gen_errors::collect_scripts;
use super::{embed, report};
use crate::{CompileError, Source};

/// Inputs for [`check_generated_scripts`]: the MXML source plus its
/// generated AS3 text and parsed program.
#[derive(Clone, Copy)]
pub(crate) struct GeneratedScriptInput<'a> {
    pub(crate) source: &'a Source,
    pub(crate) text: &'a str,
    pub(crate) generated: &'a flex_mxml::r#gen::Generated,
    pub(crate) program: &'a asc_frontend::ast::Program,
    /// Compile source path fused into the resolution catalog,
    /// mirroring the ASC adapter (`adapters/asc/mod.rs`): a
    /// same-package sibling type used with no import resolves
    /// through `SourcePath.hasDefinition` (`CompilerAPI.java:
    /// 3398-3410`; `SourcePath.java:179-214`) exactly like an
    /// explicitly imported one does through the census seed.
    pub(crate) source_path: Option<&'a crate::SourcePath>,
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
struct ScriptSegment {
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
    symbols: &crate::SymbolTable,
    abc: &crate::resolve::AbcCache,
    strict: bool,
    strip_trace: bool,
    unit: &mut crate::CompilationUnit,
) -> Result<(), CompileError> {
    let Ok(doc) = flex_mxml::parser::parse(input.text) else {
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
    if let Some(blocks) = multiple_constructor_blocks(&input, &segments) {
        return Err(CompileError::ReportedDiagnostics {
            source: input.source.name.clone(),
            errors: blocks.len(),
            body: report::join_blocks(&blocks),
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
fn root_line(doc: &flex_mxml::dom::Document) -> i32 {
    match &doc.root {
        flex_mxml::dom::Node::Application { tag, .. } if tag.line > 0 => {
            i32::try_from(tag.line).unwrap_or(i32::MAX)
        }
        _ => -1,
    }
}

/// `MultipleConstructorDefs` blocks for constructors after the
/// first whose name span lands inside a Script segment.
fn multiple_constructor_blocks(
    input: &GeneratedScriptInput<'_>,
    segments: &[ScriptSegment],
) -> Option<Vec<String>> {
    use asc_frontend::ast::{PackageItem, Stmt};
    let mut blocks = Vec::new();
    let path = embed::display_path(input.source);
    let lines: Vec<&str> = input.text.lines().collect();
    for pkg in &input.program.packages {
        for item in &pkg.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            let Stmt::Class(class) = stmt.as_ref() else {
                continue;
            };
            let mut seen_constructor = false;
            for member in &class.members {
                let Stmt::Function(f) = member else { continue };
                if f.name.as_deref() != Some(class.name.as_str()) {
                    continue;
                }
                if !seen_constructor {
                    seen_constructor = true;
                    continue;
                }
                let gen_line =
                    usize::try_from(f.name_span.unwrap_or(f.span).line).unwrap_or(usize::MAX);
                let Some(segment) = segments
                    .iter()
                    .find(|s| gen_line >= s.gen_start && gen_line < s.gen_start + s.lines)
                else {
                    continue;
                };
                let mxml_line = segment.mxml_start
                    + u32::try_from(gen_line - segment.gen_start).unwrap_or(u32::MAX);
                // Flex `CompilerMessage` formatting (single space),
                // unlike the two-space ASC diagnostic format.
                blocks.push(report::generic(
                    &path,
                    i32::try_from(mxml_line).unwrap_or(i32::MAX),
                    false,
                    "Multiple constructor definitions found. Constructor may not be defined in <Script/> code.",
                    &lines,
                ));
            }
        }
    }
    (!blocks.is_empty()).then_some(blocks)
}

/// Script-embed segments of the generated code, in document order.
/// Bodies inside `<fx:Private>` never reach the reference generated
/// class (the scanner skips everything between the Private elements,
/// `MxmlScanner.java:300-313`), so they produce no segment and no
/// diagnostic ever surfaces for them; the body still advances both
/// search cursors so a later identical public body matches its own
/// generated occurrence.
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

/// Top-level package families (`flash`, `mx`, `spark`, …) the catalog
/// proves resolvable: at least one definition under the family whose
/// source is a real (on-disk) `.swc` file. This is the
/// import-resolution provability gate: hermetic provisions mark stub
/// definitions with the literal source `framework.swc` (not a file),
/// and partial real catalogs (a lone custom library SWC, no
/// playerglobal/framework globals) cannot prove a missing framework
/// or player package absent either. Only a catalog seeded from the
/// actual globals SWCs (production staging) proves absence.
pub(crate) fn provable_families(symbols: &crate::SymbolTable) -> std::collections::HashSet<String> {
    let mut families = std::collections::HashSet::new();
    for (qname, source) in &symbols.definitions {
        if source.to_ascii_lowercase().ends_with(".swc") && std::path::Path::new(source).is_file() {
            let family = qname
                .split(['.', ':'])
                .next()
                .unwrap_or_default()
                .to_string();
            if !family.is_empty() {
                families.insert(family);
            }
        }
    }
    families
}

/// Top-level family of a package/definition path (`flash.data` →
/// `flash`).
pub(crate) fn path_family(path: &str) -> &str {
    path.split('.').next().unwrap_or(path)
}

/// Whether a package sits under an external prefix
/// (`asc-frontend` `EXTERNAL_PREFIXES`: `flash.`, `mx.`, `spark.`,
/// `fl.`, `air.`, `__AS3__.` — the packages resolved from the loaded
/// globals/framework SWCs rather than the source path). Only these
/// are subject to the provability gate: a non-external import
/// (`import a.B;`) resolves against the source path alone, so its
/// absence is always provable.
pub(crate) fn is_external_family(pkg: &str) -> bool {
    matches!(
        path_family(pkg),
        "flash" | "mx" | "spark" | "fl" | "air" | "__AS3__"
    )
}

/// Run the resolver over the generated program against the catalog.
/// The second result is the thin-catalog flag: with no SWC-seeded
/// definitions the catalog cannot answer framework/player name
/// resolution, so name-resolution diagnostics stay silent (the ASC
/// adapter takes the same thin path for generated factories). The
/// third is [`provable_families`] for the import blocks.
fn run_generated_resolver(
    source: &Source,
    program: &asc_frontend::ast::Program,
    symbols: &crate::SymbolTable,
    abc: &crate::resolve::AbcCache,
    strict: bool,
    strip_trace: bool,
    source_path: Option<&crate::SourcePath>,
) -> (
    asc_frontend::semantics::Resolution,
    bool,
    std::collections::HashSet<String>,
) {
    // Under omit-trace the reference drops bare `trace(...)`
    // statements before analysis (`NodeFactory.callExpression`
    // with `omitTrace`), so Script trace arguments stay silent.
    let mut stripped;
    let program = if strip_trace {
        stripped = program.clone();
        super::asc::strip_trace::strip_trace_statements(&mut stripped);
        &stripped
    } else {
        program
    };
    let mut resolver = asc_frontend::semantics::Resolver::new();
    resolver.set_strict(strict);
    // Generated classes wildcard-import the player/framework packages;
    // the reference ASC resolves those against the real package
    // tables, so bare script loads must consult the catalog instead
    // of the open-world wildcard shortcut.
    resolver.set_wildcard_strict(true);
    resolver.set_generated(true);
    resolver.add_source(&source.name, program);
    // Thin configs (no SWC seeds, hermetic driver tests) provision
    // the same factory stubs as the ASC adapter (`adapters/asc/
    // symbols.rs`): catalog-completeness diagnostics stay silent
    // there, exactly like the plain-AS path — the reference resolves
    // them against the real SWC context. Coercion and
    // inherited-conflict diagnostics still surface.
    let augmented = super::asc::augmented_symbols(symbols);
    let has_swc_seeds = symbols
        .definitions
        .values()
        .any(|source| source.to_ascii_lowercase().ends_with(".swc"));
    let thin = !has_swc_seeds;
    let catalog_symbols = augmented.as_ref().unwrap_or(symbols);
    let catalog = crate::resolve::SymbolCatalog::with_source_path(catalog_symbols, source_path);
    let tables = crate::resolve::AbcMemberTables::new(catalog_symbols, abc);
    let resolution = resolver.finish_with_catalog(Some(&catalog), Some(&tables));
    (resolution, thin, provable_families(symbols))
}

/// Filter resolver diagnostics to the Script segments, remap them to
/// MXML lines, and apply the log-adapter last-message-per-line dedup.
#[allow(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    clippy::cognitive_complexity,
    reason = "diagnostic filtering/remapping pipeline over resolver-ordered diagnostics"
)]
fn render_script_diagnostics(
    input: &GeneratedScriptInput<'_>,
    symbols: &crate::SymbolTable,
    abc: &crate::resolve::AbcCache,
    strict: bool,
    strip_trace: bool,
    segments: &[ScriptSegment],
    root_anchor: i32,
    unit: &mut crate::CompilationUnit,
) -> Result<(), CompileError> {
    let (resolution, thin, provable) = run_generated_resolver(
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
    let mut blocks: Vec<String> = Vec::new();
    let mut import_blocks: Vec<String> = Vec::new();
    let mut seen_import_pkgs: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut warning_blocks: Vec<String> = Vec::new();
    let mut last_by_line: std::collections::HashMap<u32, String> = std::collections::HashMap::new();
    for diag in &resolution.diagnostics {
        let is_error = diag.severity == asc_frontend::semantics::Severity::Error;
        let is_lint_warning =
            diag.severity == asc_frontend::semantics::Severity::Warning && diag.code.is_lint();
        if !is_error && !is_lint_warning {
            continue;
        }
        if thin
            && matches!(
                diag.code,
                asc_frontend::diag::AscCode::UnfoundProperty
                    | asc_frontend::diag::AscCode::UndefinedMethod
                    | asc_frontend::diag::AscCode::StrictUndefinedProperty
                    | asc_frontend::diag::AscCode::UnknownType
                    // Absence-based: stubs cannot prove no override slot.
                    | asc_frontend::diag::AscCode::OverrideNotFound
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
        if diag.code == asc_frontend::diag::AscCode::UnresolvedImport {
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
                import_blocks.push(report::error_line(
                    &path,
                    anchor,
                    &format!("Definition {pkg} could not be found."),
                    &lines,
                ));
            }
            continue;
        }
        if matches!(
            diag.code,
            asc_frontend::diag::AscCode::DuplicateClassDefinition
                | asc_frontend::diag::AscCode::DuplicateInterfaceDefinition
        ) {
            continue;
        }
        let mxml_line = if let Some(segment) = segment {
            segment.mxml_start + u32::try_from(gen_line - segment.gen_start).unwrap_or(u32::MAX)
        } else if matches!(
            diag.code,
            asc_frontend::diag::AscCode::PropertyIsReadOnly
                | asc_frontend::diag::AscCode::InaccessiblePropertyReference
                | asc_frontend::diag::AscCode::AssignmentToConstVar
                | asc_frontend::diag::AscCode::AssignmentToDefinedFunction
                | asc_frontend::diag::AscCode::AssignmentToDefinedClass
                | asc_frontend::diag::AscCode::StrictUndefinedProperty
                | asc_frontend::diag::AscCode::UndefinedMethod
                | asc_frontend::diag::AscCode::InaccessibleMethodReference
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
            blocks.push(report::error_line(
                &path,
                i32::try_from(mxml_line).unwrap_or(i32::MAX),
                message,
                &lines,
            ));
        } else {
            warning_blocks.push(report::generic(
                &path,
                i32::try_from(mxml_line).unwrap_or(i32::MAX),
                true,
                message,
                &lines,
            ));
        }
    }
    // Workflow gating: generated-import resolution failures are
    // parse1-shaped — the reference skips the unit's later analysis
    // passes, so only the import blocks surface (an AIR compile
    // against a stub airglobal reports the missing packages, not
    // cascaded possibly-undefined uses through the broken imports).
    if !import_blocks.is_empty() {
        let errors = import_blocks.len();
        return Err(CompileError::ReportedDiagnostics {
            source: input.source.name.clone(),
            body: report::join_blocks(&import_blocks),
            errors,
        });
    }
    if blocks.is_empty() {
        // The Lint pass runs only with a clean ConstantEvaluator pass
        // (`As3Compiler.java:792-811`): warnings surface only if no error fired.
        unit.diagnostics.extend(warning_blocks);
        return Ok(());
    }
    Err(CompileError::ReportedDiagnostics {
        source: input.source.name.clone(),
        body: report::join_blocks(&blocks),
        errors: blocks.len(),
    })
}

/// Package/definition name out of an `unresolved import \`…\`` resolver
/// message (wildcard `.*` stripped, matching the reference's
/// `Definition {pkg} could not be found.` naming).
pub(crate) fn unresolved_import_package(message: &str) -> Option<String> {
    let start = message.find('`')? + 1;
    let end = message[start..].find('`')? + start;
    Some(
        message[start..end]
            .strip_suffix(".*")
            .unwrap_or(&message[start..end])
            .to_string(),
    )
}
