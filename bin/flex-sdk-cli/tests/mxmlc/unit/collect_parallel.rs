//! Slice 25: per-unit `[Embed]` collect in `link_units`
//! fans out at `jobs > 1` (file reads per unit concurrent,
//! ordered collect). End-to-end compiled SWFs (masked
//! digest) and the missing-file error surface must match
//! jobs=1 exactly.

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
    let dir = std::env::temp_dir().join(format!("mxmlc-collect-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn fixture() -> PathBuf {
    golden_harness::corpus::manifest_dir()
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

const PIXEL_PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0,
    0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 0,
    5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"50\" \
height=\"50\"><rect x=\"5\" y=\"5\" width=\"20\" height=\"20\" fill=\"#00FF00\"/></svg>";

fn sdk_font() -> Vec<u8> {
    let path: PathBuf = {
        let mut path = golden_harness::corpus::manifest_dir();
        path.push("..");
        path.push("..");
        path.push("apache-flex-sdk-4.16.1-src");
        path.push("frameworks/projects/mobiletheme/src/spark/skins/android4/assets/fonts/Roboto-Regular.ttf");
        path
    };
    std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn unit_source(class: &str, missing: Option<&str>) -> String {
    let pic = missing.unwrap_or("assets/pic.png");
    format!(
        "package {{ public class {class} {{\n\
         [Embed(source=\"{pic}\")] public var img:Class;\n\
         [Embed(source=\"assets/font.ttf\", fontName=\"EmbedFont\", unicodeRange=\"U+0020-U+007E\")] public var font0:Class;\n\
         [Embed(source=\"assets/vec.svg\")] public var vec0:Class;\n\
         public function f(x:int):int {{ return x + 1; }}\n\
         }} }}"
    )
}

fn write_project(dir: &Path, missing: Option<(&str, &str)>) -> Vec<String> {
    std::fs::create_dir_all(dir.join("frameworks")).ok();
    std::fs::create_dir_all(dir.join("assets")).ok();
    std::fs::write(dir.join("assets/pic.png"), PIXEL_PNG).expect("write png");
    std::fs::write(dir.join("assets/font.ttf"), sdk_font()).expect("write font");
    std::fs::write(dir.join("assets/vec.svg"), SVG).expect("write svg");
    let mut files = Vec::new();
    for (class, miss) in [
        ("Main", None),
        (
            "Embed1",
            missing.filter(|(c, _)| *c == "Embed1").map(|(_, f)| f),
        ),
        (
            "Embed2",
            missing.filter(|(c, _)| *c == "Embed2").map(|(_, f)| f),
        ),
    ] {
        let path = dir.join(format!("{class}.as"));
        std::fs::write(&path, unit_source(class, miss)).expect("write unit");
        files.push(path.to_string_lossy().into_owned());
    }
    // Main references the siblings so their embeds reach the SWF.
    let main = dir.join("Main.as");
    let mut text = std::fs::read_to_string(&main).expect("read main");
    text = text.replace(
        "public function f(x:int):int { return x + 1; }",
        "public var e1:Embed1; public var e2:Embed2;\n         public function f(x:int):int { return x + 1; }",
    );
    std::fs::write(&main, text).expect("rewrite main");
    files
}

fn compile(dir: &Path, files: &[String], jobs: usize) -> (ExitCode, String, String) {
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture().to_string_lossy().into_owned(),
        format!("-jobs={jobs}"),
        format!("-source-path={}", dir.to_string_lossy()),
    ];
    // Single filespec: the root only; siblings resolve via source-path.
    args.push(files[0].clone());
    run_cli(&args)
}

fn swf_bytes(dir: &Path) -> Vec<u8> {
    fn walk(path: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|e| e == "swf") {
                out.push(p);
            }
        }
    }
    let mut found = Vec::new();
    walk(dir, &mut found);
    found.sort();
    assert_eq!(
        found.len(),
        1,
        "expected one output SWF under {}: {found:?}",
        dir.display()
    );
    std::fs::read(&found[0]).expect("read swf")
}

fn clean_swfs(dir: &Path) {
    fn walk(path: &Path) {
        let Ok(entries) = std::fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                walk(&p);
            } else if p.extension().is_some_and(|e| e == "swf") {
                std::fs::remove_file(&p).ok();
            }
        }
    }
    walk(dir);
}

/// Mask the volatile `(N bytes)` progress count (jobs_equivalence
/// precedent: SWF length itself is stamp-volatile).
fn mask_bytes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        out.push_str(&rest[..=open]);
        rest = &rest[open + 1..];
        if let Some(close) = rest.find(" bytes)") {
            let digits = &rest[..close];
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                out.push_str("<N> bytes)");
                rest = &rest[close + 8..];
                continue;
            }
        }
        out.push_str(rest);
        break;
    }
    out
}

#[test]
fn collect_parallel_matches_serial() {
    let dir = scratch("ok");
    let files = write_project(&dir, None);
    let (code1, out1, err1) = compile(&dir, &files, 1);
    assert_eq!(code1, ExitCode::SUCCESS, "serial compile failed: {err1}");
    let swf1 = swf_bytes(&dir);
    let digest1 = golden_harness::swf::masked_swf_digest(&swf1).expect("masked digest");
    clean_swfs(&dir);
    let (code8, out8, err8) = compile(&dir, &files, 8);
    assert_eq!(code8, ExitCode::SUCCESS, "parallel compile failed: {err8}");
    let swf8 = swf_bytes(&dir);
    let digest8 = golden_harness::swf::masked_swf_digest(&swf8).expect("masked digest");
    assert_eq!(err8, err1, "stderr differs jobs=1 vs 8");
    assert_eq!(
        mask_bytes(&out8),
        mask_bytes(&out1),
        "stdout differs jobs=1 vs 8"
    );
    assert_eq!(digest8, digest1, "masked SWF digest differs jobs=1 vs 8");
}

#[test]
fn collect_parallel_missing_file_error_matches_serial() {
    let dir = scratch("missing");
    let files = write_project(&dir, Some(("Embed1", "assets/missing1.png")));
    // Embed2 also missing (different path): first error must agree.
    let embed2 = dir.join("Embed2.as");
    let text = std::fs::read_to_string(&embed2).expect("read Embed2");
    std::fs::write(
        &embed2,
        text.replace("assets/pic.png", "assets/missing2.png"),
    )
    .expect("rewrite Embed2");
    let (code1, _out1, err1) = compile(&dir, &files, 1);
    assert_ne!(code1, ExitCode::SUCCESS, "serial compile must fail");
    clean_swfs(&dir);
    let (code8, _out8, err8) = compile(&dir, &files, 8);
    assert_eq!(code8, code1, "exit code differs jobs=1 vs 8");
    assert_eq!(err8, err1, "missing-file error differs jobs=1 vs 8");
    assert!(
        err1.contains("missing1.png") || err1.contains("missing2.png"),
        "expected a missing-embed diagnostic: {err1}"
    );
}
