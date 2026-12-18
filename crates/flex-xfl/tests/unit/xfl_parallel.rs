//! Parallel write/resolve equivalence: the
//! jobs-aware paths must produce byte-identical
//! trees (duplicate href last-wins included),
//! identical first errors in symbol/include
//! order, and identical partial trees on write
//! error, at every thread count.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use flex_xfl::write::{write_package_dir_with_files, write_package_dir_with_files_and_jobs};
use flex_xfl::{DomDocument, RawAttrs, Stage, SymbolItem, SymbolType, XflError, XflPackage};

use super::xfl::scratch;

fn raw(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

fn document(includes: Vec<String>) -> DomDocument {
    DomDocument {
        stage: Stage::default(),
        raw_attrs: RawAttrs::new(),
        folders: Vec::new(),
        media: Vec::new(),
        fonts: Vec::new(),
        symbol_includes: includes,
        timelines: Vec::new(),
    }
}

fn symbol(name: &str, marker: &str) -> SymbolItem {
    SymbolItem {
        name: Some(name.to_string()),
        symbol_type: SymbolType::MovieClip,
        linkage_attrs: raw(&[("linkageClassName", marker)]),
        scale_grid_corners: None,
        component_params: Vec::new(),
        parameters_xml: Some(format!("<property id=\"{marker}\"/>")),
        class_properties_xml: None,
        custom_icon: None,
        timeline: None,
        raw_attrs: BTreeMap::new(),
    }
}

/// Sorted (relative path, bytes) pairs for a tree.
fn tree(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap())
            .collect();
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, base, out);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    if root.exists() {
        walk(root, root, &mut out);
    }
    out
}

fn fresh_dir(name: &str) -> PathBuf {
    let dir = scratch(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn write_parallel_matches_serial_tree_incl_duplicate_href() {
    let mut symbols: Vec<(String, SymbolItem)> = (0..24)
        .map(|i| {
            (
                format!("Sub{}/Sym{i}", i % 3),
                symbol(&format!("Sym{i}"), &format!("marker-{i}")),
            )
        })
        .collect();
    // Duplicate href: the later occurrence must win.
    symbols.push(("Sub1/Sym1".to_string(), symbol("Sym1Late", "marker-late")));
    let doc = document(symbols.iter().map(|(href, _)| href.clone()).collect());
    let extras = vec![("bin/dat0.bin".to_string(), vec![7u8, 8, 9])];

    let serial_root = fresh_dir("par-write-serial");
    let parallel_root = fresh_dir("par-write-parallel");
    let default_root = fresh_dir("par-write-default");
    write_package_dir_with_files_and_jobs(&serial_root, &doc, &symbols, &extras, 1)
        .expect("serial write");
    write_package_dir_with_files_and_jobs(&parallel_root, &doc, &symbols, &extras, 4)
        .expect("parallel write");
    write_package_dir_with_files(&default_root, &doc, &symbols, &extras).expect("default write");

    let serial_tree = tree(&serial_root);
    assert_eq!(serial_tree, tree(&parallel_root), "jobs=4 tree != serial");
    assert_eq!(serial_tree, tree(&default_root), "default tree != serial");
    let dup = parallel_root.join("LIBRARY/Sub1/Sym1.xml");
    let dup_text = std::fs::read_to_string(&dup).unwrap();
    assert!(
        dup_text.contains("marker-late"),
        "duplicate href must keep last occurrence: {dup_text}"
    );
}

#[test]
fn write_error_precedence_and_partial_tree_match_serial() {
    let symbols = vec![
        ("Good0".to_string(), symbol("Good0", "good-0")),
        ("Dup".to_string(), symbol("DupFirst", "dup-first")),
        ("Blocked/Bad".to_string(), symbol("Bad", "bad")),
        ("Dup".to_string(), symbol("DupLate", "dup-late")),
        ("Good4".to_string(), symbol("Good4", "good-4")),
    ];
    let doc = document(symbols.iter().map(|(href, _)| href.clone()).collect());

    let run = |name: &str, jobs: usize| -> (String, Vec<(String, Vec<u8>)>) {
        let root = fresh_dir(name);
        // Pre-seed a regular file where the broken
        // symbol's parent directory must be created.
        std::fs::create_dir_all(root.join("LIBRARY")).unwrap();
        std::fs::write(root.join("LIBRARY/Blocked"), b"blocker").unwrap();
        let err = write_package_dir_with_files_and_jobs(&root, &doc, &symbols, &[], jobs)
            .expect_err("blocked parent dir must fail");
        (err.to_string(), tree(&root))
    };

    let (serial_err, serial_tree) = run("par-write-err-serial", 1);
    let (parallel_err, parallel_tree) = run("par-write-err-parallel", 4);
    assert_eq!(serial_err, parallel_err, "first error must match");
    assert_eq!(
        serial_tree, parallel_tree,
        "partial tree on error must match serial"
    );
    let names: Vec<&str> = parallel_tree.iter().map(|(rel, _)| rel.as_str()).collect();
    assert!(names.contains(&"DOMDocument.xml"), "doc written: {names:?}");
    assert!(
        names.contains(&"LIBRARY/Good0.xml"),
        "pre-error file: {names:?}"
    );
    assert!(
        !names.contains(&"LIBRARY/Good4.xml"),
        "post-error file must be absent: {names:?}"
    );
    let dup = parallel_tree
        .iter()
        .find(|(rel, _)| rel == "LIBRARY/Dup.xml")
        .map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned())
        .expect("first dup write landed before the error");
    assert!(
        dup.contains("dup-first") && !dup.contains("dup-late"),
        "dup keeps first write when the error precedes the late dup: {dup}"
    );
}

fn symbol_xml(name: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DOMSymbolItem name=\"{name}\" symbolType=\"graphic\"/>\n"
    )
}

fn resolve_package(name: &str, includes: &[&str], files: &[(&str, &str)]) -> (PathBuf, XflPackage) {
    let dir = fresh_dir(name);
    let mut doc_xml =
        String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DOMDocument><symbols>");
    for href in includes {
        let _ = write!(doc_xml, "<Include href=\"{href}\"/>");
    }
    doc_xml.push_str("</symbols></DOMDocument>\n");
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    for (rel, text) in files {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let package = XflPackage::open(&dir).unwrap();
    (dir, package)
}

#[test]
fn resolve_parallel_matches_serial_incl_retry_chain() {
    // Authored, bare (LIBRARY/ retry) and
    // extensionless (+.xml retry) includes, padded
    // past the tiny-input serial threshold.
    let mut includes: Vec<String> = vec![
        "LIBRARY/Alpha.xml".to_string(),
        "Beta.xml".to_string(),
        "Gamma/Delta".to_string(),
    ];
    let mut files: Vec<(String, String)> = vec![
        ("LIBRARY/Alpha.xml".to_string(), symbol_xml("Alpha")),
        ("LIBRARY/Beta.xml".to_string(), symbol_xml("Beta")),
        ("LIBRARY/Gamma/Delta.xml".to_string(), symbol_xml("Delta")),
    ];
    for i in 0..12 {
        includes.push(format!("LIBRARY/Gen{i}.xml"));
        files.push((
            format!("LIBRARY/Gen{i}.xml"),
            symbol_xml(&format!("Gen{i}")),
        ));
    }
    let include_refs: Vec<&str> = includes.iter().map(String::as_str).collect();
    let file_refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let (dir, package) = resolve_package("par-resolve-ok", &include_refs, &file_refs);
    let document = package.parse_document().unwrap();
    assert_eq!(document.symbol_includes.len(), includes.len());

    let serial = package.resolve_symbols_with_jobs(&document, 1).unwrap();
    for jobs in [2usize, 4, 8] {
        let parallel = package.resolve_symbols_with_jobs(&document, jobs).unwrap();
        assert_eq!(serial, parallel, "jobs={jobs} must match serial");
    }
    let default = package.resolve_symbols(&document).unwrap();
    assert_eq!(serial, default, "default must match serial");
    let names: Vec<&str> = serial
        .iter()
        .map(|s| s.name.as_deref().unwrap_or(""))
        .collect();
    assert_eq!(&names[..3], &["Alpha", "Beta", "Delta"]);
    assert_eq!(names.len(), includes.len());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn resolve_error_precedence_matches_serial() {
    let malformed = "<DOMSymbolItem name=\"Bad\"><timeline><layers>";
    let good: Vec<(String, String)> = (0..6)
        .map(|i| {
            (
                format!("LIBRARY/Good{i}.xml"),
                symbol_xml(&format!("Good{i}")),
            )
        })
        .collect();
    let good_includes: Vec<String> = (0..6).map(|i| format!("LIBRARY/Good{i}.xml")).collect();

    let check = |label: &str, includes: Vec<String>, expect_missing: bool| {
        let mut files: Vec<(String, String)> = vec![
            ("LIBRARY/Bad.xml".to_string(), malformed.to_string()),
            ("Bad.xml".to_string(), malformed.to_string()),
        ];
        files.append(&mut good.clone());
        let include_refs: Vec<&str> = includes.iter().map(String::as_str).collect();
        let file_refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        let (dir, package) = resolve_package(label, &include_refs, &file_refs);
        let document = package.parse_document().unwrap();
        let serial = package
            .resolve_symbols_with_jobs(&document, 1)
            .expect_err("must fail");
        let parallel = package
            .resolve_symbols_with_jobs(&document, 4)
            .expect_err("must fail");
        assert_eq!(
            serial.to_string(),
            parallel.to_string(),
            "{label}: first error in include order must match"
        );
        if expect_missing {
            assert!(
                matches!(parallel, XflError::MissingEntry(_)),
                "{label}: expected MissingEntry, got {parallel:?}"
            );
        } else {
            assert!(
                matches!(parallel, XflError::Xml { .. }),
                "{label}: expected Xml, got {parallel:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    };

    // Missing first, malformed second: missing wins.
    let mut includes = vec!["Nope/Missing".to_string(), "Bad.xml".to_string()];
    includes.extend(good_includes.clone());
    check("par-resolve-err-missing-first", includes, true);
    // Malformed first, missing second: parse error wins.
    let mut includes = vec!["Bad.xml".to_string(), "Nope/Missing".to_string()];
    includes.extend(good_includes);
    check("par-resolve-err-malformed-first", includes, false);
}
