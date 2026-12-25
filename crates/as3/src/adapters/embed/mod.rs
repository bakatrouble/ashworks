//! `[Embed]` transcoding validation for ActionScript and MXML sources.
//!
//! Java map: `EmbedEvaluator.generateSources` + `EmbedUtil.transcode`
//! (`modules/compiler/src/java/flex2/compiler/as3/...`). Metadata blocks
//! are scraped with the same [`crate::metadata::scrape`] the lowering
//! uses and attached to the following declaration with the same gap rule,
//! then validated by [`ash_media::embed_check`]; failures render with
//! [`super::report::embed_block`] and abort the compile with the reference
//! exit code (the `Error:` count).

mod mxml_scrape;
mod render;
mod scrape;

use std::path::{Path, PathBuf};

use ash_media::{EmbedDiag, EmbedMeta, EmbedResolveContext, check_embed_with_context};

use ash_prelink::diag::{DiagnosticBlock, join_blocks};
use ash_resolve::{CompileError, ReportedCode, Source};

use ash_asc_parser::parser::define_parse::parse_script_body_with_defines;
pub(crate) use render::{css_diagnostics_error, css_error_block_record, generic_block_record};

/// Filesystem fallback for skin classes: `skins.PlainSkin` →
/// `skins/PlainSkin.as` with a matching `package` declaration.
fn skin_file_exists(base_dir: &Path, dotted: &str) -> bool {
    let relative = dotted.replace('.', "/");
    for extension in ["as", "mxml"] {
        let path = base_dir.join(format!("{relative}.{extension}"));
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let package = dotted.rsplit_once('.').map_or("", |(pkg, _)| pkg);
        let mut ok = package.is_empty();
        for line in text.lines().take(8) {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("package ") {
                let name = rest.trim().trim_end_matches('{').trim();
                ok = name == package || name.is_empty() && package.is_empty();
                break;
            }
        }
        if ok {
            return true;
        }
    }
    false
}

/// Reporting path for diagnostics: the absolute on-disk path when the
/// source has one (the harness masks the workdir to `<WORKDIR>`), else
/// the source name as-is.
#[must_use]
pub fn display_path(source: &Source) -> String {
    let Some(path) = source.file_path.as_deref() else {
        return source.name.clone();
    };
    // Absolute and cwd-joined paths alike drop `.` segments (`./fxg/x.fxg`,
    // `dir/./x.fxg`) so the printed location matches the reference's
    // normalized absolute path.
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    absolute
        .components()
        .filter(|part| !matches!(part, std::path::Component::CurDir))
        .collect::<PathBuf>()
        .to_string_lossy()
        .into_owned()
}

/// Whether `name` resolves as a skin class (symbol table in dot or colon
/// form, or a matching file on disk).
fn class_known(symbols: &ash_resolve::SymbolTable, base_dir: &Path, name: &str) -> bool {
    symbols.lookup_str(name).is_some() || skin_file_exists(base_dir, name)
}

/// Absolutized `SourcePath` directories plus the owning file's path
/// root (`ash_media::path_root_for`, first containing entry).
fn embed_roots(
    source: &Source,
    source_path: Option<&ash_resolve::SourcePath>,
) -> (Vec<PathBuf>, Option<PathBuf>) {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let dirs: Vec<PathBuf> = source_path.map_or_else(Vec::new, |sp| {
        sp.directories
            .iter()
            .map(|d| {
                let p = Path::new(d);
                if p.is_absolute() {
                    p.to_path_buf()
                } else {
                    cwd.join(p)
                }
            })
            .collect()
    });
    let root = source.file_path.as_deref().and_then(|file| {
        let abs = if file.is_absolute() {
            file.to_path_buf()
        } else {
            cwd.join(file)
        };
        ash_media::path_root_for(&abs, &dirs)
    });
    (dirs, root)
}

/// Directory relative embed sources resolve against (the file's parent,
/// absolutized so transcoding messages never stack `.` segments; bare
/// names resolve against the current directory).
fn base_dir_of(source: &Source) -> PathBuf {
    let relative: &Path = source
        .file_path
        .as_deref()
        .and_then(|p| p.parent())
        .filter(|p| !p.as_os_str().is_empty())
        .map_or_else(|| Path::new("."), |p| p);
    if relative.is_absolute() {
        return relative.to_path_buf();
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if relative == Path::new(".") {
        return cwd;
    }
    cwd.join(relative)
}

/// Validate every attached `[Embed]` in `program`; on failure return the
/// pre-rendered diagnostic body plus the `Error:` count.
///
/// In-memory sources (`Source::inline` / generated units) have no backing
/// file to resolve against, so validation is limited to on-disk sources.
pub fn validate_embeds(
    source: &Source,
    program: &ash_asc_parser::ast::Program,
    text: &str,
    symbols: &ash_resolve::SymbolTable,
    source_path: Option<&ash_resolve::SourcePath>,
) -> Result<(), CompileError> {
    if source.file_path.is_none() {
        return Ok(());
    }
    let scraped = crate::metadata::scrape(text);
    if scraped.iter().all(|m| m.meta.id != "Embed") {
        return Ok(());
    }
    let metas = scrape::collect_embeds(program, text, &scraped);
    if metas.is_empty() {
        return Ok(());
    }
    let path = display_path(source);
    let base_dir = base_dir_of(source);
    let (dirs, root) = embed_roots(source, source_path);
    let ctx = EmbedResolveContext::with_roots(&base_dir, root.as_deref(), &dirs);
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks: Vec<DiagnosticBlock> = Vec::new();
    let mut errors = 0usize;
    for meta in &metas {
        let diags: Vec<EmbedDiag> =
            check_embed_with_context(&ctx, meta, &|name| class_known(symbols, &base_dir, name));
        for diag in &diags {
            let excerpt = if diag.excerpt_empty {
                String::new()
            } else {
                render::excerpt_for(&lines, diag.line)
            };
            errors += 1;
            blocks.push(
                DiagnosticBlock::embed_block(&path, diag.line, diag.col, &diag.message, &excerpt)
                    .with_code(ReportedCode::Embed)
                    .with_prefix(diag.prefix.clone()),
            );
        }
    }
    if blocks.is_empty() {
        return Ok(());
    }
    let (body, records) = join_blocks(&blocks);
    Err(CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body,
        errors,
        records,
    })
}

/// Validate every `@Embed(...)` in MXML attribute values; failures render
/// file-wide (`{path}: Error: {msg}`, no positions) and abort with the
/// `Error:` count as the exit code. Mirrors [`validate_embeds`] for the
/// MXML spelling (`source="@Embed(source='a.png')"`).
///
/// In-memory sources have no backing file to resolve against, so only
/// on-disk sources are validated.
pub fn validate_mxml_embeds(
    source: &Source,
    text: &str,
    symbols: &ash_resolve::SymbolTable,
    defines: &[(String, String)],
    source_path: Option<&ash_resolve::SourcePath>,
) -> Result<(), CompileError> {
    if source.file_path.is_none() {
        return Ok(());
    }
    let metas = mxml_scrape::scrape_mxml_embeds(text);
    let script_metas = script_embed_metas(text, defines);
    if metas.is_empty() && script_metas.is_empty() {
        return Ok(());
    }
    let path = display_path(source);
    let base_dir = base_dir_of(source);
    let (dirs, root) = embed_roots(source, source_path);
    let ctx = EmbedResolveContext::with_roots(&base_dir, root.as_deref(), &dirs);
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks: Vec<DiagnosticBlock> = Vec::new();
    for meta in &metas {
        let diags: Vec<EmbedDiag> =
            check_embed_with_context(&ctx, meta, &|name| class_known(symbols, &base_dir, name));
        for diag in &diags {
            blocks.push(
                DiagnosticBlock::file_error(&path, &diag.message)
                    .with_code(ReportedCode::Embed)
                    .with_prefix(diag.prefix.clone()),
            );
        }
    }
    // Script `[Embed]` blocks (`EmbedEvaluator.java:255-263` pair
    // emission over the generated class): the transcoder failure
    // and the trailing `Unable to transcode` both land on the MXML
    // Script line, except `NoMatchingTranscoder`
    // (`EmbedUtil.java:228`), which the reference reports
    // file-wide. Every failed embed contributes its pair, so the
    // error count continues past the first failure.
    for meta in &script_metas {
        let diags: Vec<EmbedDiag> =
            check_embed_with_context(&ctx, meta, &|name| class_known(symbols, &base_dir, name));
        for diag in &diags {
            let block = if diag.message.starts_with("no transcoder registered") {
                DiagnosticBlock::file_error(&path, &diag.message)
            } else {
                DiagnosticBlock::generic(
                    &path,
                    i32::try_from(diag.line).unwrap_or(i32::MAX),
                    false,
                    &diag.message,
                    &lines,
                )
            }
            .with_code(ReportedCode::Embed);
            blocks.push(block.with_prefix(diag.prefix.clone()));
        }
    }
    if blocks.is_empty() {
        return Ok(());
    }
    let errors = blocks.len();
    let (body, records) = join_blocks(&blocks);
    Err(CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body,
        errors,
        records,
    })
}

/// `[Embed]` blocks attached to declarations inside inline
/// `<fx:Script>` bodies, with lines mapped back to MXML lines
/// (verbatim body search with a forward cursor, the
/// `gen_scripts::script_segments` rule).
fn script_embed_metas(text: &str, defines: &[(String, String)]) -> Vec<EmbedMeta> {
    let (bodies, _externals) = super::bindings::mxml_script_bodies(text);
    let mut out = Vec::new();
    let mut cursor = 0usize;
    for body in &bodies {
        if body.is_empty() {
            continue;
        }
        let body_line = match text[cursor.min(text.len())..].find(body.as_str()) {
            Some(rel) => {
                cursor += rel + body.len();
                u32::try_from(text[..cursor - body.len()].matches('\n').count()).unwrap_or(u32::MAX)
                    + 1
            }
            None => 1,
        };
        let Ok(program) = parse_script_body_with_defines(body, defines) else {
            continue;
        };
        let scraped = crate::metadata::scrape(body);
        for mut meta in scrape::collect_embeds(&program, body, &scraped) {
            meta.line = body_line.saturating_add(meta.line).saturating_sub(1).max(1);
            out.push(meta);
        }
    }
    out
}
