//! Language adapters hosted in `flex-as3` (FLEX-289): the ASC,
//! MXML, and CSS sub-compilers plus their shared generated-code
//! helpers. Each adapter is a [`flex_resolve::api::SubCompiler`]
//! in the matching [`flex_resolve::CompilerSlot`], wired in
//! `WebTierAPI` order by the `flex-compiler` orchestration.
//!
//! The FXG/i18n/SWC/XFL adapters remain in `flex-driver`; the
//! shared generate tail lives in [`crate::asc_lower`], and
//! common helpers (failure construction, parse memo) in
//! `flex_resolve::adapter_support`.

use std::sync::Arc;

use flex_resolve::cache_hash::Hash64;
use flex_resolve::{CompileError, Source, Stage};

pub use flex_prelink::report;
pub(crate) use flex_resolve::adapter_support::{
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
mod mxml_vector_checks;
mod source_text;
mod states_checks;

pub use asc::{AscAdapter, included_file_paths, seed_factory_stubs};
pub use css::{CssAdapter, STANDARD_EXTERNS};
pub use embed_source::top_level_swf_loader_source;
pub use mxml::MxmlAdapter;
pub use mxml_model::{derive_mxml_class, derive_mxml_class_in, mxml_root_local, script_imports};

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
    memo: Option<&ParseMemo<asc_frontend::ast::Program>>,
) -> Result<Arc<asc_frontend::ast::Program>, CompileError> {
    parse_asc_with_expanded(source, stage, defines, memo).map(|(program, _, _)| program)
}

/// [`parse_asc_with`] plus the include-expanded text it parsed (the
/// `generate` stage renders frame metadata and ABC over that text).
type ExpandedParse = (
    Arc<asc_frontend::ast::Program>,
    String,
    Vec<asc::IncludeSegment>,
);

fn parse_asc_with_expanded(
    source: &Source,
    stage: Stage,
    defines: &[(String, String)],
    memo: Option<&ParseMemo<asc_frontend::ast::Program>>,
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
    let mut errors: Vec<(usize, u32, u32, String)> = Vec::new();
    if source.file_path.is_some() || std::path::Path::new(&source.name).exists() {
        errors.extend(
            source_text::include_diagnostics(source, &text)
                .into_iter()
                .map(|(line, column, message)| (usize::MAX, line, column, message)),
        );
    }
    // `include "file";` pastes file text inline before parsing (the ASC
    // scanner behavior), so every stage sees the same expanded tree.
    let (expanded, segments, cycles) = asc::expand_includes_mapped(source, &text);
    // Include-trail re-entry (`Parser.java:4839-4845`) at the quote's
    // expanded offset, so segment mapping renders the true origin.
    errors.extend(asc::cycle_diagnostics(&expanded, &cycles));
    let mut program: Option<Arc<asc_frontend::ast::Program>> = None;
    if errors.is_empty() {
        // In-compile memo (slice 6): identical expanded text +
        // defines ⇒ identical tree; errors are never memoized
        // (an erroring parse aborts the compile at this stage).
        let key = memo.map(|_| asc_memo_key(&expanded, defines));
        if let (Some(memo), Some(key)) = (memo, key)
            && let Some(hit) = memo.get(key)
        {
            return Ok((hit, expanded, segments));
        }
        match asc_frontend::parser::parse_all_with_defines(&expanded, defines) {
            Ok(parsed) => {
                let rc = Arc::new(parsed);
                if let (Some(memo), Some(key)) = (memo, key) {
                    memo.insert(key, Arc::clone(&rc));
                }
                program = Some(rc);
            }
            Err(syntax) => {
                for error in syntax {
                    errors.push((error.offset, error.line, error.column, error.message));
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
    errors.sort_by_key(|(_, line, column, _)| (*line, *column));
    let path = embed::display_path(source);
    // Expanded coordinates for excerpts (missing includes splice nothing,
    // so their positions match the original text line for line).
    let excerpt_lines: Vec<&str> = expanded.lines().collect();
    let mut blocks = Vec::with_capacity(errors.len());
    for (offset, line, column, message) in &errors {
        // Diagnostics inside included text render in the reference
        // generated-code form with the included file's coordinates
        // (`flex2/compiler/util/LocalLogger.java:571`, `checkPath`).
        if let Some((file, file_line, file_col)) =
            asc::include_origin(&segments, &expanded, *offset)
        {
            blocks.push(format!(
                "{path}\n\nError: {message} [Generated code (use -keep to save): Path: {file}, Line: {file_line}, Column: {file_col}]\n"
            ));
            continue;
        }
        let excerpt = excerpt_lines
            .get(line.saturating_sub(1) as usize)
            .copied()
            .unwrap_or("");
        blocks.push(report::asc_block(&path, *line, *column, message, excerpt));
    }
    Err(CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body: report::join_blocks(&blocks),
        errors: errors.len(),
    })
}
