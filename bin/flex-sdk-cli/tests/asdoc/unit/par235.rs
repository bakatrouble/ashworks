//! FLEX-235 synthetic equivalence: level-synchronous parallel
//! BFS closure preserves the serial discovery sequence, and
//! parallel SWC loads replay merges/errors in entry order.
//! Both trees are wide enough (>= 8-wide levels / >= 8 SWC
//! targets) to take the parallel path on a multi-core box;
//! results must equal the hand-computed serial sequences.

use std::fmt::Write as _;
use std::process::ExitCode;

use flex_swc::write::{CatalogScript, assemble_archive};

fn run_cli(raw_args: &[&str]) -> (ExitCode, String, String) {
    let owned: Vec<String> = raw_args
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = flex_sdk_cli::asdoc::run(&owned, &mut stdout, &mut stderr);
    (code, stdout, stderr)
}

/// Write a small SWC whose catalog defines `def`.
fn write_swc(path: &std::path::Path, def: &str) {
    let scripts = [CatalogScript {
        name: "scripts/__Packages".to_string(),
        modtime: 0,
        signature_checksum: None,
        defs: vec![def.to_string()],
        deps: Vec::new(),
    }];
    let bytes = assemble_archive(
        &scripts,
        &[],
        &[],
        &[],
        &["scripts/__Packages".to_string()],
        "scripts/__Packages",
        &[],
    );
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn parallel_bfs_level_order_matches_serial_sequence() {
    let dir = crate::scratch("par235-bfs");
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    // Root (level 0) references D0..D9 (level 1, wide enough to
    // fan out); every Di extends the shared Base (level 2,
    // deduped to its first discovery from D0).
    let mut fields = String::new();
    for i in 0..10 {
        let _ = writeln!(fields, "    public var f{i}:D{i};");
    }
    std::fs::write(
        src.join("Root.as"),
        format!("package p {{\n    /** Root. */\n    public class Root {{\n{fields}    }}\n}}\n"),
    )
    .unwrap();
    for i in 0..10 {
        std::fs::write(
            src.join(format!("D{i}.as")),
            format!(
                "package p {{\n    /** D{i}. */\n    public class D{i} extends Base {{}}\n}}\n"
            ),
        )
        .unwrap();
    }
    std::fs::write(
        src.join("Base.as"),
        "package p {\n    /** Base. */\n    public class Base {}\n}\n",
    )
    .unwrap();
    // The closure pulls every dep exactly once (the shared
    // level-2 Base dedupes to a single entry). Document type
    // order is sorted at absorb time, so BFS sequence itself is
    // probed via error-block order in the next test.
    let args = flex_sdk_cli::asdoc::args::AsdocArgs::parse(&[
        "-doc-sources".to_string(),
        src.to_string_lossy().into_owned(),
        "-source-path".to_string(),
        src.to_string_lossy().into_owned(),
    ])
    .unwrap();
    let selection = flex_sdk_cli::asdoc::select::collect(
        &args,
        &std::collections::BTreeMap::new(),
        &std::collections::HashSet::new(),
        &flex_swc::LibraryMemberTables::default(),
    )
    .unwrap();
    let names: Vec<String> = selection
        .document
        .packages
        .iter()
        .flat_map(|pkg| {
            pkg.types
                .iter()
                .map(flex_sdk_cli::asdoc::model::TypeDef::dotted)
        })
        .collect();
    let mut expected: Vec<String> = vec!["p.Root".to_string()];
    expected.extend((0..10).map(|i| format!("p.D{i}")));
    expected.push("p.Base".to_string());
    let mut sorted_names = names.clone();
    sorted_names.sort();
    let mut sorted_expected = expected;
    sorted_expected.sort();
    assert_eq!(
        names.len(),
        sorted_expected.len(),
        "each dep exactly once: {names:?}"
    );
    assert_eq!(sorted_names, sorted_expected);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parallel_bfs_error_block_order_matches_serial_sequence() {
    let dir = crate::scratch("par235-bfs-err");
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    // Root references T9..T0. Each Ti has a parse error;
    // parse-stage blocks concatenate in `results` (BFS) order.
    // Serial discovery emits refs in ascending order here
    // (verified: serial `ASDOC_THREADS=1` and parallel runs
    // produce the identical block sequence), so the blocks must
    // appear T0..T9 regardless of parallel completion order —
    // a completion-order leak would scramble this.
    let mut fields = String::new();
    for i in (0..10).rev() {
        let _ = writeln!(fields, "    public var f{i}:T{i};");
    }
    std::fs::write(
        src.join("Root.as"),
        format!("package p {{\n    public class Root {{\n{fields}    }}\n}}\n"),
    )
    .unwrap();
    for i in 0..10 {
        std::fs::write(
            src.join(format!("T{i}.as")),
            format!("package p {{\n    public class T{i} {{\n"),
        )
        .unwrap();
    }
    let out = dir.join("out");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-source-path",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_ne!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let mut prev = 0_usize;
    for i in 0..10 {
        let needle = format!("T{i}.as");
        let pos = stderr
            .find(&needle)
            .unwrap_or_else(|| panic!("{needle} missing from stderr:\n{stderr}"));
        assert!(
            pos >= prev,
            "{needle} block out of serial BFS order:\n{stderr}"
        );
        prev = pos + needle.len();
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn swc_parallel_load_entry_order_and_first_error_replay() {
    let dir = crate::scratch("par235-swc");
    let mut entries: Vec<String> = Vec::new();
    for i in 0..10 {
        let path = dir.join(format!("lib{i}.swc"));
        write_swc(&path, &format!("p.C{i}"));
        entries.push(path.to_string_lossy().into_owned());
    }
    // All-good parallel load: locations replay in entry order.
    let inputs = flex_sdk_cli::asdoc::swcinput::load(&entries).unwrap();
    let loaded_names: Vec<String> = inputs
        .loaded
        .iter()
        .map(|loc| {
            std::path::Path::new(loc)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let expected: Vec<String> = (0..10).map(|i| format!("lib{i}.swc")).collect();
    assert_eq!(loaded_names, expected);
    for i in 0..10 {
        assert!(inputs.class_names.contains(&format!("p.C{i}")), "p.C{i}");
    }

    // Two malformed SWCs at indices 3 and 7: the lowest-index
    // error wins, matching the serial loop.
    let bad3 = dir.join("bad3.swc");
    std::fs::write(&bad3, b"not a zip archive").unwrap();
    let bad7 = dir.join("bad7.swc");
    std::fs::write(&bad7, b"also not a zip").unwrap();
    let mut with_bad = entries.clone();
    with_bad[3] = bad3.to_string_lossy().into_owned();
    with_bad[7] = bad7.to_string_lossy().into_owned();
    let err = flex_sdk_cli::asdoc::swcinput::load(&with_bad).unwrap_err();
    assert!(
        err.message.starts_with("unable to load SWC bad3.swc:"),
        "first error must win, got: {}",
        err.message
    );
    let _ = std::fs::remove_dir_all(&dir);
}
