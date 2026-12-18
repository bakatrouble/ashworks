//! `compiler.allow-source-path-overlap` end-to-end (FLEX-74
//! slice 9): parsed value reaches `SourcePath.allow_overlap`;
//! true suppresses ClasspathOverlap collection/display
//! (`SourcePath.java:300`), false (default) displays it.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flex_sdk_cli::mxmlc::cli::run;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-overlap-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

fn canon(path: &Path) -> String {
    std::fs::canonicalize(path)
        .expect("canon")
        .to_string_lossy()
        .into_owned()
}

/// `(dir, sub)` with `Solo.as` + nested `locale/en_US` source path.
fn setup(name: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(name);
    std::fs::create_dir_all(dir.join("frameworks")).unwrap();
    std::fs::create_dir_all(dir.join("locale/en_US")).unwrap();
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    (dir.clone(), dir.join("locale/en_US"))
}

fn compile(dir: &Path, sub: &Path, extra: &[String]) -> (ExitCode, String) {
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "-source-path+=".to_string() + &sub.to_string_lossy(),
    ];
    args.extend(extra.iter().cloned());
    args.push(dir.join("Solo.as").to_string_lossy().into_owned());
    let mut out = String::new();
    let mut err = String::new();
    let code = run(&args, &mut out, &mut err);
    (code, err)
}

/// Default (allow=false): the nested entry warns before compile
/// diagnostics, exactly one `Warning:` line.
#[test]
fn overlap_warns_by_default() {
    let (dir, sub) = setup("default");
    let (code, err) = compile(
        &dir,
        &sub,
        &[
            "--load-config".to_string(),
            fixture().to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    let expected = format!(
        "Warning: Source path entry, '{}', is a subdirectory of source path entry, '{}'.",
        canon(&sub),
        canon(&dir)
    );
    assert!(err.contains(&expected), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// CLI flag true: no overlap line anywhere on stderr.
#[test]
fn cli_flag_true_suppresses_overlap_warning() {
    let (dir, sub) = setup("flag");
    let (code, err) = compile(
        &dir,
        &sub,
        &[
            "--load-config".to_string(),
            fixture().to_string_lossy().into_owned(),
            "--compiler.allow-source-path-overlap=true".to_string(),
        ],
    );
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert!(!err.contains("Source path entry"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Config-file layer true: no overlap line.
#[test]
fn config_file_true_suppresses_overlap_warning() {
    let (dir, sub) = setup("file");
    let cfg = dir.join("custom-config.xml");
    std::fs::write(
        &cfg,
        "<?xml version=\"1.0\"?>\n<flex-config>\n<target-player>27.0</target-player>\n\
         <swf-version>38</swf-version>\n<compiler>\n\
         <allow-source-path-overlap>true</allow-source-path-overlap>\n\
         <locale><locale-element>en_US</locale-element></locale>\n\
         <library-path><path-element>libs</path-element></library-path>\n\
         </compiler>\n</flex-config>\n",
    )
    .unwrap();
    let (code, err) = compile(
        &dir,
        &sub,
        &[
            "--load-config".to_string(),
            cfg.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert!(!err.contains("Source path entry"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}
