//! Content-fingerprint probe framing (split from `cache_store`
//! for the layout cap): everything `generate` reads beyond the
//! host source text — recursively included texts, literal file
//! references, resolved `systemFont` paths, and source-path
//! probe outcomes (package-form existence, named-renderer
//! bytes). See `docs/workflow/incremental.md` for the key rules.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::cache_hash::Hash64;
use crate::cache_refs::{
    ReferencedText, package_class_candidates, referenced_texts, renderer_candidates, scan_literals,
    system_font_families,
};
use crate::mime;
use crate::{Source, SourcePath, SymbolTable};

/// Content fingerprint of one unit at `generate` entry: source
/// bytes plus every beyond-source input framed by the helpers
/// below. Unresolvable or missing references frame as absent, so
/// deleting one changes the fingerprint (and the live `generate`
/// then errors exactly as a clean compile would).
pub(crate) fn content_fingerprint(source: &Source, probe: &SourcePath) -> Option<u64> {
    let mut hash = Hash64::new("flex-unit-content-v1");
    if source.mime == mime::ABC {
        let path = source
            .file_path
            .clone()
            .unwrap_or_else(|| PathBuf::from(&source.name));
        let bytes = std::fs::read(&path).ok()?;
        hash.framed(&bytes);
        return Some(hash.finish());
    }
    let text = source.load_text().ok()?;
    hash.framed(text.as_bytes());
    let mut texts = referenced_texts(source, &text);
    let renderer_rows = collect_renderer_texts(&mut texts, probe);
    frame_literal_texts(&mut hash, &texts);
    frame_system_fonts(&mut hash, &texts);
    frame_probes(&mut hash, &texts, probe, &renderer_rows);
    Some(hash.finish())
}

/// Follow `itemRenderer` candidates through the probe path,
/// appending each found document's text (renderers may name
/// renderers); returns each candidate's bytes-or-absence in
/// first-seen order for the probe framing below.
fn collect_renderer_texts(
    texts: &mut Vec<ReferencedText>,
    probe: &SourcePath,
) -> Vec<(String, Option<Vec<u8>>)> {
    let mut rows: Vec<(String, Option<Vec<u8>>)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut index = 0;
    while index < texts.len() {
        for candidate in renderer_candidates(&texts[index].text) {
            if !seen.insert(candidate.clone()) {
                continue;
            }
            let found = probe.find_file(&candidate).ok().flatten();
            let bytes = found.as_ref().and_then(|file| std::fs::read(file).ok());
            if let (Some(file), Some(bytes)) = (&found, &bytes) {
                let base = file
                    .parent()
                    .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
                texts.push(ReferencedText {
                    base,
                    text: crate::decode_source_text(bytes),
                });
            }
            rows.push((candidate, bytes));
        }
        index += 1;
    }
    rows
}

/// Frame every literal reference in every collected text,
/// resolved beside the text that names it (the `#symbol`
/// fragment stripped; `://` URLs contribute their literal only).
fn frame_literal_texts(hash: &mut Hash64, texts: &[ReferencedText]) {
    for rt in texts {
        for literal in scan_literals(&rt.text) {
            hash.text(&literal);
            if literal.contains("://") {
                hash.feed(&[0]);
                continue;
            }
            let stripped = literal.split('#').next().unwrap_or(&literal);
            let path = Path::new(stripped);
            let resolved = if path.is_absolute() {
                path.to_path_buf()
            } else {
                rt.base.join(path)
            };
            match std::fs::read(&resolved) {
                Ok(bytes) => {
                    hash.feed(&[1]);
                    hash.framed(&bytes);
                }
                Err(_) => hash.feed(&[0]),
            }
        }
    }
}

/// Frame each `systemFont` family's resolved file path per
/// bold/italic face (recorded into the embed args at
/// `generate`; the linker transcodes the font from that path,
/// so a resolution flip must miss even though bytes are linked).
fn frame_system_fonts(hash: &mut Hash64, texts: &[ReferencedText]) {
    let mut families: Vec<String> = Vec::new();
    for rt in texts {
        for family in system_font_families(&rt.text) {
            if !families.contains(&family) {
                families.push(family);
            }
        }
    }
    for family in &families {
        hash.text(family);
        for bold in [false, true] {
            for italic in [false, true] {
                match flex_media::find_system_font(family, bold, italic) {
                    Some(hit) => {
                        hash.feed(&[1]);
                        hash.text(hit.path.as_deref().unwrap_or(""));
                    }
                    None => hash.feed(&[0]),
                }
            }
        }
    }
}

/// Frame the source-path probe outcomes: package-form class
/// existence (the boolean `PackageClassCheck` reads) and
/// named-renderer document bytes.
fn frame_probes(
    hash: &mut Hash64,
    texts: &[ReferencedText],
    probe: &SourcePath,
    renderer_rows: &[(String, Option<Vec<u8>>)],
) {
    for candidate in package_class_candidates(texts) {
        hash.text(&candidate);
        hash.feed(&[u8::from(matches!(probe.find_file(&candidate), Ok(Some(_))))]);
    }
    for (candidate, bytes) in renderer_rows {
        hash.text(candidate);
        match bytes {
            Some(bytes) => {
                hash.feed(&[1]);
                hash.framed(bytes);
            }
            None => hash.feed(&[0]),
        }
    }
}

/// Extensions whose file contents `parse1` can read through the
/// census or the probe path (slice 8): SWC archives behind member
/// tables, `.as`/`.mxml` folds and scrapes, `.fxg` seeding hits.
const FRAMED_EXTS: [&str; 4] = ["swc", "as", "mxml", "fxg"];

fn framed_ext(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            FRAMED_EXTS
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known))
        })
}

/// Census-origin contents framing (slice 8, blocker 1 + the
/// scrape half of blocker 3): distinct definition origins in the
/// entry census whose files the harvest can open — SWC archives
/// (member-table payloads `classes_for` parses), source files
/// folded level by level, and the definition source
/// `record_frame_factory` scrapes. Origins are the census strings
/// themselves (already in the symbols hash); this adds their
/// bytes. Content hashes memoize per compile (`memo`).
pub(crate) fn census_origins_hash(
    symbols: &SymbolTable,
    memo: &std::sync::Mutex<std::collections::HashMap<String, Option<u64>>>,
    swc_only: bool,
) -> u64 {
    let mut origins: Vec<&str> = symbols
        .definitions()
        .values()
        .map(|s| s.as_str())
        .filter(|origin| {
            let path = Path::new(origin);
            if swc_only {
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("swc"))
            } else {
                framed_ext(path)
            }
        })
        .collect();
    origins.sort_unstable();
    origins.dedup();
    let mut hash = Hash64::new("flex-census-origins-v1");
    hash.count(origins.len() as u64);
    for origin in origins {
        hash.text(origin);
        let content = origin_content_hash(origin, memo);
        hash.feed(&[u8::from(content.is_some())]);
        hash.count(content.unwrap_or(0));
    }
    hash.finish()
}

/// Content hash of one file (slice 9): framed bytes, or `None`
/// when unreadable. Shared by census-origin memoization and
/// recorded-probe capture/verification.
pub(crate) fn file_content_hash(path: &std::path::Path) -> Option<u64> {
    std::fs::read(path).ok().map(|bytes| {
        let mut hash = Hash64::new("flex-origin-file-v1");
        hash.framed(&bytes);
        hash.finish()
    })
}

/// Dedup recorded probes by (qname, channel group: find_file /
/// has-definition / has-package — slice 10; first wins, outcomes
/// are snapshot-consistent) and fill hit content hashes (slice
/// 9/10 capture shared by parse, analyze, and generate payloads).
pub(crate) fn fill_probe_hashes(probes: &mut Vec<crate::cache_payload::StoredProbe>) {
    let mut seen: std::collections::HashSet<(crate::resolve::probe::ProbeTarget, u8)> =
        std::collections::HashSet::new();
    probes.retain(|probe| seen.insert((probe.target.clone(), probe.code / 3)));
    for probe in probes.iter_mut() {
        if let Some(path) = &probe.path {
            probe.content_hash = file_content_hash(Path::new(path));
        }
    }
}

/// Re-probe a stored delta's recorded probes (slice 9/10):
/// every outcome must reproduce exactly — miss stays miss,
/// duplicate stays duplicate, hit resolves to the same path
/// with the same content hash, has-definition/package booleans
/// match. Any drift misses the entry live.
pub(crate) fn verify_probes(
    probe: &SourcePath,
    stored: &[crate::cache_payload::StoredProbe],
) -> bool {
    stored
        .iter()
        .all(|record| match (&record.target, record.code) {
            (crate::resolve::probe::ProbeTarget::QName(qname), 0) => {
                matches!(probe.find_file(&qname.to_string()), Ok(None))
            }
            (crate::resolve::probe::ProbeTarget::QName(qname), 1) => {
                probe.find_file(&qname.to_string()).is_err()
            }
            (crate::resolve::probe::ProbeTarget::QName(qname), 2) => {
                match (record.path.as_deref(), probe.find_file(&qname.to_string())) {
                    (Some(path), Ok(Some(found))) => {
                        found.to_string_lossy() == path
                            && file_content_hash(&found) == record.content_hash
                    }
                    _ => false,
                }
            }
            (crate::resolve::probe::ProbeTarget::QName(qname), 3) => {
                probe.has_definition(&qname.to_string())
            }
            (crate::resolve::probe::ProbeTarget::QName(qname), 4) => {
                !probe.has_definition(&qname.to_string())
            }
            (crate::resolve::probe::ProbeTarget::Package(package), 5) => {
                probe.has_package(package.as_str())
            }
            (crate::resolve::probe::ProbeTarget::Package(package), 6) => {
                !probe.has_package(package.as_str())
            }
            (_, 7) => record
                .path
                .as_deref()
                .is_some_and(|p| Path::new(p).exists()),
            (_, 8) => record
                .path
                .as_deref()
                .is_some_and(|p| !Path::new(p).exists()),
            _ => false,
        })
}

fn origin_content_hash(
    origin: &str,
    memo: &std::sync::Mutex<std::collections::HashMap<String, Option<u64>>>,
) -> Option<u64> {
    if let Ok(map) = memo.lock()
        && let Some(hit) = map.get(origin)
    {
        return *hit;
    }
    let content = file_content_hash(Path::new(origin));
    if let Ok(mut map) = memo.lock() {
        map.insert(origin.to_string(), content);
    }
    content
}
