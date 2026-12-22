//! XFL project support in the modern `flex` bin: positional
//! XFL packages, `flex.toml` `kind = "xfl"` targets, bare
//! `build`/`check` inside an XFL directory, and the sample CLI
//! round-trip equivalence rows (the same inventory checks as
//! `crates/ffdec-lib/tests/unit/xfl_roundtrip_test.rs`, over
//! the sample decompile at `$HOME/tmp/sdt-roundtrip`;
//! skipped when the sample is absent).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::{exit_n, fixture_config, flex_base, run_flex, scratch};
use ashworks::flex::project::parse_project_str;

/// Serializes cwd-changing rows (nextest isolates per test,
/// but a plain runner shares the process cwd).
static CWD_LOCK: Mutex<()> = Mutex::new(());

const WIDGET: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Widget">
 <timeline><layers><DOMLayer name="L"><frames><DOMFrame index="0" duration="1"><elements/>
  <Actionscript><script><![CDATA[trace("widget");]]></script></Actionscript>
 </DOMFrame></frames></DOMLayer></layers></timeline>
</DOMSymbolItem>"#;

/// Write a small loose XFL package (`Tiny.xfl/`) into `dir`:
/// one scripted symbol instance, one shape, main-timeline
/// `trace`/`stop` scripts. Returns the package path.
fn tiny_package(dir: &Path) -> PathBuf {
    let package = dir.join("Tiny.xfl");
    std::fs::create_dir_all(package.join("LIBRARY")).expect("package dir");
    let doc = r##"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <symbols><Include href="LIBRARY/Widget.xml"/></symbols>
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="L"><frames><DOMFrame index="0" duration="1">
   <elements><DOMSymbolInstance libraryItemName="Widget" name="stats"/></elements>
   <Actionscript><script><![CDATA[trace("hi"); stop();]]></script></Actionscript>
  </DOMFrame></frames></DOMLayer>
  <DOMLayer name="Shapes"><frames><DOMFrame index="0" duration="1"><elements>
   <DOMShape><fills><FillStyle index="1"><SolidColor color="#FF0000"/></FillStyle></fills><edges><Edge fillStyle0="1" edges="!0 0|100 0|100 100|0 100!0 0"/></edges></DOMShape>
  </elements></DOMFrame></frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"##;
    std::fs::write(package.join("DOMDocument.xml"), doc).expect("DOMDocument.xml");
    std::fs::write(package.join("LIBRARY/Widget.xml"), WIDGET).expect("Widget.xml");
    // Publish profile as Animate/FFDec write it: trace kept
    // (OmitTraceActions 0), strict checked (AS3Strict 2).
    let publish = r#"<?xml version="1.0" encoding="UTF-8"?>
<flash_profiles><flash_profile name="Default" current="true"><PublishFlashProperties><OmitTraceActions>0</OmitTraceActions><Version>11</Version><CompressMovie>1</CompressMovie><CompressionType>0</CompressionType><AS3Strict>2</AS3Strict></PublishFlashProperties></flash_profile></flash_profiles>"#;
    std::fs::write(package.join("PublishSettings.xml"), publish).expect("PublishSettings.xml");
    package
}

pub(super) fn parse_swf(path: &Path) -> swf::Swf<'static> {
    let bytes = std::fs::read(path).expect("output SWF");
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress");
    // The tag stream borrows the decompressed buffer; leak it
    // so the parsed movie owns a 'static view for the caller.
    let buf: &'static swf::SwfBuf = Box::leak(Box::new(buf));
    swf::parse_swf(buf).expect("parse")
}

#[test]
fn xfl_positional_build_and_check() {
    let dir = scratch("xfl-positional");
    let package = tiny_package(&dir);
    let output = dir.join("tiny.swf");
    let mut args = flex_base(&dir, "build");
    args.push("--output".to_string());
    args.push(output.to_string_lossy().into_owned());
    args.push(package.to_string_lossy().into_owned());
    let (code, _out, err) = run_flex(&args);
    assert_eq!(exit_n(code), 0, "build stderr: {err}");
    let movie = parse_swf(&output);
    assert!(
        movie
            .tags
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineSprite(_))),
        "symbol timeline emitted as sprite"
    );
    assert!(
        movie.tags.iter().any(|t| matches!(t, swf::Tag::DoAbc2(_))),
        "timeline ABC emitted"
    );
    assert!(
        movie.tags.iter().any(|t| matches!(t, swf::Tag::ShowFrame)),
        "frame emitted"
    );
    // OmitTraceActions=0 keeps authored trace calls in the
    // timeline ABCs (constant-pool strings survive).
    let bytes = std::fs::read(&output).expect("output SWF");
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress");
    assert!(
        buf.data.windows(2).any(|w| w == b"hi"),
        "document frame trace kept"
    );
    assert!(
        buf.data.windows(6).any(|w| w == b"widget"),
        "symbol frame trace kept"
    );

    let mut args = flex_base(&dir, "check");
    args.push(package.to_string_lossy().into_owned());
    let (code, _out, err) = run_flex(&args);
    assert_eq!(exit_n(code), 0, "check stderr: {err}");
}

#[test]
fn xfl_project_file_kind() {
    let dir = scratch("xfl-project");
    let package = tiny_package(&dir);
    let mut text = format!(
        "[project]\nflexlib = \"{}\"\n\n[compiler]\nload-config = [\"{}\"]\n\n\
         [[target]]\nname = \"tiny\"\nkind = \"xfl\"\nmain = \"Tiny.xfl\"\noutput = \"tiny-out.swf\"\n",
        dir.join("frameworks").display(),
        fixture_config().display()
    );
    // Parse-level: the kind survives resolution.
    let file = parse_project_str(&text).expect("xfl kind parses");
    assert_eq!(file.targets[0].kind.as_str(), "xfl");
    let resolved = file.resolved_targets(&dir);
    assert_eq!(resolved[0].kind.as_str(), "xfl");
    assert!(Path::new(&resolved[0].main).ends_with("Tiny.xfl"));

    let project = dir.join("flex.toml");
    std::fs::write(&project, &text).expect("flex.toml");
    let args = vec![
        "build".to_string(),
        "--project".to_string(),
        project.to_string_lossy().into_owned(),
    ];
    let (code, _out, err) = run_flex(&args);
    assert_eq!(exit_n(code), 0, "project build stderr: {err}");
    parse_swf(&dir.join("tiny-out.swf"));

    // kind = "xfl" over a non-XFL main fails at this layer.
    text = text.replace("main = \"Tiny.xfl\"", "main = \"Hello.as\"");
    std::fs::write(&project, text).expect("flex.toml");
    std::fs::write(dir.join("Hello.as"), "trace(1);\n").expect("Hello.as");
    let _ = std::fs::remove_file(package.join("DOMDocument.xml"));
    let (code, _out, err) = run_flex(&args);
    assert_eq!(exit_n(code), 2, "bogus xfl main must fail: {err}");
    assert!(
        err.contains("kind = \"xfl\" requires"),
        "diagnostic names the rule: {err}"
    );
}

#[test]
fn xfl_bare_build_and_check_in_package_dir() {
    let _guard = CWD_LOCK.lock().expect("cwd lock");
    let dir = scratch("xfl-bare");
    let package = tiny_package(&dir);
    let output = dir.join("bare.swf");
    let previous = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(&package).expect("chdir package");
    let result = std::panic::catch_unwind(|| {
        let mut args = flex_base(&dir, "build");
        args.push("--output".to_string());
        args.push(output.to_string_lossy().into_owned());
        let (code, _out, err) = run_flex(&args);
        assert_eq!(exit_n(code), 0, "bare build stderr: {err}");
        let args = flex_base(&dir, "check");
        let (code, _out, err) = run_flex(&args);
        assert_eq!(exit_n(code), 0, "bare check stderr: {err}");
    });
    std::env::set_current_dir(&previous).expect("restore cwd");
    result.expect("bare XFL cwd rows");
    parse_swf(&output);
}

#[test]
fn xfl_help_names_xfl_input() {
    let (code, out, _err) = run_flex(&["build".to_string(), "--help".to_string()]);
    assert_eq!(exit_n(code), 0);
    assert!(out.contains("XFL"), "build help mentions XFL:\n{out}");
}
