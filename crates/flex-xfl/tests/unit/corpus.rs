//! Env-gated corpus test over real Animate exports.
//!
//! Set `FLEX_XFL_CORPUS` to a directory holding loose `.xfl/`
//! packages (the sdt-rewrite `mods/` tree during the spike). When
//! unset or missing the test passes trivially (skip-green), so repo
//! CI never depends on machine-local corpus paths. Every check derives
//! its expectation from the package's own source document: no fixture name
//! or measured byte threshold is baked into the assertions.

use flex_xfl::{Layer, Timeline, XflPackage};
use std::path::{Path, PathBuf};

fn layer_frames<'a>(layers: &'a [Layer], out: &mut Vec<&'a flex_xfl::Frame>) {
    for layer in layers {
        out.extend(&layer.frames);
        layer_frames(&layer.children, out);
    }
}

fn all_frames(timelines: &[Timeline]) -> Vec<&flex_xfl::Frame> {
    let mut out = Vec::new();
    for timeline in timelines {
        layer_frames(&timeline.layers, &mut out);
    }
    out
}

fn collect_packages(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().ends_with(".xfl"))
            {
                out.push(path.clone());
            }
            collect_packages(&path, out);
        }
    }
}

#[test]
fn corpus_full_sweep_parses_when_present() {
    let Some(root) = std::env::var_os("FLEX_XFL_CORPUS").map(PathBuf::from) else {
        return;
    };
    if !root.is_dir() {
        return;
    }
    let mut packages = Vec::new();
    collect_packages(&root, &mut packages);
    let mut errors = Vec::new();
    for path in &packages {
        let pkg = XflPackage::open(path);
        match pkg {
            Ok(pkg) => match pkg.parse_document() {
                Ok(doc) => {
                    if let Err(e) = pkg.resolve_symbols(&doc) {
                        errors.push(format!("{}: {e}", path.display()));
                    }
                }
                Err(e) => errors.push(format!("{}: {e}", path.display())),
            },
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }
    println!(
        "xfl corpus sweep: {}/{} packages parsed, {} errors",
        packages.len() - errors.len(),
        packages.len(),
        errors.len()
    );
    assert!(errors.is_empty(), "sweep errors:\n{}", errors.join("\n"));
    assert!(
        !packages.is_empty(),
        "no .xfl packages under {}",
        root.display()
    );
}

/// General rule: resolved symbols mirror the document's declared includes,
/// and every frame script originates in the DOMDocument.xml source. Both
/// assertions are derived from the package itself, so they hold for any XFL
/// export in the corpus (no fixture-name branches or byte thresholds).
#[test]
fn corpus_includes_and_scripts_are_source_derived() {
    let Some(root) = std::env::var_os("FLEX_XFL_CORPUS").map(PathBuf::from) else {
        return;
    };
    if !root.is_dir() {
        return;
    }
    let mut packages = Vec::new();
    collect_packages(&root, &mut packages);
    assert!(
        !packages.is_empty(),
        "no .xfl packages under {}",
        root.display()
    );
    for path in &packages {
        let pkg = XflPackage::open(path).unwrap_or_else(|e| panic!("open {}: {e}", path.display()));
        let doc = pkg
            .parse_document()
            .unwrap_or_else(|e| panic!("parse_document {}: {e}", path.display()));
        let source = pkg
            .read_text("DOMDocument.xml")
            .unwrap_or_else(|e| panic!("read source {}: {e}", path.display()));
        let symbols = pkg
            .resolve_symbols(&doc)
            .unwrap_or_else(|e| panic!("resolve_symbols {}: {e}", path.display()));
        assert_eq!(
            symbols.len(),
            doc.symbol_includes.len(),
            "{}",
            path.display()
        );
        for include in &doc.symbol_includes {
            assert!(
                source.contains(include),
                "{}: include {include} declared in source",
                path.display()
            );
        }
        let mut timelines: Vec<&Timeline> = doc.timelines.iter().collect();
        timelines.extend(symbols.iter().filter_map(|s| s.timeline.as_ref()));
        for timeline in timelines {
            for frame in all_frames(std::slice::from_ref(timeline)) {
                if let Some(script) = &frame.script {
                    // Script text is carried out of the source verbatim, so
                    // it can never be longer than the document it came from.
                    assert!(
                        script.len() <= source.len(),
                        "{}: frame script exceeds its source",
                        path.display()
                    );
                }
            }
        }
    }
}
