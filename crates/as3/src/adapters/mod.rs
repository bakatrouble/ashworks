//! Language adapters hosted in `flex-as3`: the ASC,
//! MXML, and CSS sub-compilers plus their shared generated-code
//! helpers. Each adapter is a [`ash_resolve::api::SubCompiler`]
//! in the matching [`ash_resolve::CompilerSlot`], wired in
//! `WebTierAPI` order by the `flex-compiler` orchestration.
//!
//! The FXG/i18n/SWC/XFL adapters remain in `flex-driver`; the
//! shared generate tail lives in [`crate::asc_lower`], and
//! common helpers (failure construction, parse memo) in
//! `ash_resolve::adapter_support`.

use std::sync::Arc;

use ash_asc_parser::AscCode;
use ash_prelink::diag::{DiagnosticBlock, join_blocks};
use ash_resolve::cache_hash::Hash64;
use ash_resolve::{CompileError, ReportedRecord, Source, Stage};

pub(crate) use ash_resolve::adapter_support::{
    ParseMemo, dotted, fail, fail_kind, file_stem, memo_text_key,
};

mod asc;
mod bindings;
mod css;
mod css_checks;
mod css_generate;
mod css_parse1;
pub mod embed;
pub(crate) mod embed_source;
mod embed_source_fonts;
mod external_xml;
mod gen_errors;
pub(crate) mod gen_imports;
mod gen_includes;
mod gen_root_line;
mod gen_scripts;
mod mxml;
mod mxml_builder_checks;
mod mxml_halo;
mod mxml_model;
mod mxml_model_checks;
mod mxml_object_checks;
mod mxml_object_kinds;
mod mxml_script_src;
mod mxml_service_meta;
mod mxml_styles;
pub(super) mod mxml_styles_external;
mod mxml_syntax_checks;
mod mxml_validation;
mod mxml_vector_checks;
mod source_text;
mod states_checks;

pub use asc::{AscAdapter, included_file_paths, seed_factory_stubs};
pub use css::{CssAdapter, STANDARD_EXTERNS};
pub use embed_source::top_level_swf_loader_source;
pub use mxml::MxmlAdapter;
pub use mxml_model::{mxml_root_local, script_imports};

/// Parse ActionScript text or map the failure onto `stage`.
///
/// Recovery (`parse_all`): every syntax/lexical diagnostic in the file is
/// reported in reference order instead of bailing on the first, and the
/// failure carries pre-rendered reference blocks with the `Error:` count
/// as the exit code (the driver rule). Semantics live in `asc-frontend`;
/// this only wires the multi-error call and renders its diagnostics.
/// `CONFIG::name` define values (`-define` pairs; the `AscAdapter` path
/// passes the CLI set, other adapters the empty set).
/// ASC memo key: include-expanded text + define pairs, in order.
fn asc_memo_key(expanded: &str, defines: &[(String, String)]) -> u64 {
    let mut hash = Hash64::new("flex-asc-parse-memo-v1");
    hash.framed(expanded.as_bytes());
    hash.count(u64::try_from(defines.len()).unwrap_or(u64::MAX));
    for (name, value) in defines {
        hash.text(name);
        hash.text(value);
    }
    hash.finish()
}

fn parse_asc_with(
    source: &Source,
    stage: Stage,
    defines: &[(String, String)],
    memo: Option<&ParseMemo<ash_asc_parser::ast::Program>>,
) -> Result<Arc<ash_asc_parser::ast::Program>, CompileError> {
    parse_asc_with_expanded(source, stage, defines, memo).map(|(program, _, _)| program)
}

/// [`parse_asc_with`] plus the include-expanded text it parsed (the
/// `generate` stage renders frame metadata and ABC over that text).
type ExpandedParse = (
    Arc<ash_asc_parser::ast::Program>,
    String,
    Vec<asc::IncludeSegment>,
);

/// One ASC parse-phase diagnostic: position, message, and the typed
/// metadata needed to build a structured record next to the text block.
struct AscDiagnostic {
    offset: usize,
    line: u32,
    column: u32,
    message: String,
    code: AscCode,
    found: Option<char>,
}

impl AscDiagnostic {
    const fn untyped(offset: usize, line: u32, column: u32, message: String) -> Self {
        Self {
            offset,
            line,
            column,
            message,
            code: AscCode::Uncoded,
            found: None,
        }
    }

    fn code_id(&self) -> Option<String> {
        (self.code != AscCode::Uncoded).then(|| self.code.as_str().to_string())
    }

    fn label(&self) -> Option<String> {
        if self.code == AscCode::UnexpectedCharacter {
            self.found.map(|ch| format!("unexpected `{ch}`"))
        } else {
            None
        }
    }

    fn byte_span(&self) -> Option<(usize, usize)> {
        (self.offset != usize::MAX).then_some((self.offset, self.offset))
    }
}

fn parse_asc_with_expanded(
    source: &Source,
    stage: Stage,
    defines: &[(String, String)],
    memo: Option<&ParseMemo<ash_asc_parser::ast::Program>>,
) -> Result<ExpandedParse, CompileError> {
    let text =
        source_text::load_asc_text(source).map_err(|message| fail(source, stage, message))?;
    // Missing `include "file"` targets error on the original text (the
    // sibling expansion below leaves them in place and `parse_all` accepts
    // the directive, so without this they would stay silent). A missing
    // include suppresses `parse_all` diagnostics (probed: the reference
    // reports the open error plus its own cascade, never generic syntax
    // errors alongside).
    // Errors carry their expanded-text byte offset (`usize::MAX` for
    // missing-include diagnostics, which never land in a segment) so
    // include-origin failures render with their true file origin.
    let mut errors: Vec<AscDiagnostic> = Vec::new();
    if source.file_path.is_some() || std::path::Path::new(&source.name).exists() {
        errors.extend(
            source_text::include_diagnostics(source, &text)
                .into_iter()
                .map(|(line, column, message)| {
                    AscDiagnostic::untyped(usize::MAX, line, column, message)
                }),
        );
    }
    // `include "file";` pastes file text inline before parsing (the ASC
    // scanner behavior), so every stage sees the same expanded tree.
    let (expanded, segments, cycles) = asc::expand_includes_mapped(source, &text);
    // Include-trail re-entry (`Parser.java:4839-4845`) at the quote's
    // expanded offset, so segment mapping renders the true origin.
    errors.extend(asc::cycle_diagnostics(&expanded, &cycles).into_iter().map(
        |(offset, line, column, message)| AscDiagnostic::untyped(offset, line, column, message),
    ));
    let mut program: Option<Arc<ash_asc_parser::ast::Program>> = None;
    if errors.is_empty() {
        // In-compile memo: identical expanded text +
        // defines ⇒ identical tree; errors are never memoized
        // (an erroring parse aborts the compile at this stage).
        let key = memo.map(|_| asc_memo_key(&expanded, defines));
        if let (Some(memo), Some(key)) = (memo, key)
            && let Some(hit) = memo.get(key)
        {
            return Ok((hit, expanded, segments));
        }
        match ash_asc_parser::parser::parse_all_with_defines(&expanded, defines) {
            Ok(parsed) => {
                let rc = Arc::new(parsed);
                if let (Some(memo), Some(key)) = (memo, key) {
                    memo.insert(key, Arc::clone(&rc));
                }
                program = Some(rc);
            }
            Err(syntax) => {
                for error in syntax {
                    errors.push(AscDiagnostic {
                        offset: error.offset,
                        line: error.line,
                        column: error.column,
                        message: error.message,
                        code: error.code,
                        found: error.found,
                    });
                }
            }
        }
    }
    if errors.is_empty() {
        #[expect(
            clippy::expect_used,
            reason = "errors.is_empty() with no syntax errors implies the clean parse succeeded"
        )]
        return Ok((
            program.expect("clean parse has a program"),
            expanded,
            segments,
        ));
    }
    errors.sort_by_key(|e| (e.line, e.column));
    let path = embed::display_path(source);
    let (body, records) = render_asc_diagnostics(&errors, &expanded, &segments, &path);
    Err(CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body,
        errors: errors.len(),
        records,
    })
}

/// Render the text blocks and typed records for one ASC parse failure
/// (records mirror the block's header fields plus typed metadata).
fn render_asc_diagnostics(
    errors: &[AscDiagnostic],
    expanded: &str,
    segments: &[asc::IncludeSegment],
    path: &str,
) -> (String, Vec<ReportedRecord>) {
    // Expanded coordinates for excerpts (missing includes splice nothing,
    // so their positions match the original text line for line).
    let excerpt_lines: Vec<&str> = expanded.lines().collect();
    let mut blocks: Vec<DiagnosticBlock> = Vec::with_capacity(errors.len());
    for entry in errors {
        let code = entry.code_id();
        let label = entry.label();
        // Diagnostics inside included text render in the reference
        // generated-code form with the included file's coordinates
        // (`flex2/compiler/util/LocalLogger.java:571`, `checkPath`).
        if let Some((file, file_line, file_col)) =
            asc::include_origin(segments, expanded, entry.offset)
        {
            let message = format!(
                "{} [Generated code (use -keep to save): Path: {file}, Line: {file_line}, Column: {file_col}]",
                entry.message
            );
            let mut block = DiagnosticBlock::generated_code(path, message)
                .with_code_id(code)
                .with_found(entry.found);
            if let Some(label) = label {
                block = block.with_label(label);
            }
            blocks.push(block);
            continue;
        }
        let excerpt = excerpt_lines
            .get(entry.line.saturating_sub(1) as usize)
            .copied()
            .unwrap_or("");
        let mut block = DiagnosticBlock::asc_block(
            path,
            entry.line,
            entry.column,
            entry.message.clone(),
            excerpt,
        )
        .with_code_id(code)
        .with_found(entry.found);
        if let Some(label) = label {
            block = block.with_label(label);
        }
        if let Some((start, end)) = entry.byte_span() {
            block = block.with_span(start, end);
        }
        blocks.push(block);
    }
    join_blocks(&blocks)
}
