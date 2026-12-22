//! Default-on SWC catalog disk cache (follow-up): real
//! `mxmlc` subprocess compiles against the reference SDK with
//! the cache env controlled per child. Covers default-on
//! write/read under `XDG_CACHE_HOME`, `FLEX_CATALOG_CACHE=off`
//! writing nothing, an unwritable cache dir never failing the
//! compile, and a corrupt entry healing on the next run. All
//! outputs are byte-compared against the opt-out compile.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

const TINY_AS: &str = r"package
{
import flash.display.Sprite;
public class TinyMain extends Sprite
{
    public function TinyMain() { super(); }
}
}
";

fn exe() -> PathBuf {
    golden_harness::corpus::bin_exe("CARGO_BIN_EXE_ashworks-compat")
}

/// Reference SDK home, or a visible skip (protocol).
fn sdk_home() -> Option<PathBuf> {
    golden_harness::reference_sdk::reference_sdk_home_or_skip("catalog_cache_disk")
}

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "mxmlc-catalog-cache-{name}-{}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// One compile of `TinyMain.as` in `dir`; `envs` are layered over
/// a cleaned cache-env base (inherited gate env must not leak).
fn compile(dir: &Path, sdk: &Path, envs: &[(&str, &str)]) -> Vec<u8> {
    std::fs::write(dir.join("TinyMain.as"), TINY_AS).expect("write fixture");
    let mut command = Command::new(exe());
    command.arg("mxmlc");
    command
        .current_dir(dir)
        .env("FLEX_HOME", sdk)
        .env("PLAYERGLOBAL_HOME", sdk.join("frameworks/libs/player"))
        .env_remove("FLEX_CATALOG_CACHE")
        .env_remove("FLEX_CATALOG_CACHE_DIR")
        .env_remove("XDG_CACHE_HOME")
        .args(["-target-player=10.2", "-output=output.swf", "TinyMain.as"]);
    for (key, value) in envs {
        command.env(key, value);
    }
    let output = command.output().expect("run mxmlc");
    assert!(
        output.status.success(),
        "compile failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    std::fs::read(dir.join("output.swf")).expect("output.swf written")
}

fn fcat_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(&current) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|ext| ext == "fcat") {
                    out.push(path);
                }
            }
        }
    }
    out.sort();
    out
}

#[test]
fn default_on_writes_and_reads_under_xdg() {
    let Some(sdk) = sdk_home() else { return };
    let dir = scratch("xdg");
    let xdg = dir.join("xdg-cache");
    let envs = [("XDG_CACHE_HOME", xdg.to_string_lossy().into_owned())];
    let env_refs: Vec<(&str, &str)> = envs.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let cold = compile(&dir, &sdk, &env_refs);
    let catalogs = xdg.join("ashworks/catalogs");
    let written = fcat_files(&catalogs);
    assert!(
        !written.is_empty(),
        "default-on compile must populate {catalogs:?}"
    );
    let warm = compile(&dir, &sdk, &env_refs);
    assert_eq!(cold, warm, "warm-cache compile must be byte-identical");
}

#[test]
fn opt_out_writes_nothing() {
    let Some(sdk) = sdk_home() else { return };
    let dir = scratch("off");
    let cache_dir = dir.join("catalog-cache");
    let xdg = dir.join("xdg-cache");
    let envs = [
        ("FLEX_CATALOG_CACHE", "off".to_string()),
        (
            "FLEX_CATALOG_CACHE_DIR",
            cache_dir.to_string_lossy().into_owned(),
        ),
        ("XDG_CACHE_HOME", xdg.to_string_lossy().into_owned()),
    ];
    let env_refs: Vec<(&str, &str)> = envs.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let _swf = compile(&dir, &sdk, &env_refs);
    assert!(
        fcat_files(&dir).is_empty(),
        "FLEX_CATALOG_CACHE=off must write no catalog entries anywhere"
    );
}

#[test]
fn unwritable_cache_dir_still_compiles() {
    let Some(sdk) = sdk_home() else { return };
    let dir = scratch("unwritable");
    std::fs::write(dir.join("afile"), b"not a directory").expect("write blocker file");
    let bad_dir = dir.join("afile/sub");
    let envs = [(
        "FLEX_CATALOG_CACHE_DIR",
        bad_dir.to_string_lossy().into_owned(),
    )];
    let env_refs: Vec<(&str, &str)> = envs.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let with_bad_cache = compile(&dir, &sdk, &env_refs);
    let reference = compile(&dir, &sdk, &[("FLEX_CATALOG_CACHE", "off")]);
    assert_eq!(
        with_bad_cache, reference,
        "unwritable cache dir must not change output"
    );
}

#[test]
fn corrupt_entry_heals_on_next_run() {
    let Some(sdk) = sdk_home() else { return };
    let dir = scratch("corrupt");
    let cache_dir = dir.join("catalog-cache");
    let envs = [(
        "FLEX_CATALOG_CACHE_DIR",
        cache_dir.to_string_lossy().into_owned(),
    )];
    let env_refs: Vec<(&str, &str)> = envs.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let cold = compile(&dir, &sdk, &env_refs);
    let files = fcat_files(&cache_dir);
    assert!(!files.is_empty(), "first compile must populate the cache");
    for file in &files {
        std::fs::write(file, b"garbage-not-a-catalog").expect("corrupt entry");
    }
    let healed = compile(&dir, &sdk, &env_refs);
    assert_eq!(cold, healed, "corrupt entries must miss, never poison");
    for file in &files {
        let bytes = std::fs::read(file).expect("entry still present");
        assert_ne!(
            bytes, b"garbage-not-a-catalog",
            "corrupt entry must be re-stored (healed): {file:?}"
        );
    }
}
