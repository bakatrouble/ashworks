//! `--incremental-cache-dir` fingerprint wiring guards (FLEX-4
//! inc4): adapter-affecting CLI knobs must move the mxmlc options
//! fingerprint — `-define=` values, `-omit-trace-statements`, and
//! embed file contents — so a warm run after a flip equals a
//! clean compile under the new settings. Twin of the compc
//! omit-trace guard (which found that fingerprint missing the
//! knob there). See `docs/workflow/incremental.md`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flex_sdk_cli::mxmlc::cli::run;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-inc2-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn fixture_config() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

/// Masked tag dump (volatile `compilation_date` / `DebugId` masked,
/// as in `incremental_cache.rs`).
fn masked_tag_dump(swf_bytes: &[u8]) -> Vec<String> {
    let movie = swf::decompress_swf(swf_bytes).expect("decompress output.swf");
    let movie = swf::parse_swf(&movie).expect("parse output.swf");
    movie
        .tags
        .iter()
        .map(|tag| {
            let mut debug = format!("{tag:?}");
            if let Some(pos) = debug.find("compilation_date:") {
                let after = &debug[pos + "compilation_date:".len()..];
                let skipped = after.len() - after.trim_start().len();
                let value_start = pos + "compilation_date:".len() + skipped;
                let value_len = debug[value_start..]
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .map(char::len_utf8)
                    .sum::<usize>();
                debug.replace_range(value_start..value_start + value_len, "0");
            }
            if debug.starts_with("DebugId") {
                debug = "DebugId".to_string();
            }
            debug
        })
        .collect()
}

fn entry_files(cache: &Path) -> Vec<String> {
    let Ok(read) = std::fs::read_dir(cache.join("entries")) else {
        return Vec::new();
    };
    let mut names: Vec<String> = read
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Compile the single-file fixture in `dir` with extra flags,
/// returning the masked tag dump; the SWF is removed afterwards.
fn compile(dir: &Path, main: &str, extra: &[&str], cache: Option<&Path>) -> Vec<String> {
    let output = dir.join("out.swf");
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture_config().to_string_lossy().into_owned(),
        format!("-source-path={}", dir.display()),
        format!("-output={}", output.display()),
    ];
    if let Some(cache) = cache {
        args.push(format!("--incremental-cache-dir={}", cache.display()));
    }
    args.extend(extra.iter().map(|s| (*s).to_string()));
    args.push(dir.join(main).to_string_lossy().into_owned());
    let mut out = String::new();
    let mut err = String::new();
    let code = run(&args, &mut out, &mut err);
    assert_eq!(code, ExitCode::SUCCESS, "compile stderr: {err}");
    let bytes = std::fs::read(&output).expect("read SWF");
    std::fs::remove_file(&output).ok();
    masked_tag_dump(&bytes)
}

fn fixture(dir: &Path, main_text: &str) {
    std::fs::create_dir_all(dir.join("frameworks")).ok();
    std::fs::write(dir.join("Main.as"), main_text).expect("write Main.as");
}

#[test]
fn define_flip_invalidates_through_the_cache() {
    let dir = scratch("define");
    let cache = dir.join("cache");
    fixture(
        &dir,
        "package {\npublic class Main {\n\
         public function val():* { return CONFIG::FEAT; }\n\
         public function run():String { return \"x\"; }\n}\n}\n",
    );
    let on = ["-define=CONFIG::FEAT,true"];
    let off = ["-define=CONFIG::FEAT,false"];

    let clean_on = compile(&dir, "Main.as", &on, None);
    let cold = compile(&dir, "Main.as", &on, Some(&cache));
    assert_eq!(cold, clean_on, "cold-cached == clean (define on)");
    let seeded = entry_files(&cache);
    assert!(!seeded.is_empty(), "cold run persisted entries");
    let warm = compile(&dir, "Main.as", &on, Some(&cache));
    assert_eq!(warm, clean_on, "warm == clean (define on)");
    assert_eq!(entry_files(&cache), seeded, "warm run stores nothing new");

    let clean_off = compile(&dir, "Main.as", &off, None);
    assert_ne!(
        clean_off, clean_on,
        "sensitivity: define value changes the SWF"
    );
    let cached_off = compile(&dir, "Main.as", &off, Some(&cache));
    assert_eq!(cached_off, clean_off, "define flip: cached == clean (off)");
}

#[test]
fn omit_trace_flip_invalidates_through_the_cache() {
    let dir = scratch("omit-trace");
    let cache = dir.join("cache");
    fixture(
        &dir,
        "package {\npublic class Main {\n\
         public function run():String { trace(\"traced-marker\"); return \"x\"; }\n}\n}\n",
    );
    // mxmlc defaults: debug off, omit-trace on (stripped).
    let strip: &[&str] = &[];
    let keep = ["-omit-trace-statements=false"];

    let clean_strip = compile(&dir, "Main.as", strip, None);
    let cold = compile(&dir, "Main.as", strip, Some(&cache));
    assert_eq!(cold, clean_strip, "cold-cached == clean (stripped)");

    let clean_keep = compile(&dir, "Main.as", &keep, None);
    assert_ne!(
        clean_keep, clean_strip,
        "sensitivity: keeping traces changes the SWF"
    );
    let cached_keep = compile(&dir, "Main.as", &keep, Some(&cache));
    assert_eq!(
        cached_keep, clean_keep,
        "omit-trace flip: cached == clean (kept)"
    );
}

#[test]
fn embed_file_edit_invalidates_through_the_cache() {
    let dir = scratch("embed");
    let cache = dir.join("cache");
    fixture(
        &dir,
        "package {\npublic class Main {\n\
         [Embed(source=\"data.bin\", mimeType=\"application/octet-stream\")]\n\
         public static var DATA:Class;\n\
         public function run():String { return \"x\"; }\n}\n}\n",
    );
    let data = dir.join("data.bin");
    std::fs::write(&data, b"embed-v1").expect("write data.bin");

    let clean_v1 = compile(&dir, "Main.as", &[], None);
    let cold = compile(&dir, "Main.as", &[], Some(&cache));
    assert_eq!(cold, clean_v1, "cold-cached == clean (embed v1)");
    let seeded = entry_files(&cache);
    let warm = compile(&dir, "Main.as", &[], Some(&cache));
    assert_eq!(warm, clean_v1, "warm == clean (embed v1)");
    assert_eq!(entry_files(&cache), seeded, "warm run stores nothing new");

    std::fs::write(&data, b"embed-v2-longer").expect("edit data.bin");
    let clean_v2 = compile(&dir, "Main.as", &[], None);
    assert_ne!(clean_v2, clean_v1, "sensitivity: embed bytes reach the SWF");
    let cached_v2 = compile(&dir, "Main.as", &[], Some(&cache));
    assert_eq!(cached_v2, clean_v2, "embed edit: cached == clean");

    // Deletion: the framed literal flips absent; cached must
    // surface exactly what clean surfaces (error or not).
    std::fs::remove_file(&data).expect("delete data.bin");
    let clean_del = compile_result(&dir);
    let cached_del = compile_result_cached(&dir, &cache);
    assert_eq!(cached_del, clean_del, "embed deleted: cached == clean");
}

/// Outcome-only variant (no success assert) for the deletion shape.
fn compile_result(dir: &Path) -> (bool, Vec<String>) {
    compile_outcome(dir, None)
}

fn compile_result_cached(dir: &Path, cache: &Path) -> (bool, Vec<String>) {
    compile_outcome(dir, Some(cache))
}

fn compile_outcome(dir: &Path, cache: Option<&Path>) -> (bool, Vec<String>) {
    let output = dir.join("out.swf");
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture_config().to_string_lossy().into_owned(),
        format!("-source-path={}", dir.display()),
        format!("-output={}", output.display()),
    ];
    if let Some(cache) = cache {
        args.push(format!("--incremental-cache-dir={}", cache.display()));
    }
    args.push(dir.join("Main.as").to_string_lossy().into_owned());
    let mut out = String::new();
    let mut err = String::new();
    let code = run(&args, &mut out, &mut err);
    let dump = if output.exists() {
        let bytes = std::fs::read(&output).expect("read SWF");
        std::fs::remove_file(&output).ok();
        masked_tag_dump(&bytes)
    } else {
        Vec::new()
    };
    (code == ExitCode::SUCCESS, dump)
}
