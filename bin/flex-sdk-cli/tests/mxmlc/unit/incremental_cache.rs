//! `--incremental-cache-dir` equivalence tests (slice 1): a
//! multi-file AS fixture compiled clean, cold-cached, and warm must
//! produce identical SWFs (masked-tag oracle, the same volatile
//! fields the parity comparators canonicalize), and body/API edits
//! must invalidate exactly like a clean compile. See
//! `docs/workflow/incremental.md`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flex_sdk_cli::mxmlc::cli::run;

fn run_cli(args: &[String]) -> (ExitCode, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = run(args, &mut out, &mut err);
    (code, out, err)
}

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-inc-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn fixture_config() -> PathBuf {
    golden_harness::corpus::manifest_dir()
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

/// Tag debug dump with volatile fields masked (ProductInfo
/// compilation_date millis, DebugId bytes) — the same masking the
/// e2e pipeline determinism tests use.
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

fn write_fixture(dir: &Path, helper_body: &str) {
    std::fs::create_dir_all(dir.join("frameworks")).ok();
    std::fs::create_dir_all(dir.join("src").join("util")).expect("src/util");
    std::fs::write(
        dir.join("Main.as"),
        "package {\nimport util.Helper;\npublic class Main {\n\
         public function run():String { return new Helper().greet(); }\n}\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src").join("util").join("Helper.as"),
        format!(
            "package util {{\npublic class Helper {{\npublic function greet():String {{ return \"{helper_body}\"; }}\n{extra}}}\n}}\n",
            extra = "",
        ),
    )
    .unwrap();
}

fn write_helper(dir: &Path, text: &str) {
    std::fs::write(dir.join("src").join("util").join("Helper.as"), text).unwrap();
}

/// Compile `Main.as` in `dir`, returning (exit, stdout, stderr,
/// masked tag dump of the SWF). The SWF is removed afterwards so the
/// next run starts from the same on-disk state a warm cache expects.
fn compile(
    dir: &Path,
    extra: &[String],
    cache_dir: Option<&Path>,
) -> (ExitCode, String, String, Vec<String>) {
    let output = dir.join("out.swf");
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture_config().to_string_lossy().into_owned(),
        format!("-source-path={}", dir.join("src").display()),
        format!("-output={}", output.display()),
    ];
    if let Some(cache) = cache_dir {
        args.push(format!("--incremental-cache-dir={}", cache.display()));
    }
    args.extend(extra.iter().cloned());
    args.push(dir.join("Main.as").to_string_lossy().into_owned());
    let (code, out, err) = run_cli(&args);
    let dump = if output.exists() {
        let bytes = std::fs::read(&output).expect("read SWF");
        std::fs::remove_file(&output).ok();
        masked_tag_dump(&bytes)
    } else {
        Vec::new()
    };
    (code, out, err, dump)
}

/// The progress line carries the compressed byte count, which
/// legitimately varies by a byte or two between any two compiles
/// (the volatile `compilation_date` feeds the zlib stream). Compare
/// streams modulo that count; the masked tag dump is the byte-level
/// oracle.
fn normalize_progress(stdout: &str) -> String {
    let Some(at) = stdout.rfind(" (") else {
        return stdout.to_string();
    };
    let Some(end) = stdout[at..].find(" bytes)") else {
        return stdout.to_string();
    };
    format!("{} (N bytes){}", &stdout[..at], &stdout[at + end + 7..])
}

fn entry_files(cache: &Path) -> Vec<String> {
    let entries = cache.join("entries");
    let Ok(read) = std::fs::read_dir(&entries) else {
        return Vec::new();
    };
    let mut names: Vec<String> = read
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn clean_cold_and_warm_cache_outputs_are_identical() {
    let dir = scratch("equiv");
    let cache = dir.join("cache");
    write_fixture(&dir, "hello-v1");

    let (clean_code, clean_out, clean_err, clean_dump) = compile(&dir, &[], None);
    assert_eq!(clean_code, ExitCode::SUCCESS, "clean stderr: {clean_err}");
    assert!(!clean_dump.is_empty(), "clean compile produced a SWF");

    let (cold_code, cold_out, cold_err, cold_dump) = compile(&dir, &[], Some(&cache));
    assert_eq!(cold_code, ExitCode::SUCCESS, "cold stderr: {cold_err}");
    assert!(entry_files(&cache).len() >= 2, "per-unit entries persisted");
    let seeded_entries = entry_files(&cache);
    assert_eq!(cold_dump, clean_dump, "cold-cached == clean");
    assert_eq!(cold_err, clean_err, "stderr parity");
    assert_eq!(
        normalize_progress(&cold_out),
        normalize_progress(&clean_out),
        "stdout parity modulo the volatile byte count"
    );

    let (warm_code, warm_out, warm_err, warm_dump) = compile(&dir, &[], Some(&cache));
    assert_eq!(warm_code, ExitCode::SUCCESS, "warm stderr: {warm_err}");
    // First warm round hits generate for every unit: no new entry
    // files (inc4b key-stability guardrail at CLI level).
    assert_eq!(
        entry_files(&cache),
        seeded_entries,
        "first warm stores no new entries (all generate hits)"
    );
    assert_eq!(warm_dump, clean_dump, "warm-cached == clean (masked tags)");
    assert_eq!(warm_err, clean_err, "cached run stderr identical to clean");
    assert_eq!(
        normalize_progress(&warm_out),
        normalize_progress(&clean_out),
        "cached run stdout identical modulo byte count"
    );
}

#[test]
fn edits_invalidate_like_a_clean_compile() {
    let dir = scratch("edits");
    let cache = dir.join("cache");
    write_fixture(&dir, "hello-v1");
    let (_, _, _, v1_dump) = compile(&dir, &[], Some(&cache));

    // Body-only edit: signature unchanged, output must still move.
    write_fixture(&dir, "hello-v2");
    let (code, _, err, cached_v2) = compile(&dir, &[], Some(&cache));
    assert_eq!(code, ExitCode::SUCCESS, "v2 stderr: {err}");
    let (_, _, _, clean_v2) = compile(&dir, &[], None);
    assert_eq!(cached_v2, clean_v2, "body edit: cached == clean");
    assert_ne!(cached_v2, v1_dump, "body edit changes the SWF");

    // API edit: a new public method changes the signature; the
    // dependent (Main) must not reuse stale ABC.
    write_helper(
        &dir,
        "package util {\npublic class Helper {\n\
         public function greet():String { return \"hello-v2\"; }\n\
         public function wave():String { return \"w\"; }\n}\n}\n",
    );
    let (code, _, err, cached_v3) = compile(&dir, &[], Some(&cache));
    assert_eq!(code, ExitCode::SUCCESS, "v3 stderr: {err}");
    let (_, _, _, clean_v3) = compile(&dir, &[], None);
    assert_eq!(cached_v3, clean_v3, "API edit: cached == clean");
    assert_ne!(cached_v3, clean_v2, "API edit changes the SWF");
}

#[test]
fn nested_include_edit_invalidates_through_the_cache() {
    // Slice 3: the method body lives in a second-level include
    // (`Main.as` → `frag.as` → `sub/frag2.as`); editing only the
    // leaf must miss the cache and match a clean compile, while
    // an unchanged warm run still hits (identical masked dump).
    let dir = scratch("nested-inc");
    let cache = dir.join("cache");
    std::fs::create_dir_all(dir.join("src")).expect("src dir");
    std::fs::create_dir_all(dir.join("sub")).expect("sub dir");
    std::fs::create_dir_all(dir.join("frameworks")).ok();
    std::fs::write(
        dir.join("Main.as"),
        "package {\npublic class Main {\ninclude \"frag.as\";\n}\n}\n",
    )
    .unwrap();
    std::fs::write(dir.join("frag.as"), "include \"sub/frag2.as\";\n").unwrap();
    let write_leaf = |body: &str| {
        std::fs::write(
            dir.join("sub").join("frag2.as"),
            format!("public function greet():String {{ return \"{body}\"; }}\n"),
        )
        .unwrap();
    };
    write_leaf("v1");
    let (code, _, err, v1_dump) = compile(&dir, &[], Some(&cache));
    assert_eq!(code, ExitCode::SUCCESS, "v1 stderr: {err}");
    assert!(!v1_dump.is_empty(), "v1 produced a SWF");

    write_leaf("v2");
    let (code, _, err, cached_v2) = compile(&dir, &[], Some(&cache));
    assert_eq!(code, ExitCode::SUCCESS, "v2 stderr: {err}");
    let (_, _, _, clean_v2) = compile(&dir, &[], None);
    assert_eq!(cached_v2, clean_v2, "nested include edit: cached == clean");
    assert_ne!(cached_v2, v1_dump, "leaf edit changes the SWF");

    let (code, _, err, warm_v2) = compile(&dir, &[], Some(&cache));
    assert_eq!(code, ExitCode::SUCCESS, "warm stderr: {err}");
    assert_eq!(warm_v2, clean_v2, "unchanged leaf still hits");
}

#[test]
fn system_font_resolution_flip_invalidates_through_the_cache() {
    // Slice 3: the resolved `systemFont` path is recorded into
    // the embed args at `generate` (`records.rs` via
    // `embed_source::resolve_system_font`) and the linker
    // transcodes the font from that restored path. Flipping
    // `FLEX_SYSTEM_FONT_DIRS` (the hermetic fontdb override)
    // between two dirs whose Arial faces are different files
    // must miss and match a clean compile under the new dir.
    let find_font = |names: &[&str]| {
        names
            .iter()
            .map(|name| PathBuf::from(format!("/usr/share/fonts/TTF/{name}")))
            .find(|path| path.exists())
    };
    let (Some(font_regular), Some(font_bold)) = (
        find_font(&["Arial.TTF"]),
        find_font(&["Arialbd.TTF", "Ariali.TTF"]),
    ) else {
        return; // no host TTFs to copy: nothing to resolve against
    };
    let dir = scratch("font-flip");
    let cache = dir.join("cache");
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::create_dir_all(dir.join("frameworks")).ok();
    std::fs::write(
        dir.join("Main.as"),
        "package {\npublic class Main {\n\
         [Embed(systemFont='Arial', fontName='Arial', mimeType='application/x-font')]\n\
         public static var fontAsset:Class;\n\
         public function run():String { return \"x\"; }\n}\n}\n",
    )
    .unwrap();
    let fonts = |name: &str, src: &Path| {
        let path = dir.join(name);
        std::fs::create_dir_all(&path).expect("font dir");
        std::fs::copy(src, path.join("font.ttf")).expect("copy font");
        path
    };
    let (fonts_a, fonts_b) = (
        fonts("fonts-a", &font_regular),
        fonts("fonts-b", &font_bold),
    );
    // Compile through the real binary so the env flip is
    // process-local (no in-process env mutation).
    let compile_bin = |font_dirs: &Path, cache: Option<&Path>| {
        let output = dir.join("out.swf");
        let mut args: Vec<String> = vec![
            "--flexlib".to_string(),
            dir.join("frameworks").to_string_lossy().into_owned(),
            "--load-config".to_string(),
            fixture_config().to_string_lossy().into_owned(),
            format!("-source-path={}", dir.join("src").display()),
            format!("-output={}", output.display()),
        ];
        if let Some(cache) = cache {
            args.push(format!("--incremental-cache-dir={}", cache.display()));
        }
        args.push(dir.join("Main.as").to_string_lossy().into_owned());
        let spawned =
            std::process::Command::new(golden_harness::corpus::bin_exe("CARGO_BIN_EXE_mxmlc-cli"))
                .args(&args)
                .env("FLEX_SYSTEM_FONT_DIRS", font_dirs)
                .output()
                .expect("spawn mxmlc-cli");
        let dump = if output.exists() {
            let bytes = std::fs::read(&output).expect("read SWF");
            std::fs::remove_file(&output).ok();
            masked_tag_dump(&bytes)
        } else {
            Vec::new()
        };
        (
            spawned.status.success(),
            dump,
            cache.map_or(0, |path| entry_files(path).len()),
        )
    };
    let (ok_a, dump_a, entries_a) = compile_bin(&fonts_a, Some(&cache));
    assert!(ok_a, "fonts-a compile succeeds");
    assert!(!dump_a.is_empty(), "fonts-a produced a SWF");
    let (ok_warm, dump_warm, entries_warm) = compile_bin(&fonts_a, Some(&cache));
    assert!(ok_warm, "warm compile succeeds");
    assert_eq!(dump_warm, dump_a, "unchanged resolution hits");
    assert_eq!(entries_warm, entries_a, "warm run stores nothing new");

    let (ok_b, dump_b, entries_b) = compile_bin(&fonts_b, Some(&cache));
    assert!(ok_b, "fonts-b compile succeeds");
    assert_ne!(dump_b, dump_a, "resolved face is recorded at generate");
    assert!(entries_b > entries_a, "flip persisted new entries");
    let (ok_clean, dump_clean, _) = compile_bin(&fonts_b, None);
    assert!(ok_clean, "clean compile succeeds");
    assert_eq!(dump_b, dump_clean, "resolution flip: cached == clean");
}

#[test]
fn check_mode_and_keep_generated_never_touch_the_cache() {
    let dir = scratch("excluded");
    let cache = dir.join("cache");
    write_fixture(&dir, "hello-v1");

    // Seed the cache with one normal compile.
    let (code, _, err, _) = compile(&dir, &[], Some(&cache));
    assert_eq!(code, ExitCode::SUCCESS, "seed stderr: {err}");
    let seeded = entry_files(&cache);
    assert!(!seeded.is_empty());

    // --check with the cache flag: succeeds, writes nothing new.
    let (code, _, err, dump) = compile(&dir, &["--check".to_string()], Some(&cache));
    assert_eq!(code, ExitCode::SUCCESS, "check stderr: {err}");
    assert!(dump.is_empty(), "check mode writes no SWF");
    assert_eq!(entry_files(&cache), seeded, "check mode added no entries");

    // -keep-generated-actionscript disables caching for the run
    // (generate has disk side effects then): a fresh cache path
    // must not even be created.
    let keep_cache = dir.join("keep-cache");
    let (code, _, err, _) = compile(
        &dir,
        &["-keep-generated-actionscript=true".to_string()],
        Some(&keep_cache),
    );
    assert_eq!(code, ExitCode::SUCCESS, "keep stderr: {err}");
    assert!(
        !keep_cache.exists(),
        "cache disabled while kept sources are emitted"
    );
}
