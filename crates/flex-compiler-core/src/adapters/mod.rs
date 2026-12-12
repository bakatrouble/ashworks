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

use crate::{CompileError, Source, Stage};

mod asc;
mod asc_lower;
mod bindings;
mod css;
mod embed;
mod embed_source;
mod external_chains;
mod external_xml;
mod fxg;
mod i18n;
mod mxml;
mod mxml_builder_checks;
mod mxml_class;
mod mxml_halo;
mod mxml_model;
mod mxml_script_src;
mod mxml_styles;
pub mod report;
mod source_text;
mod states_checks;
mod swc;

pub use asc::AscAdapter;
pub use asc_lower::{lower_asc_program, lower_full, rewrite_program};
pub use css::{CssAdapter, STANDARD_EXTERNS};
pub use fxg::FxgAdapter;
pub use i18n::{
    I18nAdapter, bundle_class_name, bundle_package, bundle_short_name, emit_bundle_source,
    escape_as_string, parse_properties,
};
pub use mxml::MxmlAdapter;
pub use mxml_model::{derive_mxml_class, derive_mxml_class_in, mxml_root_local, script_imports};
pub use swc::{SwcAdapter, load_bytes};

fn fail(source: &Source, stage: Stage, message: String) -> CompileError {
    CompileError::SubCompilerFailed {
        stage,
        source: source.name.clone(),
        message,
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
fn parse_asc_with(
    source: &Source,
    stage: Stage,
    defines: &[(String, String)],
) -> Result<asc_frontend::ast::Program, CompileError> {
    let text =
        source_text::load_asc_text(source).map_err(|message| fail(source, stage, message))?;
    // Missing `include "file"` targets error on the original text (the
    // sibling expansion below leaves them in place and `parse_all` accepts
    // the directive, so without this they would stay silent). A missing
    // include suppresses `parse_all` diagnostics (probed: the reference
    // reports the open error plus its own cascade, never generic syntax
    // errors alongside).
    let mut errors: Vec<(u32, u32, String)> = Vec::new();
    if source.file_path.is_some() || std::path::Path::new(&source.name).exists() {
        errors.extend(source_text::include_diagnostics(source, &text));
    }
    // `include "file";` pastes file text inline before parsing (the ASC
    // scanner behavior), so every stage sees the same expanded tree.
    let expanded = asc::expand_includes(source, &text);
    let mut program = None;
    if errors.is_empty() {
        match asc_frontend::parser::parse_all_with_defines(&expanded, defines) {
            Ok(parsed) => {
                program = Some(parsed);
            }
            Err(syntax) => {
                for error in syntax {
                    errors.push((error.line, error.column, error.message));
                }
            }
        }
    }
    if errors.is_empty() {
        #[allow(
            clippy::expect_used,
            reason = "errors.is_empty() with no syntax errors implies the clean parse succeeded"
        )]
        return Ok(program.expect("clean parse has a program"));
    }
    errors.sort_by_key(|(line, column, _)| (*line, *column));
    let path = embed::display_path(source);
    // Expanded coordinates for excerpts (missing includes splice nothing,
    // so their positions match the original text line for line).
    let excerpt_lines: Vec<&str> = expanded.lines().collect();
    let mut blocks = Vec::with_capacity(errors.len());
    for (line, column, message) in &errors {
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
fn asc_dependency_qnames(
    program: &asc_frontend::ast::Program,
    source_name: &str,
    catalog: Option<&dyn asc_frontend::semantics::DefinitionCatalog>,
) -> Vec<String> {
    let mut resolver = asc_frontend::semantics::Resolver::new();
    resolver.add_source(source_name, program);
    let mut out = Vec::new();
    for dep in resolver.referenced_definitions(catalog) {
        // Belt and braces: the resolver never emits wildcard specs, but the
        // link-side package expansion keys off them — never let one through.
        if crate::resolve::is_wildcard_spec(&dep.qname) {
            continue;
        }
        if !out.contains(&dep.qname) {
            out.push(dep.qname);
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
