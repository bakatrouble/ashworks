//! End-to-end pipeline tests: `mxmlc` drives config → core driver
//! (real adapters) → linker → SWF + link-report for single-file inputs,
//! with honest rejections for the kinds the reference rejects.
//!
//! Hermetic: tiny inline fixtures only, no SDK checkout needed. The full
//! 50-case blessed matrix lives in `docs/workflow/e2e-status.md`.

#![expect(clippy::expect_used, reason = "integration test: fail loudly on bugs")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn exe() -> PathBuf {
    golden_harness::corpus::bin_exe("CARGO_BIN_EXE_ashworks-compat")
}

fn fixture() -> PathBuf {
    // FLEX-289: the fixture moved with the mxmlc unit tests to
    // flex-compiler; this binary-level test resolves it from the
    // workspace root.
    golden_harness::corpus::workspace_root()
        .join("crates/flex-compiler/tests/mxmlc/fixtures/minimal-flex-config.xml")
}

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-e2e-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn compile(dir: &Path, file: &str, extra: &[&str]) -> std::process::Output {
    let mut args: Vec<String> = vec![
        "--flexlib".into(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".into(),
        fixture().to_string_lossy().into_owned(),
        "--link-report".into(),
        dir.join("link-report.xml").to_string_lossy().into_owned(),
        "--output".into(),
        dir.join("output.swf").to_string_lossy().into_owned(),
    ];
    args.extend(extra.iter().map(std::string::ToString::to_string));
    args.push(file.to_string());
    Command::new(exe())
        .arg("mxmlc")
        .current_dir(dir)
        .args(&args)
        .output()
        .expect("run mxmlc")
}

fn swf_tags(swf_bytes: &[u8]) -> Vec<String> {
    let movie = swf::decompress_swf(swf_bytes).expect("decompress output.swf");
    let movie = swf::parse_swf(&movie).expect("parse output.swf (Ruffle reader)");
    movie
        .tags
        .iter()
        .map(|tag| {
            let debug = format!("{tag:?}");
            debug
                .split(['(', '{'])
                .next()
                .unwrap_or("?")
                .trim()
                .to_string()
        })
        .collect()
}

const TINY_AS: &str = r"package
{
import flash.display.Sprite;
public class TinyMain extends Sprite
{
    public function TinyMain() { super(); }
}
}
";

#[test]
fn as_pipeline_emits_loadable_swf_and_link_report() {
    let dir = scratch("as");
    std::fs::write(dir.join("TinyMain.as"), TINY_AS).unwrap();
    let out = compile(&dir, "TinyMain.as", &[]);
    assert!(
        out.status.success(),
        "exit {:?} stderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Loading configuration file"),
        "stdout was: {stdout}"
    );
    assert!(stdout.contains("bytes)"), "stdout was: {stdout}");
    assert!(
        out.stderr.is_empty(),
        "stderr was: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let swf = std::fs::read(dir.join("output.swf")).expect("output.swf written");
    let tags = swf_tags(&swf);
    for want in [
        "FileAttributes",
        "SetBackgroundColor",
        "ProductInfo",
        "SymbolClass",
        "DoAbc2",
        "ShowFrame",
    ] {
        assert!(
            tags.contains(&want.to_string()),
            "missing {want} in {tags:?}"
        );
    }
    let report = std::fs::read_to_string(dir.join("link-report.xml")).expect("link-report written");
    assert!(report.contains("<def id=\"TinyMain\""), "{report}");
    // Java `QName.toString()` presentation: package separator is `:`
    // (matches every blessed report); the driver records dots.
    assert!(report.contains("flash.display:Sprite"), "{report}");
}

const TINY_MXML: &str = r#"<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
  <fx:Script><![CDATA[
    import com.example.Helper;
  ]]></fx:Script>
  <s:Button id="go" label="Go"/>
</s:Application>"#;

#[test]
fn mxml_pipeline_emits_loadable_swf() {
    let dir = scratch("mxml");
    std::fs::write(dir.join("Main.mxml"), TINY_MXML).unwrap();
    // `com.example.Helper` is not stageable: the reference would fail too,
    // so this fixture inlines no stray imports for the success path.
    let clean = TINY_MXML.replace("    import com.example.Helper;\n", "");
    std::fs::write(dir.join("Clean.mxml"), &clean).unwrap();
    let out = compile(&dir, "Clean.mxml", &[]);
    assert!(
        out.status.success(),
        "exit {:?} stderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    let swf = std::fs::read(dir.join("output.swf")).expect("output.swf written");
    let tags = swf_tags(&swf);
    assert!(tags.contains(&"DoAbc2".to_string()), "{tags:?}");
}

#[test]
fn css_pipeline_emits_loadable_swf() {
    let dir = scratch("css");
    // Reference-valid input: a bare `mx|Button` without `@namespace` is
    // rejected (`Unable to find resource: unresolved.namespace`, probed on
    // the binary SDK), so the pipeline test declares the namespace.
    std::fs::write(
        dir.join("Theme.css"),
        "@namespace mx \"library://ns.adobe.com/flex/mx\";\nmx|Button { color: #ffffff; }",
    )
    .unwrap();
    let out = compile(&dir, "Theme.css", &[]);
    assert!(
        out.status.success(),
        "exit {:?} stderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    let swf = std::fs::read(dir.join("output.swf")).expect("output.swf written");
    assert!(swf_tags(&swf).contains(&"DoAbc2".to_string()));
}

#[test]
fn fxg_input_rejected_like_reference() {
    let dir = scratch("fxg");
    std::fs::write(dir.join("bg01.fxg"), "<fxg></fxg>").unwrap();
    let out = compile(&dir, "bg01.fxg", &[]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("Unsupported file type"),
        "stderr was: {stderr}"
    );
    assert!(!dir.join("output.swf").exists(), "no SWF on rejection");
}

#[test]
fn packaged_as_outside_package_dir_rejected() {
    let dir = scratch("pkg");
    std::fs::write(
        dir.join("_CompanyVO.as"),
        "package spark.components { public class _CompanyVO {} }",
    )
    .unwrap();
    let out = compile(&dir, "_CompanyVO.as", &[]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("same package structure"),
        "stderr was: {stderr}"
    );
}

#[test]
fn unresolvable_import_is_one_error_per_dep() {
    let dir = scratch("dep");
    std::fs::write(
        dir.join("NeedsLib.as"),
        "package { import com.example.Missing; public class NeedsLib {} }",
    )
    .unwrap();
    let out = compile(&dir, "NeedsLib.as", &[]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("could not be found"),
        "stderr was: {stderr}"
    );
}

#[test]
fn custom_component_uses_report_every_site() {
    let dir = scratch("comps");
    std::fs::write(
        dir.join("Tags.mxml"),
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:comps=\"comps:*\">\n  <comps:Alpha/>\n  <comps:Beta/>\n</s:Application>",
    )
    .unwrap();
    let out = compile(&dir, "Tags.mxml", &[]);
    // Driver aborts on the first, probe re-reports the rest: exit == sites.
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("Alpha"), "stderr was: {stderr}");
    assert!(stderr.contains("Beta"), "stderr was: {stderr}");
}

/// Tag debug dump with volatile fields masked (ProductInfo
/// compilation_date millis, DebugId bytes) — the same fields the
/// parity comparators canonicalize.
fn masked_tag_dump(swf_bytes: &[u8]) -> Vec<String> {
    let movie = swf::decompress_swf(swf_bytes).expect("decompress output.swf");
    let movie = swf::parse_swf(&movie).expect("parse output.swf (Ruffle reader)");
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

const EMBED_AS: &str = r#"package
{
import flash.display.Sprite;
public class EmbedMain extends Sprite
{
    [Embed(source="pixel.png")]
    public var icon:Class;
    public function EmbedMain() { super(); }
}
}
"#;

/// One-pixel RGBA PNG, synthetic input for the `[Embed]` path.
const PIXEL_PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0,
    0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 0,
    5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

#[test]
fn repeated_embed_compiles_are_byte_identical_in_same_dir() {
    // Java `LosslessImageTranscoder` lowers a PNG embed to a lossless
    // bitmap tag (LosslessImageTranscoder.java:133). Harvest order plus
    // the linker's deterministic chain make repeated compiles of the
    // same source in one workdir produce the same tag stream; volatile
    // fields are masked by `masked_tag_dump`.
    let dir = scratch("embed-determinism");
    std::fs::write(dir.join("EmbedMain.as"), EMBED_AS).unwrap();
    std::fs::write(dir.join("pixel.png"), PIXEL_PNG).unwrap();
    let mut baseline: Option<Vec<String>> = None;
    for run in 0..3 {
        let out = compile(&dir, "EmbedMain.as", &[]);
        assert!(
            out.status.success(),
            "run {run}: exit {:?} stderr: {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
        let swf = std::fs::read(dir.join("output.swf")).expect("output.swf written");
        assert!(
            swf_tags(&swf).iter().any(|tag| tag.contains("DefineBits")),
            "run {run}: embed bitmap tags missing"
        );
        let dump = masked_tag_dump(&swf);
        if let Some(expected) = &baseline {
            assert_eq!(&dump, expected, "run {run} differs from run 0");
        } else {
            baseline = Some(dump);
        }
    }
}
