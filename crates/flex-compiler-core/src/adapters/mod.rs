//! Real sub-compiler adapters: `asc` / `mxml` / `css` / `swc`.
//!
//! Java counterparts: `flex2.compiler.as3.As3Compiler` (+ the eight
//! `ImplementationCompiler` extension passes), `flex2.compiler.mxml.MxmlCompiler`
//! (`ImplementationCompiler` + Velocity `ClassDef.vm`), `flex2.compiler.css.CssCompiler`
//! (`StyleDef.vm` / `StyleModule.vm`), `flex2.compiler.as3.AbcCompiler`
//! (ABC passthrough). Each adapter below is a [`crate::SubCompiler`]
//! in the matching [`crate::CompilerSlot`], wired in `WebTierAPI` order.
//!
//! Thin boundaries (sibling APIs not yet public — see doc gaps):
//!
//! * asc → flex-as3: [`lower_asc_program`] maps the `asc-frontend` tree onto
//!   the `flex-as3` mini AST (names, packages, bases, imports, class-level
//!   metadata); [`lower_full`] (via `flex-as3` real lowering) adds every
//!   member with its type, modifiers, re-collected metadata and
//!   initializer, so all eight passes run over real declarations and
//!   their rewrites reach ABC through [`rewrite_program`].
//! * MXML component-tag → QName mapping (`component_class` in `flex-mxml`)
//!   stays private, so MXML `parse1` records explicit `Script` imports only
//!   (no wildcard specs); `generate` recomputes the per-use list over the
//!   generated AS3 (component refs + embedded script bodies).
//! * `generate` stores real ABC bytes (via [`crate::abc_emit`] over the
//!   `abc` emitter) in [`crate::CompilationUnit::bytes`], keeping the
//!   ActionScript render in [`crate::CompilationUnit::generated_text`] for
//!   diagnostics. A unit that cannot emit is a `Generate` error — the old
//!   UTF-8-text-as-payload shortcut is gone, so the linker's
//!   `minimal_abc_bytes` empty-fallback never fires for driver output.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::Mutex;

use crate::cache_hash::Hash64;
use crate::{CompileError, Source, Stage, SubCompilerFailureKind};

mod asc;
mod asc_lower;
mod bindings;
mod css;
mod css_checks;
mod embed;
mod embed_skin;
mod embed_source;
mod external_chains;
mod external_xml;
mod fxg;
mod gen_errors;
mod gen_imports;
mod gen_includes;
mod gen_scripts;
mod i18n;
mod mxml;
mod mxml_builder_checks;
mod mxml_class;
mod mxml_halo;
mod mxml_model;
mod mxml_model_checks;
mod mxml_object_checks;
mod mxml_object_kinds;
mod mxml_script_src;
mod mxml_service_meta;
mod mxml_styles;
mod mxml_syntax_checks;
mod mxml_vector_checks;
pub mod report;
mod source_text;
mod states_checks;
mod swc;
pub mod xfl;

pub use asc::{AscAdapter, seed_factory_stubs};
pub use asc_lower::{lower_asc_program, lower_full, rewrite_program};
pub use css::{CssAdapter, STANDARD_EXTERNS};
pub use embed_source::top_level_swf_loader_source;
pub use fxg::FxgAdapter;
pub use i18n::{
    I18nAdapter, PropEntry, PropValue, bundle_class_name, bundle_package, bundle_short_name,
    emit_bundle_source, emit_bundle_source_typed, escape_as_string, parse_properties,
    parse_properties_detailed,
};
pub use mxml::MxmlAdapter;
pub use mxml_model::{derive_mxml_class, derive_mxml_class_in, mxml_root_local, script_imports};
pub use swc::{SwcAdapter, load_bytes};

fn fail(source: &Source, stage: Stage, message: String) -> CompileError {
    fail_kind(source, stage, message, SubCompilerFailureKind::Other)
}

fn fail_kind(
    source: &Source,
    stage: Stage,
    message: String,
    kind: SubCompilerFailureKind,
) -> CompileError {
    CompileError::SubCompilerFailed {
        stage,
        source: source.name.clone(),
        message,
        kind,
    }
}
/// Parse ActionScript text or map the failure onto `stage`.
///
/// Recovery (`parse_all`): every syntax/lexical diagnostic in the file is
/// reported in reference order instead of bailing on the first, and the
/// failure carries pre-rendered reference blocks with the `Error:` count
/// as the exit code (the driver rule). Semantics live in `asc-frontend`;
/// this only wires the multi-error call and renders its diagnostics.
/// `CONFIG::name` define values (`-define` pairs; the `AscAdapter` path
/// passes the CLI set, other adapters the empty set).
/// In-compile parse memo (slice 6): adapter-owned, keyed by
/// content hashes of the exact texts+options parsed, so a hit
/// is the identical tree a fresh parse would produce. Bounded
/// FIFO; sits below the cross-run cache gates.
pub(crate) struct ParseMemo<V> {
    inner: Mutex<ParseMemoInner<V>>,
}

struct ParseMemoInner<V> {
    map: HashMap<u64, Arc<V>>,
    order: VecDeque<u64>,
    hits: u64,
    misses: u64,
}

const PARSE_MEMO_CAP: usize = 128;

impl<V> ParseMemo<V> {
    pub(crate) fn new() -> Self {
        ParseMemo {
            inner: Mutex::new(ParseMemoInner {
                map: HashMap::new(),
                order: VecDeque::new(),
                hits: 0,
                misses: 0,
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ParseMemoInner<V>> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn get(&self, key: u64) -> Option<Arc<V>> {
        let mut inner = self.lock();
        let hit = inner.map.get(&key).map(Arc::clone);
        match &hit {
            Some(_) => inner.hits += 1,
            None => inner.misses += 1,
        }
        hit
    }

    pub(crate) fn insert(&self, key: u64, value: Arc<V>) {
        let mut inner = self.lock();
        if !inner.map.contains_key(&key) {
            if inner.order.len() >= PARSE_MEMO_CAP
                && let Some(oldest) = inner.order.pop_front()
            {
                inner.map.remove(&oldest);
            }
            inner.order.push_back(key);
        }
        inner.map.insert(key, value);
    }

    /// `(hits, misses)` since construction (test/diagnostic seam).
    pub(crate) fn stats(&self) -> (u64, u64) {
        let inner = self.lock();
        (inner.hits, inner.misses)
    }
}

impl<V> std::fmt::Debug for ParseMemo<V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.lock();
        f.debug_struct("ParseMemo")
            .field("entries", &inner.map.len())
            .field("hits", &inner.hits)
            .field("misses", &inner.misses)
            .finish()
    }
}

impl<V> Default for ParseMemo<V> {
    fn default() -> Self {
        ParseMemo::new()
    }
}

/// Content-keyed memo key over one text plus option bytes.
pub(crate) fn memo_text_key(text: &str, extra: &[u8]) -> u64 {
    let mut hash = Hash64::new("flex-parse-memo-v1");
    hash.framed(text.as_bytes());
    hash.framed(extra);
    hash.finish()
}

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
    parse_asc_with_expanded(source, stage, defines, memo).map(|(program, _)| program)
}

/// [`parse_asc_with`] plus the include-expanded text it parsed (the
/// `generate` stage renders frame metadata and ABC over that text).
fn parse_asc_with_expanded(
    source: &Source,
    stage: Stage,
    defines: &[(String, String)],
    memo: Option<&ParseMemo<asc_frontend::ast::Program>>,
) -> Result<(Arc<asc_frontend::ast::Program>, String), CompileError> {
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
    let (expanded, segments) = asc::expand_includes_mapped(source, &text);
    let mut program: Option<Arc<asc_frontend::ast::Program>> = None;
    if errors.is_empty() {
        // In-compile memo (slice 6): identical expanded text +
        // defines ⇒ identical tree; errors are never memoized
        // (an erroring parse aborts the compile at this stage).
        let key = memo.map(|_| asc_memo_key(&expanded, defines));
        if let (Some(memo), Some(key)) = (memo, key)
            && let Some(hit) = memo.get(key)
        {
            return Ok((hit, expanded));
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
        #[allow(
            clippy::expect_used,
            reason = "errors.is_empty() with no syntax errors implies the clean parse succeeded"
        )]
        return Ok((program.expect("clean parse has a program"), expanded));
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
        if let Some((file, file_line, file_col)) = include_origin(&segments, &expanded, *offset) {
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

/// True origin of an expanded-text offset inside an included file:
/// `(file, line, column)` in included-file coordinates for the deepest
/// segment containing `offset`, else `None` (main-file diagnostic).
fn include_origin<'a>(
    segments: &'a [asc::IncludeSegment],
    expanded: &str,
    offset: usize,
) -> Option<(&'a str, u32, u32)> {
    let seg = segments
        .iter()
        .filter(|seg| offset >= seg.start && offset < seg.start + seg.len)
        .min_by_key(|seg| seg.len)?;
    let slice = expanded.get(seg.start..offset)?;
    let file_line = u32::try_from(slice.matches('\n').count()).unwrap_or(u32::MAX) + 1;
    let file_col = match slice.rfind('\n') {
        Some(nl) => u32::try_from(offset - (seg.start + nl + 1)).unwrap_or(u32::MAX) + 1,
        None => u32::try_from(offset - seg.start).unwrap_or(u32::MAX) + 1,
    };
    Some((&seg.file, file_line, file_col))
}

/// Per-use dependency QNames over one ASC tree: exactly the definitions
/// actually referenced (resolved against imports, package, global scope,
/// and the SWC/sibling catalog via the trait boundary), never wildcard
/// specs. Mirrors the `unit.inheritance/namespaces/types/expressions`
/// sets `As3Compiler` fills — kinds collapse to the unit dependency list
/// here (only `i` would be a prerequisite edge, and the linker's catalog
/// already carries that split for transitive deps). Callers additionally
/// merge [`flex_as3::dependencies::program_dependencies`] (the declarative
/// `i`/`s` half over the lowered skeleton); both use the same `i`/`n`/`s`/`e`
/// codes.
pub(crate) fn asc_dependency_qnames(
    program: &asc_frontend::ast::Program,
    source_name: &str,
    catalog: Option<&dyn asc_frontend::semantics::DefinitionCatalog>,
) -> Vec<asc_frontend::semantics::Dependency> {
    let mut resolver = asc_frontend::semantics::Resolver::new();
    resolver.add_source(source_name, program);
    let mut out: Vec<asc_frontend::semantics::Dependency> = Vec::new();
    for dep in resolver.referenced_definitions(catalog) {
        // Belt and braces: the resolver never emits wildcard specs, but the
        // link-side package expansion keys off them — never let one through.
        if crate::resolve::is_wildcard_spec(&dep.qname) {
            continue;
        }
        if !out
            .iter()
            .any(|seen| seen.qname == dep.qname && seen.kind == dep.kind)
        {
            out.push(dep);
        }
    }
    out
}

/// Dotted QName for a class in a package (`""` package → bare name).
fn dotted(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.to_string()
    } else {
        format!("{package}.{name}")
    }
}

fn sanitize_ident(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    for (index, char) in part.chars().enumerate() {
        if char.is_ascii_alphanumeric() || char == '_' {
            if index == 0 && char.is_ascii_digit() {
                out.push('_');
            }
            out.push(char);
        } else if out.is_empty() || !out.ends_with('_') {
            out.push('_');
        }
    }
    out
}

fn file_stem(source_name: &str) -> String {
    let normalized = source_name.replace('\\', "/");
    let file = normalized.rsplit('/').next().unwrap_or(&normalized);
    let stem = file.split('.').next().unwrap_or(file);
    sanitize_ident(stem)
}
