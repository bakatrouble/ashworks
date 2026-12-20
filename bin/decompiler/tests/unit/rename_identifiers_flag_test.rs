// SPDX-License-Identifier: LGPL-3.0-or-later
//!  `--rename-identifiers` CLI tests:
//! opt-in rename on export/decompile, rename-map
//! report, exit codes, determinism, and the
//! flag-off path staying unchanged.

use std::process::ExitCode;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Class, Instance, Script, Trait};

use super::write_swf;
use crate::fixtures::{swf_with_tags, tag_bytes, temp_dir};

/// SWF whose only class is `9bad.pkg.9Class`
/// extending `Sprite`.
#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn obfuscated_swf() -> Vec<u8> {
    let abc = Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![
                b"".to_vec(),
                b"9bad.pkg".to_vec(),
                b"9Class".to_vec(),
                b"Sprite".to_vec(),
                b"void".to_vec(),
            ],
            namespaces: vec![(0, 0), (22, 1)],
            ns_sets: vec![vec![0], vec![1]],
            multinames: vec![
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 1, name: 2 },
                Multiname::QName { ns: 1, name: 3 },
                Multiname::Multiname { name: 4, ns_set: 1 },
            ],
        },
        methods: vec![ash_abc_core::structured::Method {
            return_type: 3,
            params: vec![],
            name: 3,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        }],
        metadata: vec![],
        instances: vec![Instance {
            name: 1,
            super_name: 2,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 0,
            traits: vec![],
        }],
        classes: vec![Class {
            init_method: 0,
            traits: vec![],
        }],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![Trait {
                name: 1,
                kind: 4,
                slot_or_disp: 0,
                type_or_target: 0,
                value: 0,
                value_kind: 0,
                metadata: None,
            }],
        }],
        bodies: vec![],
    };
    let abc_bytes = ash_abc_core::structured::encode_abc(&abc).unwrap();
    swf_with_tags(&[tag_bytes(69, &[0x08, 0, 0, 0]), tag_bytes(72, &abc_bytes)])
}

/// Reads every file under `root` as (relative, bytes).
#[allow(clippy::unwrap_used, reason = "test fixtures are tiny and local")]
fn read_tree(root: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap() {
            let entry = entry.unwrap();
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                files.push((
                    p.strip_prefix(root).unwrap().display().to_string(),
                    std::fs::read(&p).unwrap(),
                ));
            }
        }
    }
    files.sort();
    files
}

#[allow(clippy::unwrap_used, reason = "test assertions parse our own JSON")]
fn run_export(
    dir: &std::path::Path,
    tag: &str,
    extra: &[&str],
) -> (ExitCode, String, String, std::path::PathBuf) {
    let path = write_swf(dir, "clip.swf", &obfuscated_swf());
    let out = dir.join(tag);
    let mut args: Vec<String> = vec![
        "export-as3".to_string(),
        path.display().to_string(),
        "--output".to_string(),
        out.display().to_string(),
    ];
    args.extend(extra.iter().map(|s| (*s).to_string()));
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = ash_decompiler::run(&args, &mut stdout, &mut stderr);
    (code, stdout, stderr, out)
}

#[test]
fn rename_bogus_mode_exits_two() {
    let dir = temp_dir("rename-bogus");
    let (code, _stdout, stderr, _out) = run_export(&dir, "out", &["--rename-identifiers=bogus"]);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(stderr.contains("invalid rename mode"), "{stderr:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rename_map_without_rename_exits_two() {
    let dir = temp_dir("rename-map-alone");
    let map = dir.join("map.json");
    let map_arg = format!("--rename-map={}", map.display());
    let (code, _stdout, stderr, _out) = run_export(&dir, "out", &[&map_arg]);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(
        stderr.contains("--rename-map requires --rename-identifiers"),
        "{stderr:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[allow(clippy::unwrap_used, reason = "test assertions parse our own JSON")]
fn rename_export_applies_map_and_writes_report() {
    let dir = temp_dir("rename-export");
    let map_path = dir.join("map.json");
    let map_arg = format!("--rename-map={}", map_path.display());
    let (code, _stdout, stderr, out) =
        run_export(&dir, "renamed", &["--rename-identifiers", &map_arg]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let files = read_tree(&out);
    let all_text: String = files
        .iter()
        .map(|(_name, bytes)| String::from_utf8_lossy(bytes).into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all_text.contains("class_1"), "renamed export: {all_text}");
    assert!(!all_text.contains("9Class"), "old name gone: {all_text}");
    assert!(
        files.iter().any(|(name, _)| name.contains("class_1")),
        "renamed file path present: {:?}",
        files.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
    let report_text = std::fs::read_to_string(&map_path).unwrap();
    let report: serde_json::Value = serde_json::from_str(&report_text).unwrap();
    assert_eq!(report["9Class"], serde_json::json!("class_1"), "{report}");
    assert_eq!(report["9bad"], serde_json::json!("package_1"), "{report}");
    assert_eq!(
        report["9bad.pkg"],
        serde_json::json!("package_1.pkg"),
        "{report}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rename_export_is_deterministic() {
    let dir = temp_dir("rename-determinism");
    let (code_a, _, stderr_a, out_a) =
        run_export(&dir, "run-a", &["--rename-identifiers=typenumber"]);
    assert_eq!(code_a, ExitCode::SUCCESS, "{stderr_a}");
    let (code_b, _, stderr_b, out_b) =
        run_export(&dir, "run-b", &["--rename-identifiers=typenumber"]);
    assert_eq!(code_b, ExitCode::SUCCESS, "{stderr_b}");
    assert_eq!(read_tree(&out_a), read_tree(&out_b));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rename_off_output_differs_and_keeps_original() {
    let dir = temp_dir("rename-off");
    let (code_off, _, stderr_off, out_off) = run_export(&dir, "off", &[]);
    assert_eq!(code_off, ExitCode::SUCCESS, "{stderr_off}");
    let off_tree = read_tree(&out_off);
    let (code_on, _, stderr_on, out_on) =
        run_export(&dir, "on", &["--rename-identifiers=heuristic"]);
    assert_eq!(code_on, ExitCode::SUCCESS, "{stderr_on}");
    assert_ne!(off_tree, read_tree(&out_on));
    let on_text: String = read_tree(&out_on)
        .iter()
        .map(|(_n, b)| String::from_utf8_lossy(b).into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    // Heuristic: superclass Sprite taken -> Sprite_1.
    assert!(on_text.contains("Sprite_1"), "heuristic export: {on_text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rename_decompile_succeeds() {
    let dir = temp_dir("rename-decompile");
    let path = write_swf(&dir, "clip.swf", &obfuscated_swf());
    let out = dir.join("movie.xfl");
    let (code, stdout, stderr) = {
        let mut so = String::new();
        let mut se = String::new();
        let code = ash_decompiler::run(
            &[
                "decompile".to_string(),
                path.display().to_string(),
                "--output".to_string(),
                out.display().to_string(),
                "--rename-identifiers".to_string(),
            ],
            &mut so,
            &mut se,
        );
        (code, so, se)
    };
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stdout.contains("decompiled"), "{stdout:?}");
    let package = ash_xfl::XflPackage::open(&out).expect("flex-xfl opens the package");
    assert!(package.parse_document().is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}
