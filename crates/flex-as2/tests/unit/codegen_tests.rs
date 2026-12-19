//! Phase-3 tests: bytecode parity vs the Rascal oracle, SWF
//! structural parity vs Rascal-emitted SWFs, inline-pcode
//! rejection, and Ruffle-headless behavior for the FLEX-324 gap
//! fixes (`do…while`, timeline handlers).

use flex_as2::{FileSystemSourceProvider, ProgramBuilder};
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    super::manifest_dir().join("tests/fixtures")
}

fn collect(base: &Path, recursive: bool) -> Vec<PathBuf> {
    let mut files = vec![];
    let mut stack = vec![base.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if recursive {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "as") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn first_diff_context(a: &str, b: &str) -> String {
    let mut i = 0;
    let (ab, bb) = (a.as_bytes(), b.as_bytes());
    while i < ab.len().min(bb.len()) && ab[i] == bb[i] {
        i += 1;
    }
    let lo = i.saturating_sub(120);
    format!(
        "first diff at byte {i}\n--- ours ---\n{}\n--- oracle ---\n{}",
        &a[lo..(i + 200).min(a.len())],
        &b[lo..(i + 200).min(b.len())]
    )
}

#[test]
fn bytecode_matches_rascal_oracle_on_all_samples() {
    let fixtures = fixtures();
    let mut checked = 0usize;
    let check = |path: &Path, program: flex_as2::Program, checked: &mut usize| {
        let compiled = program
            .compile()
            .unwrap_or_else(|e| panic!("compile failed for {}: {}", path.display(), e));
        let ours = format!(
            "{:#?}\n{:#?}\n",
            compiled.initializer(),
            compiled.extra_modules()
        );
        let rel = path.strip_prefix(&fixtures).unwrap().with_extension("txt");
        let oracle_path = fixtures.join("rascal-oracle/bytecode").join(&rel);
        let oracle = std::fs::read_to_string(&oracle_path)
            .unwrap_or_else(|e| panic!("missing oracle {}: {e}", oracle_path.display()));
        assert!(
            ours == oracle,
            "bytecode parity mismatch for {}:\n{}",
            rel.display(),
            first_diff_context(&ours, &oracle)
        );
        *checked += 1;
    };
    for path in collect(&fixtures.join("samples/as2"), true) {
        // The `.pcode` text format is not ported (FLEX-324
        // decision): inline pcode is rejected at compile time
        // (covered below), so its upstream bytecode is excluded.
        if path.file_name().is_some_and(|n| n == "inline_pcode.as") {
            continue;
        }
        let mut builder = ProgramBuilder::new(FileSystemSourceProvider::with_root(
            path.parent().unwrap().to_path_buf(),
        ));
        builder.add_script(path.file_name().unwrap().to_str().unwrap());
        let program = builder
            .build()
            .unwrap_or_else(|e| panic!("new builder rejected {}: {}", path.display(), e));
        check(&path, program, &mut checked);
    }
    for path in collect(&fixtures.join("samples/as2_classes"), false) {
        let mut builder = ProgramBuilder::new(FileSystemSourceProvider::with_root(
            path.parent().unwrap().to_path_buf(),
        ));
        let stem = path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .strip_suffix(".as")
            .unwrap();
        builder.add_class(stem);
        let program = builder
            .build()
            .unwrap_or_else(|e| panic!("new builder rejected {}: {}", path.display(), e));
        check(&path, program, &mut checked);
    }
    assert_eq!(
        checked,
        53 + 7,
        "expected 53 as2 (minus inline_pcode) + 7 classes"
    );
}

#[test]
fn inline_pcode_is_rejected_at_compile() {
    let fixtures = fixtures();
    let path = fixtures.join("samples/as2/inline_pcode.as");
    let mut builder = ProgramBuilder::new(FileSystemSourceProvider::with_root(
        path.parent().unwrap().to_path_buf(),
    ));
    builder.add_script("inline_pcode.as");
    let program = builder.build().expect("HIR build must succeed");
    let err = program
        .compile()
        .expect_err("inline pcode must be rejected");
    let messages: Vec<&str> = err
        .diagnostics()
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("inline @PCode is not supported")),
        "expected loud inline-pcode diagnostic, got {messages:?}"
    );
}

/// Parse a SWF with the workspace `swf` 0.5 parser and return
/// (header summary, per-tag Debug strings) for structural
/// comparison across emitters.
fn swf_structure(bytes: &[u8]) -> (String, Vec<String>) {
    let buf = swf::decompress_swf(bytes).expect("SWF must decompress");
    let swf = swf::parse_swf(&buf).expect("SWF must parse");
    let header = format!(
        "v{} rate={:?} frames={} size={:?}",
        swf.header.version(),
        swf.header.frame_rate(),
        swf.header.num_frames(),
        swf.header.stage_size()
    );
    let tags = swf.tags.iter().map(|t| format!("{t:?}")).collect();
    (header, tags)
}

#[test]
fn swf_structure_matches_rascal_emitted_swfs() {
    let fixtures = fixtures();
    let cases: &[(&str, bool)] = &[
        ("trace_hello_world", false),
        ("for_loop", false),
        ("operators", false),
        ("objects", false),
        ("try_catch", false),
        ("switch", false),
        ("MtascStyle", true),
    ];
    for (name, is_class) in cases {
        let rascal_swf = std::fs::read(fixtures.join(format!("rascal-swf/{name}.swf"))).unwrap();
        let (src_dir, file) = if *is_class {
            (fixtures.join("samples/as2_classes"), format!("{name}.as"))
        } else {
            (fixtures.join("samples/as2"), format!("{name}.as"))
        };
        let mut builder = ProgramBuilder::new(FileSystemSourceProvider::with_root(src_dir));
        if *is_class {
            builder.add_class(name);
        } else {
            builder.add_script(&file);
        }
        let compiled = builder.build().unwrap().compile().unwrap();
        let ours = compiled
            .to_swf(&flex_as2::SwfOptions::default())
            .expect("SWF emission must succeed");
        let (ours_header, ours_tags) = swf_structure(&ours);
        let (rascal_header, rascal_tags) = swf_structure(&rascal_swf);
        assert_eq!(ours_header, rascal_header, "header mismatch for {name}");
        assert_eq!(
            ours_tags.len(),
            rascal_tags.len(),
            "tag count mismatch for {name}"
        );
        for (i, (o, r)) in ours_tags.iter().zip(&rascal_tags).enumerate() {
            assert_eq!(
                o, r,
                "tag {i} mismatch for {name}:\nours:   {o}\nrascal: {r}"
            );
        }
    }
}

fn scratch_dir(files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "flex-as2-codegen-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    for (rel, content) in files {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
    }
    dir
}

fn ruffle_bin() -> Option<PathBuf> {
    if let Ok(bin) = std::env::var("FLEXSDK_RUFFLE_BIN") {
        let p = PathBuf::from(bin);
        if p.exists() {
            return Some(p);
        }
    }
    let vendor = std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|h| h.join("tmp/target-ruffle-vendor/release/ruffle"))?;
    vendor.exists().then_some(vendor)
}

fn run_ruffle(swf_path: &Path) -> Option<String> {
    let bin = ruffle_bin()?;
    let out = std::process::Command::new(bin)
        .arg("--headless")
        .arg("--headless-frames")
        .arg("5")
        .arg(swf_path)
        .output()
        .ok()?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Some(text)
}

fn compile_snippet(dir: &Path, script: &str) -> PathBuf {
    let mut builder = ProgramBuilder::new(FileSystemSourceProvider::with_root(dir.to_path_buf()));
    builder.add_script(script);
    let compiled = builder.build().unwrap().compile().unwrap();
    let swf = compiled
        .to_swf(&flex_as2::SwfOptions::default())
        .expect("SWF emission must succeed");
    let out = dir.join("out.swf");
    std::fs::write(&out, swf).unwrap();
    out
}

#[test]
fn do_while_executes_under_ruffle() {
    let Some(_bin) = ruffle_bin() else {
        return;
    };
    let dir = scratch_dir(&[(
        "main.as",
        "var x = 0;\ndo { x++; trace(x); } while (x < 3);\n",
    )]);
    let swf = compile_snippet(&dir, "main.as");
    let output = run_ruffle(&swf).expect("ruffle must run");
    for expected in ["1", "2", "3"] {
        assert!(
            output.lines().any(|l| l.trim() == expected),
            "missing trace {expected} in ruffle output:\n{output}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn on_clip_event_fires_per_frame_under_ruffle() {
    let Some(_bin) = ruffle_bin() else {
        return;
    };
    let dir = scratch_dir(&[("main.as", "onClipEvent(enterFrame) { trace(\"frame\"); }\n")]);
    let swf = compile_snippet(&dir, "main.as");
    let output = run_ruffle(&swf).expect("ruffle must run");
    let frames = output.lines().filter(|l| l.trim() == "frame").count();
    assert!(
        frames >= 2,
        "onClipEvent(enterFrame) handler must fire per frame (upstream miscompile fired once): {frames} in:\n{output}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
