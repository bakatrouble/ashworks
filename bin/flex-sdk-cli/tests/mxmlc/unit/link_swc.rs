//! Link-swc staging regressions: reference-shaped SWC load faults,
//! source-path overlap warnings, loader-less RSL warnings and strict
//! `[SWF(...)]` integers — driven through the public
//! [`flex_sdk_cli::mxmlc::cli::run`].

use std::io::Write as _;

use super::cli_basic::run_to_string;

fn scratch(name: &str) -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-linkswc-{name}-{n}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn fixture() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

/// Compile `file` (absolute) with the fixture config; the scratch dir
/// doubles as frameworks (no SDK libs). All paths are absolute: the test
/// harness runs cases in parallel threads, so the process working directory
/// is never touched.
fn compile(dir: &std::path::Path, file: &str, extra: &[&str]) -> (u8, String, String) {
    std::fs::create_dir_all(dir.join("frameworks")).ok();
    let target = dir.join(file).to_string_lossy().into_owned();
    let mut args = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture().to_string_lossy().into_owned(),
    ];
    args.extend(extra.iter().map(std::string::ToString::to_string));
    args.push(target);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_to_string(&refs)
}

fn write_swc(path: &std::path::Path, catalog: &str, library_swf: Option<&[u8]>) {
    let file = std::fs::File::create(path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    writer.start_file("catalog.xml", opts).unwrap();
    writer.write_all(catalog.as_bytes()).unwrap();
    if let Some(swf) = library_swf {
        writer.start_file("library.swf", opts).unwrap();
        writer.write_all(swf).unwrap();
    }
    writer.finish().unwrap();
}

/// Minimal real SWFs (Ruffle-encoded header + one `DoABC2` carrying the
/// linker's minimal ABC) used as `library.swf` in fixture SWCs so the
/// link-side index finds an ABC per script.
const WIDGET_SWF_HEX: &str = "435753093900000078da55c0410d00100040d1af81838314d4d04000cc6ccc86203a28cad5736213410b8ee209bdd931abf525e6b490187e17ea99079e";
const WIDGET_SWF_SHA256: &str = "2977f5c6447f61416386317e3f191cc7f6ae04d17f103fece99a156f5ecb01b0";
const BAZ_SWF_HEX: &str = "435753093700000078daf3609cc090c2c020c1c8b05084010892f373f593524b12f59d12ab180418f418500100c88f06a0";
const BAZ_SWF_SHA256: &str = "c91226adefc8b10387a0fb7591bf230354e44d0115349234351077d9595e3338";

fn hex_bytes(hex: &str) -> Vec<u8> {
    let digits = hex.as_bytes();
    let mut out = Vec::with_capacity(digits.len() / 2);
    let mut i = 0;
    while i < digits.len() {
        out.push((hex_val(digits[i]) << 4) | hex_val(digits[i + 1]));
        i += 2;
    }
    out
}

fn hex_val(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'a'..=b'f' => b - b'a' + 10,
        _ => 0,
    }
}

const RSL_CATALOG: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<swc xmlns="http://www.adobe.com/flash/swccatalog/9">
  <versions><swc version="1.2" /></versions>
  <features><feature-script-deps /></features>
  <libraries><library path="library.swf">
    <script name="com/rsl/Widget" mod="1" signatureChecksum="2">
      <def id="com.rsl:Widget" />
      <dep id="Object" type="i" />
    </script>
    <digests>
      <digest type="SHA-256" signed="false" value="PLACEHOLDER" />
    </digests>
  </library></libraries>
</swc>"#;

fn rsl_catalog() -> String {
    RSL_CATALOG.replace("PLACEHOLDER", WIDGET_SWF_SHA256)
}

#[test]
fn library_path_def_resolves() {
    // `CompilerSwcContext` side of `resolveInheritance`: library-path
    // definitions resolve imports (the driver error check sees the same
    // catalog as dependency collection).
    let dir = scratch("libpath");
    std::fs::create_dir_all(dir.join("libs")).unwrap();
    std::fs::write(
        dir.join("UseBaz.as"),
        "package { import com.beta.Baz; public class UseBaz { public function UseBaz() { var z:Baz = new Baz(); } } }\n",
    )
    .unwrap();
    let catalog = rsl_catalog()
        .replace("com/rsl/Widget", "com/beta/Baz")
        .replace("com.rsl:Widget", "com.beta:Baz")
        .replace(WIDGET_SWF_SHA256, BAZ_SWF_SHA256);
    write_swc(
        &dir.join("libs").join("libB.swc"),
        &catalog,
        Some(&hex_bytes(BAZ_SWF_HEX)),
    );
    let swc = dir
        .join("libs")
        .join("libB.swc")
        .to_string_lossy()
        .into_owned();
    let (code, _, err) = compile(
        &dir,
        "UseBaz.as",
        &[&format!("-compiler.library-path+={swc}")],
    );
    assert_eq!(code, 0, "stderr was: {err}");
}

#[test]
fn corrupt_swc_reports_reference_line() {
    let dir = scratch("corrupt");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    std::fs::write(
        dir.join("bad.swc"),
        "this is not a zip file at all, just text ".repeat(4),
    )
    .unwrap();
    let swc = dir.join("bad.swc").to_string_lossy().into_owned();
    let (code, _, err) = compile(
        &dir,
        "Solo.as",
        &[&format!("-compiler.library-path+={swc}")],
    );
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("Error: unable to load SWC bad.swc: "),
        "stderr was: {err}"
    );
    assert!(err.contains("is not a SWC file."), "stderr was: {err}");
}

#[test]
fn tiny_file_reports_negative_seek() {
    // Under 22 bytes Java's `ZipFile` cannot even seek (`Negative seek
    // offset`, wrapped in `FilesNotRead`) instead of `NotASwcFile`.
    let dir = scratch("tiny");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    std::fs::write(dir.join("note.txt"), "just text\n").unwrap();
    let note = dir.join("note.txt").to_string_lossy().into_owned();
    let (code, _, err) = compile(
        &dir,
        "Solo.as",
        &[&format!("-compiler.library-path+={note}")],
    );
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains(
            "Error: unable to load SWC note.txt: unable to read files: Negative seek offset"
        ),
        "stderr was: {err}"
    );
}

#[test]
fn empty_zip_reports_missing_catalog() {
    let dir = scratch("emptyzip");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    {
        let file = std::fs::File::create(dir.join("bad.swc")).unwrap();
        zip::ZipWriter::new(file).finish().unwrap();
    }
    let swc = dir.join("bad.swc").to_string_lossy().into_owned();
    let (code, _, err) = compile(
        &dir,
        "Solo.as",
        &[&format!("-compiler.library-path+={swc}")],
    );
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains(
            "Error: unable to load SWC bad.swc: could not find catalog.xml within the SWC."
        ),
        "stderr was: {err}"
    );
}

#[test]
fn source_path_ancestor_entry_does_not_warn() {
    // Java adds the application parent unchecked, and only when no
    // declared entry already covers it (`SourcePath.java:277-288`):
    // an explicit ancestor entry (`-source-path+=<root>` for a
    // target under `<root>/skins/`) must not warn against the
    // parent it covers.
    let dir = scratch("overlap-ancestor");
    std::fs::create_dir_all(dir.join("skins")).unwrap();
    std::fs::write(
        dir.join("skins/Solo.as"),
        "package { public class Solo {} }\n",
    )
    .unwrap();
    let root = dir.to_string_lossy().into_owned();
    let (code, _, err) = compile(&dir, "skins/Solo.as", &[&format!("-source-path+={root}")]);
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(
        !err.contains("is a subdirectory of source path entry"),
        "stderr was: {err}"
    );
}

#[test]
fn source_path_overlap_warns_once() {
    let dir = scratch("overlap");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    std::fs::create_dir_all(dir.join("locale").join("en_US")).unwrap();
    let sub = dir
        .join("locale")
        .join("en_US")
        .to_string_lossy()
        .into_owned();
    let (code, _, err) = compile(&dir, "Solo.as", &[&format!("-source-path+={sub}")]);
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(
        err.contains("Warning: Source path entry, '")
            && err.contains("is a subdirectory of source path entry, '"),
        "stderr was: {err}"
    );
}

#[test]
fn rsl_without_loader_warns_with_target() {
    let dir = scratch("rsl");
    std::fs::create_dir_all(dir.join("libs")).unwrap();
    std::fs::write(
        dir.join("UseWidget.as"),
        "package { import com.rsl.Widget; public class UseWidget { public function UseWidget() { var w:Widget = new Widget(); } } }\n",
    )
    .unwrap();
    write_swc(
        &dir.join("libs").join("libRsl.swc"),
        &rsl_catalog(),
        Some(&hex_bytes(WIDGET_SWF_HEX)),
    );
    let swc = dir
        .join("libs")
        .join("libRsl.swc")
        .to_string_lossy()
        .into_owned();
    let (code, _, err) = compile(
        &dir,
        "UseWidget.as",
        &[
            &format!("-compiler.external-library-path+={swc}"),
            &format!("-runtime-shared-library-path+={swc},http://example1.com/rsl/libRsl.swf"),
        ],
    );
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(
        err.contains(": Warning: This compilation unit did not have a factoryClass specified in Frame metadata"),
        "stderr was: {err}"
    );
}

#[test]
fn swf_meta_bad_number_fails() {
    let dir = scratch("swfmeta");
    std::fs::write(
        dir.join("SwfMetaApp.as"),
        "package {\n [SWF(scriptRecursionLimit=\"abc\", scriptTimeLimit=\"15\")]\n public class SwfMetaApp { public function SwfMetaApp() {} } }\n",
    )
    .unwrap();
    let (code, _, err) = compile(&dir, "SwfMetaApp.as", &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("Error: Could not parse 'abc' as a number for scriptRecursionLimit."),
        "stderr was: {err}"
    );
}
