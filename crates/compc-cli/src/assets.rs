//! Archive payloads added beside `catalog.xml`/`library.swf`:
//! `-include-file` pairs and `[IconFile]` assets (`Swc.addIcons`).
//!
//! Catalog `<file>` entries carry the same paths in sorted order (Java's
//! `TreeMap` in `SwcAPI.addArchiveFiles`).

use std::path::Path;

use crate::args::CompcArgs;
use crate::roots::Roots;

/// One extra archive entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraFile {
    /// Zip/catalog path (`GREETING`, `com/ico/icon.png`).
    pub name: String,
    pub bytes: Vec<u8>,
}

/// `-include-file=zipName,sourcePath` entries plus icons referenced by
/// `[IconFile("…")]` (resolved beside the class source).
pub fn collect(args: &CompcArgs, roots: &Roots) -> Result<Vec<ExtraFile>, String> {
    let mut out: Vec<ExtraFile> = Vec::new();
    for pair in &args.include_files {
        let Some((name, source)) = pair.split_once(',') else {
            continue;
        };
        let bytes = std::fs::read(source.trim())
            .map_err(|e| format!("could not read include-file '{source}': {e}"))?;
        push(&mut out, name.trim(), bytes);
    }
    for root in &roots.sources {
        let Ok(text) = std::fs::read_to_string(&root.path) else {
            continue;
        };
        let base = root.path.parent().unwrap_or_else(|| Path::new("."));
        for icon in icons(&text) {
            let name = match root.source_name.rsplit_once('/') {
                Some((dir, _)) => format!("{dir}/{icon}"),
                None => icon.clone(),
            };
            if out.iter().any(|entry| entry.name == name) {
                continue;
            }
            if let Ok(bytes) = std::fs::read(base.join(&icon)) {
                push(&mut out, &name, bytes);
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn push(out: &mut Vec<ExtraFile>, name: &str, bytes: Vec<u8>) {
    if name.is_empty() || name == "catalog.xml" || name == "library.swf" {
        return;
    }
    out.push(ExtraFile {
        name: name.to_string(),
        bytes,
    });
}

/// `[IconFile("…")]` payload names in source order.
fn icons(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("[IconFile(") {
        let tail = &rest[at + "[IconFile(".len()..];
        let Some(end) = tail.find(')') else {
            break;
        };
        out.push(tail[..end].trim().trim_matches('"').to_string());
        rest = &tail[end..];
    }
    out
}
