//! Env-gated corpus test over real Animate exports.
//!
//! Set `FLEX_XFL_CORPUS` to a directory holding loose `.xfl/`
//! packages (the sdt-rewrite `mods/` tree during the spike). When
//! unset or missing the test passes trivially (skip-green), so repo
//! CI never depends on machine-local corpus paths. Curated subset
//! (chosen from the measured census): smallest packages
//! (BreathCounter 9 entries, ToggleHim/Mod, settingsLoaderEx),
//! shape-heavy EyeMakeupV1 (339 entries), and animtoolsV40
//! (79 entries, ~475KB frame script) as stress.

use flex_xfl::{DomDocument, Layer, Timeline, XflPackage};
use std::path::{Path, PathBuf};

fn walk(dir: &Path, name: &str, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == name) {
                found.push(path.clone());
            }
            walk(&path, name, found);
        }
    }
}

fn find_package(root: &Path, name: &str, prefer: &str) -> Option<PathBuf> {
    let mut found = Vec::new();
    walk(root, name, &mut found);
    found
        .iter()
        .find(|p| p.to_string_lossy().contains(prefer))
        .or_else(|| found.first())
        .cloned()
}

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

fn parse_package(path: &Path) -> (DomDocument, Vec<flex_xfl::SymbolItem>) {
    let pkg = XflPackage::open(path).unwrap_or_else(|e| panic!("open {}: {e}", path.display()));
    let doc = pkg
        .parse_document()
        .unwrap_or_else(|e| panic!("parse_document {}: {e}", path.display()));
    assert!(
        !doc.timelines.is_empty(),
        "{}: no timelines",
        path.display()
    );
    let symbols = pkg
        .resolve_symbols(&doc)
        .unwrap_or_else(|e| panic!("resolve_symbols {}: {e}", path.display()));
    assert_eq!(
        symbols.len(),
        doc.symbol_includes.len(),
        "{}",
        path.display()
    );
    (doc, symbols)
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

#[test]
fn corpus_subset_parses_when_present() {
    let Some(root) = std::env::var_os("FLEX_XFL_CORPUS").map(PathBuf::from) else {
        return;
    };
    if !root.is_dir() {
        return;
    }
    for (name, prefer) in [
        ("BreathCounter.xfl", "BreathCounter"),
        ("Mod.xfl", "ToggleHim"),
        ("settingsLoaderEx.xfl", "settingsLoaderEx"),
        ("EyeMakeupV1.xfl", "EyeMakeupV1"),
        ("animtoolsV40.xfl", "animtoolsV40"),
    ] {
        let path = find_package(&root, name, prefer)
            .unwrap_or_else(|| panic!("corpus package {name} not found under {}", root.display()));
        let (doc, symbols) = parse_package(&path);
        if name == "EyeMakeupV1.xfl" {
            assert!(symbols.len() > 100, "EyeMakeup symbols: {}", symbols.len());
        }
        if name == "animtoolsV40.xfl" {
            let mut max_script = 0usize;
            let mut timelines: Vec<&Timeline> = doc.timelines.iter().collect();
            timelines.extend(symbols.iter().filter_map(|s| s.timeline.as_ref()));
            for timeline in timelines {
                for frame in all_frames(std::slice::from_ref(timeline)) {
                    if let Some(script) = &frame.script {
                        max_script = max_script.max(script.len());
                    }
                }
            }
            assert!(max_script > 100_000, "animtools script bytes: {max_script}");
        }
    }
}
