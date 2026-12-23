//! ClasspathOverlap display in the compc payload harvest:
//! `Driver.warnings` surface on the build
//! stderr channel (`CompilerAPI.java:1449-1452` position inside
//! `compile`), suppressed when `allow_source_path_overlap` is set.

use std::path::{Path, PathBuf};

use ash_compiler::compc::args::CompcInvocation;
use ash_compiler::compc::config::Config;
use ash_compiler::compc::library;
use ash_compiler::compc::roots::{RootSource, Roots};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("compc-overlap-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn canon(path: &Path) -> String {
    std::fs::canonicalize(path)
        .expect("canon")
        .to_string_lossy()
        .into_owned()
}

fn build_with_overlap(allow_overlap: bool) -> String {
    let dir = scratch(if allow_overlap { "allow" } else { "warn" });
    let base = dir.join("src");
    let sub = base.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::create_dir_all(dir.join("flexlib/libs")).unwrap();
    let helper = base.join("Helper.as");
    std::fs::write(&helper, "package { public class Helper {} }\n").unwrap();
    let out = dir.join("out");
    let args = CompcInvocation {
        output: Some(out.to_string_lossy().into_owned()),
        directory: true,
        source_path: vec![
            base.to_string_lossy().into_owned(),
            sub.to_string_lossy().into_owned(),
        ],
        ..CompcInvocation::default()
    };
    let config = Config {
        flexlib: dir.join("flexlib").to_string_lossy().into_owned(),
        target_player: "11.1".to_string(),
        locales: Vec::new(),
        library_path: Vec::new(),
        keep_as3_metadata: Vec::new(),
        debug: true,
        omit_trace_statements: true,
        optimize: true,
        strict: true,
        allow_source_path_overlap: allow_overlap,
        benchmark: false,
        benchmark_compiler_details: 0,
        texts: Vec::new(),
    };
    let roots = Roots {
        sources: vec![RootSource {
            path: helper,
            qname: "Helper".to_string(),
            source_name: "Helper".to_string(),
        }],
        components: Vec::new(),
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    library::build(&args, &config, &roots, &mut stdout, &mut stderr).unwrap();
    let expected = format!(
        "Warning: Source path entry, '{}', is a subdirectory of source path entry, '{}'.",
        canon(&sub),
        canon(&base)
    );
    if allow_overlap {
        assert!(!stderr.contains("Source path entry"), "{stderr}");
    } else {
        assert!(stderr.contains(&expected), "{stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
    stderr
}

#[test]
fn overlap_warns_on_build_stderr_by_default() {
    build_with_overlap(false);
}

#[test]
fn allow_overlap_suppresses_build_warning() {
    build_with_overlap(true);
}

#[test]
fn cli_flag_parses() {
    let parsed = CompcInvocation::parse(&["--compiler.allow-source-path-overlap=true".to_string()])
        .expect("parse");
    assert_eq!(parsed.allow_source_path_overlap, Some(true));
}
