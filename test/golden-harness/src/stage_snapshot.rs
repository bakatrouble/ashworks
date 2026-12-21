//! Stage-boundary snapshots over the fabricated corpus.
//!
//! For every `tests/fabricated/**/*.as` file this renders three
//! independent tiers, each blessed as its own golden file under
//! `tests/stage_snapshots_golden/` in this package (mirroring the source
//! tree):
//!
//! - **tokens** (`<file>.tokens.txt`): `ash_asc_parser::lexer::tokenize_all`
//!   output, one token per line (`@offset line:col+len KindDebug`,
//!   ` NL` suffix when a line terminator preceded the token), then
//!   any lex errors. A lexer change that does not move the parse
//!   (e.g. `newline_before` tracking) fails only this tier.
//! - **ast** (`<file>.ast.txt`): the numbered program from
//!   `ash_asc_parser::parser::parse_all` as pretty `Debug` (NodeIds come
//!   from the post-parse numbering pass, so they are per-file source
//!   order and process-independent), with scalar blocks (spans,
//!   symbols, small structs/vecs) collapsed to one line by
//!   [`collapse_debug`] — presentation only, spans stay pinned by
//!   the tokens tier. Unparseable inputs snapshot their
//!   `parse_all` diagnostics instead (`! line:col: message`).
//! - **facts** (`<file>.facts.json`): `ash_asc_semantics` `Lowering`
//!   (calls + vars, serde JSON in declaration order) for the parsed
//!   unit, resolved in per-unit isolation (`Resolver::new` +
//!   `add_source` + `lowering(None, None)`; no sibling staging, no
//!   catalog — cross-unit resolution stays covered by the fabricated
//!   parity suite). Unparseable inputs snapshot a one-line
//!   `parse-error:` marker; details live in the ast tier.
//!
//! Determinism: rendering is a pure function of the source bytes.
//! Token/AST payloads render symbols by content (`Symbol` Debug is
//! content-based), NodeIds by per-file numbering, facts in
//! source/declaration order with no map iteration. File labels in
//! facts are fabricated-relative paths, never absolute.
//!
//! The three mutation fixtures that are not valid UTF-8
//! (`tests/fabricated/mutation/**`) never reach the lexer: every
//! tier snapshots the same `invalid-utf8 bytes=<n> sha256=<hex>`
//! marker identifying the bytes.
//!
//! Tier isolation verified 2026-12-20 (acceptance):
//! forcing the EOF token's `newline_before` false fails only
//! `stage_snapshot_tokens`; ast/facts stay green.
//!
//! Bless with `STAGE_SNAPSHOTS_BLESS=1` (rewrites the tier's files
//! and prunes stale ones); the default comparison fails with the
//! tier, case, and first differing line. Snapshot files are plain
//! goldens under the standing semantic-equivalence rules
//! (`AGENTS.md` parity scope): formatting-only reblesses need the
//! rationale recorded in the commit, per-case verification first.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// One snapshot tier. Each tier is a separate test so a stage
/// regression localizes to one failing test name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// Lexer output (`tokenize_all`).
    Tokens,
    /// Numbered AST (`parse_all` pretty Debug, or its diagnostics).
    Ast,
    /// `Lowering` facts (serde JSON, or a parse-error marker).
    Facts,
}

impl Tier {
    /// File suffix appended to the source file name.
    #[must_use]
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Tokens => ".tokens.txt",
            Self::Ast => ".ast.txt",
            Self::Facts => ".facts.json",
        }
    }

    /// Short tier name for failure messages.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Tokens => "tokens",
            Self::Ast => "ast",
            Self::Facts => "facts",
        }
    }
}

/// One fabricated `.as` source: workspace-relative display path
/// (forward slashes, under `tests/fabricated/`) plus its disk path.
#[derive(Clone, Debug)]
pub struct SourceCase {
    /// Forward-slash path relative to `tests/fabricated/`.
    pub rel: String,
    /// Path on disk.
    pub path: PathBuf,
}

/// Discover every `*.as` under `tests/fabricated/`, sorted by
/// relative path (the auditable coverage list, Rascal-style).
/// Panics when the corpus root is missing (harness bug, not data).
#[must_use]
pub fn fabricated_sources(workspace_root: &Path) -> Vec<SourceCase> {
    let root = workspace_root.join("tests").join("fabricated");
    assert!(
        root.is_dir(),
        "fabricated corpus root missing: {}",
        root.display()
    );
    let mut out = Vec::new();
    collect_as_files(&root, &root, &mut out);
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    out
}

fn collect_as_files(root: &Path, dir: &Path, out: &mut Vec<SourceCase>) {
    let mut entries: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
        .flatten()
    {
        entries.push(entry.path());
    }
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_as_files(root, &path, out);
        } else if path.extension().is_some_and(|ext| ext == "as") {
            let rel_path = path
                .strip_prefix(root)
                .unwrap_or_else(|e| panic!("{} under {}: {e}", path.display(), root.display()));
            out.push(SourceCase {
                rel: rel_path
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/"),
                path,
            });
        }
    }
}

/// Snapshot directory for this package (`tests/stage_snapshots_golden/`).
#[must_use]
pub fn snapshot_dir(manifest_dir: &Path) -> PathBuf {
    manifest_dir.join("tests").join("stage_snapshots_golden")
}

/// Blessed file for one case + tier, relative to [`snapshot_dir`]: the
/// mirrored source path with the tier suffix on the file name.
#[must_use]
pub fn snapshot_rel_path(rel: &str, tier: Tier) -> PathBuf {
    let mut path = PathBuf::from(rel);
    let file = path
        .file_name()
        .unwrap_or_else(|| panic!("case path without file name: {rel}"))
        .to_string_lossy()
        .into_owned();
    path.set_file_name(format!("{file}{}", tier.suffix()));
    path
}

/// Marker rendered by every tier for sources that are not valid
/// UTF-8 (the `mutation` fixtures): identifies the bytes without
/// embedding them.
#[must_use]
pub fn invalid_utf8_marker(bytes: &[u8]) -> String {
    format!(
        "invalid-utf8 bytes={} sha256={}\n",
        bytes.len(),
        crate::sha256::sha256_hex(bytes)
    )
}

/// Tokens tier: `tokenize_all` output, one token per line, then
/// lex errors.
#[must_use]
pub fn render_tokens(src: &str) -> String {
    let (tokens, errors) = ash_asc_parser::lexer::tokenize_all(src);
    let mut out = String::new();
    for token in &tokens {
        let span = &token.span;
        let nl = if token.newline_before { " NL" } else { "" };
        let kind = crate::stage_snapshot_kind::render_kind(token, src);
        let (off, line, col, len) = (span.offset, span.line, span.column, span.len);
        let _ = writeln!(out, "@{off} {line}:{col}+{len} {kind}{nl}");
    }
    for error in &errors {
        let _ = writeln!(out, "! {error} {:?}", error.code);
    }
    crate::stage_snapshot_kind::erase_xml_ranges(&out)
}

/// AST tier: numbered program pretty-`Debug` (scalar blocks
/// collapsed, see [`collapse_debug`]), or the `parse_all`
/// diagnostics when the unit does not parse cleanly.
#[must_use]
pub fn render_ast(src: &str) -> String {
    match ash_asc_parser::parser::parse_all(src) {
        Ok(mut program) => {
            // parse_all already numbers; idempotent re-number keeps
            // the tier honest if dispatch ever stops numbering.
            ash_asc_parser::number_nodes(&mut program);
            crate::stage_snapshot_kind::erase_xml_ranges(&collapse_debug(&format!("{program:#?}")))
        }
        Err(errors) => render_parse_errors(&errors),
    }
}

/// Collapse scalar pretty-`Debug` blocks onto one line.
///
/// Pretty `Debug` expands every span (4 fields), symbol, and small
/// struct/vec over multiple lines; over the fabricated corpus that
/// inflates the ast tier ~100x past the source size. A block (an
/// opener line ending `{`/`(`/`[`, interior lines indented deeper,
/// and the matching closer at the opener's indent) collapses when
/// it has at most [`COLLAPSE_MAX_LINES`] interior lines, every
/// interior line is self-balanced (no net open brackets — nested
/// blocks must collapse first, hence the fixpoint loop), and the
/// joined line stays within [`COLLAPSE_MAX_WIDTH`] chars. Anything
/// else passes through verbatim. Presentation only: the collapsed
/// text carries exactly the pretty-`Debug` tokens, in order.
#[must_use]
pub fn collapse_debug(text: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(ToString::to_string).collect();
    loop {
        let mut out: Vec<String> = Vec::with_capacity(lines.len());
        let mut changed = false;
        let mut i = 0_usize;
        while i < lines.len() {
            if let Some((collapsed, next)) = try_collapse(&lines, i) {
                out.push(collapsed);
                i = next;
                changed = true;
            } else {
                out.push(lines[i].clone());
                i += 1;
            }
        }
        lines = out;
        if !changed {
            break;
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Maximum interior lines for a collapsible block.
const COLLAPSE_MAX_LINES: usize = 8;
/// Maximum joined width for a collapsed line.
const COLLAPSE_MAX_WIDTH: usize = 240;

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// One line is collapsible interior when its brackets balance
/// within the line (strings holding unbalanced brackets simply
/// keep their block expanded — a safe, deterministic fallback).
fn line_balanced(line: &str) -> bool {
    let mut braces = 0_i32;
    let mut parens = 0_i32;
    let mut brackets = 0_i32;
    for ch in line.chars() {
        match ch {
            '{' => braces += 1,
            '}' => braces -= 1,
            '(' => parens += 1,
            ')' => parens -= 1,
            '[' => brackets += 1,
            ']' => brackets -= 1,
            _ => {}
        }
        if braces < 0 || parens < 0 || brackets < 0 {
            return false;
        }
    }
    braces == 0 && parens == 0 && brackets == 0
}

/// Try to collapse the block starting at `lines[i]`; on success
/// returns the one-line rendering and the index past the closer.
fn try_collapse(lines: &[String], i: usize) -> Option<(String, usize)> {
    let opener = lines[i].trim_end();
    let (open, close) = match opener.chars().last()? {
        '{' => ('{', '}'),
        '(' => ('(', ')'),
        '[' => ('[', ']'),
        _ => return None,
    };
    let indent = indent_of(opener);
    // Find the matching closer: same indent, bare closer (+comma).
    let mut j = i + 1;
    while j < lines.len() {
        let candidate = &lines[j];
        let trimmed = candidate.trim();
        if indent_of(candidate) == indent
            && (trimmed == close.to_string() || trimmed == format!("{close},"))
        {
            break;
        }
        if indent_of(candidate) <= indent {
            return None;
        }
        j += 1;
    }
    if j >= lines.len() || j - i - 1 > COLLAPSE_MAX_LINES {
        return None;
    }
    let interior = &lines[i + 1..j];
    if interior.iter().any(|line| !line_balanced(line)) {
        return None;
    }
    let prefix = opener[..opener.len() - 1].trim_end();
    let joined = interior
        .iter()
        .map(|line| line.trim())
        .collect::<Vec<_>>()
        .join(" ");
    // Pretty Debug trails a comma after the last interior line;
    // the one-line form drops it (compact-Debug look).
    let joined = joined.strip_suffix(',').unwrap_or(&joined);
    let comma = if lines[j].trim().ends_with(',') {
        ","
    } else {
        ""
    };
    let collapsed = match open {
        '{' => format!("{prefix} {{ {joined} }}{comma}"),
        '[' => format!("{prefix} [{joined}]{comma}"),
        _ => format!("{prefix}{open}{joined}{close}{comma}"),
    };
    if collapsed.trim_start().len() > COLLAPSE_MAX_WIDTH {
        return None;
    }
    let indented = format!("{}{}", " ".repeat(indent), collapsed.trim_start());
    Some((indented, j + 1))
}

fn render_parse_errors(errors: &[ash_asc_parser::parser::ParseError]) -> String {
    let mut out = String::from("parse-errors:\n");
    for error in errors {
        let _ = writeln!(out, "! {error} {:?}", error.code);
    }
    out
}

/// Facts tier: `Lowering` JSON for the unit parsed in isolation,
/// or a one-line marker when the unit does not parse (details in
/// the ast tier). `rel` is the fabricated-relative label recorded
/// in every fact's `file` field.
#[must_use]
pub fn render_facts(src: &str, rel: &str) -> String {
    match ash_asc_parser::parser::parse_all(src) {
        Ok(program) => {
            let mut resolver = ash_asc_semantics::semantics::Resolver::new();
            resolver.add_source(rel, &program);
            let lowering = resolver.lowering(None, None);
            // Plain-data serialization cannot fail; Err keeps tier total.
            match serde_json::to_string_pretty(&lowering) {
                Ok(mut json) => {
                    json.push('\n');
                    json
                }
                Err(error) => format!("serialize-error: {error}\n"),
            }
        }
        Err(errors) => {
            let first = errors.first().map_or_else(
                || "<none>".to_string(),
                ash_asc_parser::parser::ParseError::to_string,
            );
            let more = errors.len().saturating_sub(1);
            if more == 0 {
                format!("parse-error: {first}\n")
            } else {
                format!("parse-error: {first} (+{more} more)\n")
            }
        }
    }
}

/// Render one tier for one case from its raw bytes (UTF-8 gate).
#[must_use]
pub fn render_tier(tier: Tier, bytes: &[u8], rel: &str) -> String {
    match std::str::from_utf8(bytes) {
        Ok(src) => match tier {
            Tier::Tokens => render_tokens(src),
            Tier::Ast => render_ast(src),
            Tier::Facts => render_facts(src, rel),
        },
        Err(_) => invalid_utf8_marker(bytes),
    }
}
