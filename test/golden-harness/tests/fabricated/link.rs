//! Link-report canonicalization for the fabricated parity harness.
//!
//! Mirrors the reference `canon_link` helpers: gen-name masks, size masking
//! per [`SizeMode`], link-report element-run sorting and whole
//! `<script>`-block sorting. Element-run sorting (batch 1 of
//! `plan-parity-phaseout.md`) covers `<def>`/`<pre>`/`<dep>`/`<ext>`/
//! `<missing>`: the port now emits sorted order instead of the
//! reference's incidental Java hash iteration, so both sides are
//! run-sorted before digesting. Sorting a run preserves its exact
//! multiset of lines — missing, extra, or changed elements still
//! change the digest; only order is masked.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use super::norm::{mask_digits_before_bytes, mask_gen_names, mask_paren_bytes, mask_paths};

/// How link-report script sizes are masked before hashing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeMode {
    /// Exact sizes (most areas).
    Keep,
    /// Mask every ` size="N"` (cli-config `tags: names` cases).
    All,
    /// Mask `size=`/`optimizedsize=` everywhere (as3 `-debug` cases whose
    /// fingerprints were blessed with `mask_sizes`, and cases declaring
    /// `link_sizes_masked` — see `docs/workflow/phaseout-rebless.md`).
    Debug,
    /// css-media rule: mask sizes only inside `<script>` blocks that
    /// contain a masked `<HASH>` generated name.
    HashScripts,
}

/// Canonicalize a link report: gen-name masks, size masking per `mode`,
/// element-run sorting and whole `<script>`-block sorting.
#[must_use]
pub fn canon_link(text: &str, work: &str, flex: &str, ws: &str, mode: SizeMode) -> String {
    let mut out = mask_paths(&mask_gen_names(text), work, flex, ws);
    // S1 (FLEX-107): the port no longer absolutizes report source
    // names (verbatim relative names), while the reference emits
    // cwd-absolutized ones. Strip the `<WORKDIR>/` prefix at
    // attribute-value starts so both spellings canon to the
    // relative form; full relative paths stay distinct. Mirrored
    // in every area's Python `canon_link`/`canon` twin.
    out = out.replace("=\"<WORKDIR>/", "=\"");
    out = mask_locale_swc_owner(&out);
    // No-mtime sentinel: the reference renders `mod="-1"` for virtual
    // embed-font units with no backing file (probed: only the `local()`
    // fontface embeds in css-media-cm-v-fontface-local{,-attrs}-00-ref;
    // url-backed embeds carry real millis), while the port renders its
    // no-file fallback `0`. Both are degenerate mtimes — `mod` is masked
    // unconditionally elsewhere — so the sentinel masks like a stamp.
    out = out.replace("mod=\"-1\"", "mod=\"<MOD>\"");
    out = mask_str(&out, "mod=\"", "mod=\"<MOD>\"");
    out = mask_paren_bytes(&out);
    match mode {
        SizeMode::Keep => {}
        SizeMode::All => {
            out = mask_str(&out, " size=\"", " size=\"<N>\"");
        }
        SizeMode::Debug => {
            out = mask_str(&out, "size=\"", "size=\"<SIZE>\"");
            out = mask_str(&out, "optimizedsize=\"", "optimizedsize=\"<SIZE>\"");
        }
        SizeMode::HashScripts => {
            out = mask_hash_script_sizes(&out);
        }
    }
    sort_script_blocks(&sort_element_runs(&out))
}

/// Normalize the owning SWC of locale-bundle scripts
/// (`…/<name>_rb.swc$locale/<loc>/<bundle>.properties`) to a fixed token.
///
/// The reference attributes a `.properties` file to whichever locale SWC
/// happens to win its internal files map — a per-run lottery of the Java
/// parallel compile (probed on fxg-04: two fresh reference runs on
/// identical inputs attributed all five bundles to `automation_agent_rb`
/// and to `framework_rb`/`rpc_rb` respectively; every
/// `<file mod>` is identical across the candidate SWCs). Canonical forms
/// must not depend on that draw, so the SWC basename is masked while
/// locale, bundle filename, and def identity (`en_US$<bundle>_properties`)
/// stay exact. Mirrored in every area's `gen/` canon (the bless side).
fn mask_locale_swc_owner(text: &str) -> String {
    const NEEDLE: &str = ".swc$locale/";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(NEEDLE) {
        // Basename start: scan back from the `.swc` to the preceding `/`
        // (or the start of the text when the name opens the report).
        let stem_start = rest[..at].rfind('/').map_or(0, |slash| slash + 1);
        out.push_str(&rest[..stem_start]);
        out.push_str("<RB>");
        out.push_str(NEEDLE);
        rest = &rest[at + NEEDLE.len()..];
    }
    out.push_str(rest);
    out
}

fn mask_str(text: &str, needle: &str, token: &str) -> String {
    String::from_utf8(mask_digits_before_bytes(
        text.as_bytes(),
        needle.as_bytes(),
        token.as_bytes(),
    ))
    .unwrap_or_else(|_| text.to_string())
}

fn mask_hash_script_sizes(text: &str) -> String {
    let mut res = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<script") {
        // Only real blocks (`<script ` / `<script>`), not `<scripts>`.
        let boundary = rest[start + "<script".len()..].chars().next();
        if !matches!(boundary, Some(' ' | '>' | '\t' | '\n' | '\r')) {
            res.push_str(&rest[..=start]);
            rest = &rest[start + 1..];
            continue;
        }
        let Some(rel) = rest[start..].find("</script>") else {
            break;
        };
        let end = start + rel + "</script>".len();
        let mut block = rest[start..end].to_string();
        if block.contains("<HASH>") {
            block = mask_str(&block, "size=\"", "size=\"<SIZE>\"");
            block = mask_str(&block, "optimizedsize=\"", "optimizedsize=\"<SIZE>\"");
        }
        res.push_str(&rest[..start]);
        res.push_str(&block);
        rest = &rest[end..];
    }
    res.push_str(rest);
    res
}

fn element_kind(line: &str) -> Option<&'static str> {
    let t = line.trim_start();
    if !t.trim_end().ends_with("/>") {
        return None;
    }
    for kind in ["def", "pre", "dep", "ext", "missing"] {
        if t.starts_with(&format!("<{kind} ")) || t.starts_with(&format!("<{kind}/>")) {
            return Some(kind);
        }
    }
    None
}

/// Sort each maximal run of consecutive same-kind element lines.
/// Mirrors `flex_linker::canonicalize_link_report` (library side,
/// already run-sorting every kind) so the fabricated digest is
/// order-insensitive for every element kind, not just `<dep>`.
fn sort_element_runs(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut run: Vec<String> = Vec::new();
    let mut run_kind: Option<&'static str> = None;
    for line in text.split('\n') {
        match (element_kind(line), run_kind) {
            (Some(kind), Some(current)) if kind == current => {
                run.push(line.to_string());
            }
            (Some(kind), _) => {
                run.sort();
                out.append(&mut run);
                run_kind = Some(kind);
                run.push(line.to_string());
            }
            (None, _) => {
                run.sort();
                out.append(&mut run);
                run_kind = None;
                out.push(line.to_string());
            }
        }
    }
    run.sort();
    out.append(&mut run);
    out.join("\n")
}

fn sort_script_blocks(text: &str) -> String {
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while let Some(rel) = text[i..].find("<script") {
        let start = i + rel;
        let boundary = text[start + "<script".len()..].chars().next();
        if !matches!(boundary, Some(' ' | '>' | '\t' | '\n' | '\r')) {
            i = start + 1;
            continue;
        }
        let Some(end_rel) = text[start..].find("</script>") else {
            break;
        };
        let end = start + end_rel + "</script>".len();
        spans.push((start, end));
        i = end;
    }
    if spans.len() < 2 {
        return text.to_string();
    }
    let mut blocks: Vec<&str> = spans.iter().map(|(s, e)| &text[*s..*e]).collect();
    blocks.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut prev = 0;
    for ((start, end), block) in spans.iter().zip(blocks.iter()) {
        out.push_str(&text[prev..*start]);
        out.push_str(block);
        prev = *end;
    }
    out.push_str(&text[prev..]);
    out
}
