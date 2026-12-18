//! Integration-half compat probes through the public [`flex_sdk_cli::mxmlc::cli::run`].
//!
//! Reference bodies/exit codes measured against binary SDK 4.16.1
//! (`PLAYERGLOBAL_HOME=$FLEX_HOME/frameworks/libs/player`, all exit 1):
//! `namespace`/`frames.frame`/RSL 1-arg, RSL empty-url, bad-manifest and
//! bad-theme `CannotOpen`, `+flexlib` defaults `CannotOpen`.

use super::cli_basic::run_to_string;

fn scratch(name: &str) -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir =
        std::env::temp_dir().join(format!("mxmlc-compat-{name}-{}-{}", std::process::id(), n));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn fixture() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

/// `--flexlib <dir>/frameworks --load-config <fixture>` plus `target`.
fn base_args(dir: &std::path::Path) -> Vec<String> {
    vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture().to_string_lossy().into_owned(),
    ]
}

fn run_with(dir: &std::path::Path, target: &str, extra: &[&str]) -> (u8, String, String) {
    let mut args = base_args(dir);
    args.extend(extra.iter().map(std::string::ToString::to_string));
    args.push(dir.join(target).to_string_lossy().into_owned());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_to_string(&refs)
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

fn write_tiny(dir: &std::path::Path) {
    std::fs::write(dir.join("TinyMain.as"), TINY_AS).expect("write TinyMain.as");
}

#[test]
fn namespace_one_arg_matches_reference() {
    let dir = scratch("ns");
    write_tiny(&dir);
    let (code, _, err) = run_with(&dir, "TinyMain.as", &["--namespace=foo"]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("command line: Error: the 'namespace' configuration variable requires at least one manifest file to be specified"),
        "stderr was: {err}"
    );
}

#[test]
fn frame_one_arg_matches_reference() {
    let dir = scratch("frm");
    write_tiny(&dir);
    let (code, _, err) = run_with(&dir, "TinyMain.as", &["--frames.frame=onlylabel"]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("command line: Error: 'frames.frame' must have a label and at least one classname specified"),
        "stderr was: {err}"
    );
}

#[test]
fn rsl_short_group_matches_reference() {
    let dir = scratch("rsl1");
    write_tiny(&dir);
    let (code, _, err) = run_with(
        &dir,
        "TinyMain.as",
        &["--runtime-shared-library-path=onlyswc"],
    );
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("command line: Error: configuration variable 'runtime-shared-library-path' requires a value for 'rsl-url'"),
        "stderr was: {err}"
    );
    let (code, _, err) = run_with(
        &dir,
        "TinyMain.as",
        &["--runtime-shared-library-path=a.swc,"],
    );
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("requires a value for 'rsl-url'"),
        "stderr was: {err}"
    );
}

#[test]
fn bad_manifest_is_cannot_open() {
    let dir = scratch("manifest");
    write_tiny(&dir);
    let (code, _, err) = run_with(
        &dir,
        "TinyMain.as",
        &["--namespace=foo,/nonexistent-manifest.xml"],
    );
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("command line: Error: unable to open '/nonexistent-manifest.xml'"),
        "stderr was: {err}"
    );
}

#[test]
fn bad_theme_is_cannot_open() {
    let dir = scratch("theme");
    write_tiny(&dir);
    let (code, _, err) = run_with(&dir, "TinyMain.as", &["--theme=/nonexistent-theme.css"]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("command line: Error: unable to open '/nonexistent-theme.css'"),
        "stderr was: {err}"
    );
}

#[test]
fn plus_flexlib_missing_default_config_matches_reference() {
    let dir = scratch("flexlib");
    write_tiny(&dir);
    // `+flexlib` rewrites to `--flexlib`; an explicitly chosen flexlib
    // requires its default config (reference `defaults:` source, exit 1).
    let target = dir.join("TinyMain.as").to_string_lossy().into_owned();
    let (code, _, err) = run_to_string(&["+flexlib=/tmp", "--load-config", "Missing.as", &target]);
    // Explicit --load-config missing still wins (exit 1, one `Error:` line —
    // reference `command line: Error: unable to open '…'`, binary SDK).
    assert_eq!(code, 1, "stderr was: {err}");
    let (code, _, err) = run_to_string(&["+flexlib=/tmp", &target]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("defaults: Error: unable to open '/tmp/flex-config.xml'"),
        "stderr was: {err}"
    );
}

#[test]
fn config_namespace_block_without_manifest_matches_reference() {
    let dir = scratch("cfg-ns");
    write_tiny(&dir);
    std::fs::write(
        dir.join("badns-config.xml"),
        "<flex-config><namespaces><namespace><uri>http://example.com/n</uri></namespace></namespaces></flex-config>",
    )
    .expect("write config");
    let target = dir.join("TinyMain.as").to_string_lossy().into_owned();
    let cfg = dir.join("badns-config.xml").to_string_lossy().into_owned();
    let (code, _, err) = run_to_string(&["--flexlib", "fw", "--load-config", &cfg, &target]);
    assert_eq!(code, 1, "stderr was: {err}");
    // Reference mxmlc 4.16.1 (binary SDK, `+flexlib=fw
    // -load-config=badns-config.xml TinyMain.as`, 2026-12-13) reports
    // `unknown configuration variable 'namespaces'`: `namespaces` is a
    // child config of `compiler` only (CompilerConfiguration.java:1437),
    // not a root-level variable. The strict walker now mirrors that.
    assert!(
        err.contains("unknown configuration variable 'namespaces'"),
        "stderr was: {err}"
    );
}

fn write_catalog_swc(dir: &std::path::Path, name: &str, catalog: &str) {
    use std::io::Write as _;
    let file = std::fs::File::create(dir.join(name)).expect("create swc");
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("catalog.xml", opts).expect("zip catalog");
    zip.write_all(catalog.as_bytes()).expect("write catalog");
    zip.finish().expect("finish swc");
}

const BARE_CATALOG: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<swc xmlns="http://www.adobe.com/flash/swccatalog/9">
  <versions><swc version="1.2" /></versions>
  <libraries>
    <library path="library.swf">
      <script name="rsl/RslClass" mod="1" signatureChecksum="2">
        <def id="rsl:RslClass" />
      </script>
    </library>
  </libraries>
</swc>"#;

#[test]
fn dynamic_rsl_digestless_swc_matches_reference() {
    let dir = scratch("digest");
    write_tiny(&dir);
    let libs = dir.join("libs");
    std::fs::create_dir_all(&libs).expect("create libs");
    write_catalog_swc(&libs, "rsl.swc", BARE_CATALOG);
    let swc = libs.join("rsl.swc").to_string_lossy().into_owned();
    let rsl = format!("{swc},http://x/a.swf");
    let (code, _, err) = run_with(
        &dir,
        "TinyMain.as",
        &[
            "--runtime-shared-library-path",
            &rsl,
            "--static-link-runtime-shared-libraries=false",
        ],
    );
    // Reference `MissingUnsignedLibraryDigest` body (link error, exit 1).
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("No unsigned digest found in catalog.xml of the library"),
        "stderr was: {err}"
    );
    assert!(err.contains("-create-digest=true"), "stderr was: {err}");
}

const DIGEST_CATALOG: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<swc xmlns="http://www.adobe.com/flash/swccatalog/9">
  <versions><swc version="1.2" /></versions>
  <libraries>
    <library path="library.swf">
      <script name="rsl/RslClass" mod="1" signatureChecksum="2">
        <def id="rsl:RslClass" />
      </script>
      <digests>
        <digest type="SHA-256" signed="false" value="unsigned-digest" />
      </digests>
    </library>
  </libraries>
</swc>"#;

#[test]
fn dynamic_rsl_embeds_urls_in_swf_and_report() {
    let dir = scratch("dyn");
    // Reference-valid input (see `css_pipeline_emits_loadable_swf`): an
    // undeclared `mx|` qualifier is rejected by the reference compiler.
    std::fs::write(
        dir.join("Theme.css"),
        "@namespace mx \"library://ns.adobe.com/flex/mx\";\nmx|Button { color: #ffffff; }",
    )
    .expect("write css");
    let libs = dir.join("libs");
    std::fs::create_dir_all(&libs).expect("create libs");
    write_catalog_swc(&libs, "rsl.swc", DIGEST_CATALOG);
    let swc = libs.join("rsl.swc").to_string_lossy().into_owned();
    let out = dir.join("Theme.swf").to_string_lossy().into_owned();
    let report = dir.join("link.xml").to_string_lossy().into_owned();
    let rsl = format!("{swc},http://x/framework.swf");
    let (code, stdout, err) = run_with(
        &dir,
        "Theme.css",
        &[
            "--output",
            &out,
            "--link-report",
            &report,
            "--runtime-shared-library-path",
            &rsl,
            "--static-link-runtime-shared-libraries=false",
        ],
    );
    assert_eq!(code, 0, "stdout was: {stdout}\nstderr was: {err}");
    // The CSS root has a factory loader, so the loader frame logs the
    // `Required RSLs:` header (reference `PreLink`, binary SDK). The RSL
    // contributes no used class here, so the reference prunes its URL from
    // the log (`PreLink`: unused RSLs go to `placeholderRsls`, never to the
    // required list — measured: `Required RSLs:` followed directly by the
    // output line, no URL line).
    assert!(stdout.contains("Required RSLs:"), "stdout was: {stdout}");
    assert!(
        !stdout.contains("http://x/framework.swf"),
        "unused RSL must stay pruned from the log, stdout was: {stdout}"
    );
    // The loader frame still carries the runtime RSL list in its ABC
    // constant pool (reference embeds the URL even for the pruned case —
    // measured on decompressed reference bytes).
    let compressed = std::fs::read(dir.join("Theme.swf")).expect("output.swf written");
    let swf = swf::decompress_swf(&compressed[..]).expect("decompress");
    let needle: &[u8] = b"http://x/framework.swf";
    assert!(
        swf.data.windows(needle.len()).any(|w| w == needle),
        "RSL URL missing from SWF bytes"
    );
    // The reference link report never carries an `<rsls>` block or digest
    // attributes (measured on used- and unused-RSL reference reports) —
    // RSL links feed only the movie.
    let xml = std::fs::read_to_string(dir.join("link.xml")).expect("link-report written");
    assert!(!xml.contains("<rsls>"), "{xml}");
    assert!(!xml.contains("digest="), "{xml}");
}

#[test]
fn properties_bundles_compile_through_i18n_slot() {
    let dir = scratch("i18n");
    write_tiny(&dir);
    let locale = dir.join("frameworks").join("locale").join("en_US");
    std::fs::create_dir_all(&locale).expect("create locale dir");
    std::fs::write(locale.join("core.properties"), "title=Hello\n").expect("write bundle");
    let out = dir.join("TinyMain.swf").to_string_lossy().into_owned();
    let report = dir.join("link.xml").to_string_lossy().into_owned();
    let (code, _, err) = run_with(
        &dir,
        "TinyMain.as",
        &["--output", &out, "--link-report", &report],
    );
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(dir.join("TinyMain.swf").is_file());
    // `TinyMain` references no resource bundle, so the staged bundle is
    // not compiled in — the reference behaves the same (binary SDK: same
    // input shape compiles clean with no `core_properties` script in the
    // link report). Referenced bundles (`[ResourceBundle("core")]`) are a
    // separate linkage gap, tracked as a blocker in `docs/workflow/e2e-status.md`.
    let xml = std::fs::read_to_string(report).expect("link-report written");
    assert!(!xml.contains("en_US$core_properties"), "{xml}");
}
