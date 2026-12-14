//! `mxmlc-cli` flag tests: single-dash rewriting, locale layering,
//! multi-value splitting, movie overrides and RSL staging — driven through
//! the public [`mxmlc_cli::cli::run`] with the same assertions on the same
//! values.

use std::path::{Path, PathBuf};

use super::cli_basic::run_to_string;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir =
        std::env::temp_dir().join(format!("mxmlc-cli-unit-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

fn base_args(dir: &Path) -> Vec<String> {
    vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture().to_string_lossy().into_owned(),
    ]
}

/// Compile `file` (absolute) with the fixture config and no SDK flexlib.
fn compile(dir: &Path, file: &str, extra: &[&str]) -> (u8, String, String) {
    let target = dir.join(file).to_string_lossy().into_owned();
    let mut args = base_args(dir);
    args.extend(extra.iter().map(std::string::ToString::to_string));
    args.push(target);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_to_string(&refs)
}

fn single_double_equivalent(single: &[&str], double: &[&str]) {
    single_double_equivalent_want(single, double, "cannot read 'Missing.as'");
}

fn single_double_equivalent_want(single: &[&str], double: &[&str], want: &str) {
    // Both spellings parse identically: same exit and same stderr, proving
    // the single-dash spelling was accepted (rewritten) rather than
    // rejected as an unknown flag.
    let single_out = run_to_string(single);
    let double_out = run_to_string(double);
    assert_eq!(single_out, double_out);
    // Reference exits 1 for the unreadable target (one `Error:` line).
    assert_eq!(single_out.0, 1);
    assert!(
        single_out.2.contains(want),
        "stderr was: {}",
        single_out.2
    );
}

#[test]
fn single_dash_staging_flags_rewritten() {
    // Blocker-7 flags accept the Java single-dash spelling.
    // A missing source-path directory fails config commit first
    // (`CannotOpen`, measured against the binary SDK:
    // `-source-path=d Missing.as` -> `unable to open 'd'`).
    single_double_equivalent_want(
        &["-source-path=d", "Missing.as"],
        &["--source-path=d", "Missing.as"],
        "unable to open 'd'",
    );
    single_double_equivalent(
        &["-locale=en_US", "Missing.as"],
        &["--locale=en_US", "Missing.as"],
    );
    single_double_equivalent(
        &["-theme=x.css", "Missing.as"],
        &["--theme=x.css", "Missing.as"],
    );
    single_double_equivalent(
        &["-namespace=u,m", "Missing.as"],
        &["--namespace=u,m", "Missing.as"],
    );
    single_double_equivalent(
        &["-runtime-shared-library-path=s.swc,r.swf", "Missing.as"],
        &["--runtime-shared-library-path=s.swc,r.swf", "Missing.as"],
    );
    single_double_equivalent(
        &["-static-link-runtime-shared-libraries=false", "Missing.as"],
        &["--static-link-runtime-shared-libraries=false", "Missing.as"],
    );
}

#[test]
fn single_dash_movie_flags_rewritten() {
    // Movie flags accept the Java single-dash spelling too.
    single_double_equivalent(
        &["-use-network=false", "Missing.as"],
        &["--use-network=false", "Missing.as"],
    );
    single_double_equivalent(
        &["-default-size", "800", "600", "Missing.as"],
        &["--default-size", "800", "600", "Missing.as"],
    );
    single_double_equivalent(
        &["-default-background-color=0xFF0000", "Missing.as"],
        &["--default-background-color=0xFF0000", "Missing.as"],
    );
    single_double_equivalent(
        &["-default-script-limits", "2000", "90", "Missing.as"],
        &["--default-script-limits", "2000", "90", "Missing.as"],
    );
    single_double_equivalent(
        &["-default-frame-rate=30", "Missing.as"],
        &["--default-frame-rate=30", "Missing.as"],
    );
    single_double_equivalent(
        &["-frames.frame=extra,Foo", "Missing.as"],
        &["--frames.frame=extra,Foo", "Missing.as"],
    );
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

/// Dump the resolved config for `extra` CLI flags; returns the dump text.
fn dump_config(dir: &Path, extra: &[&str]) -> String {
    let dump = dir.join("dump.xml");
    let mut args = base_args(dir);
    args.extend(extra.iter().map(std::string::ToString::to_string));
    args.push("--dump-config".to_string());
    args.push(dump.to_string_lossy().into_owned());
    args.push("Main.mxml".to_string());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, _, err) = run_to_string(&refs);
    // The dump is written, then the missing file-spec errors like the
    // reference (`-dump-config` + missing target → exit 1; binary SDK).
    assert_eq!(code, 1, "stderr was: {err}");
    std::fs::read_to_string(&dump).expect("read dump")
}

#[test]
fn locale_flag_layers_over_config() {
    let dir = scratch("locale");
    let dumped = dump_config(&dir, &["--locale", "en_US,ja_JP"]);
    assert!(
        dumped.contains("<!-- compiler.locale: specifies"),
        "{dumped}"
    );
    assert!(
        dumped.contains("<locale-element>en_US</locale-element>"),
        "{dumped}"
    );
    assert!(
        dumped.contains("<locale-element>ja_JP</locale-element>"),
        "{dumped}"
    );
    // Absent flags stay `None` (config-file layer applies: the default).
    let dumped = dump_config(&dir, &[]);
    assert!(
        dumped.contains("<locale-element>en_US</locale-element>"),
        "{dumped}"
    );
    assert!(!dumped.contains("ja_JP"), "{dumped}");
}

#[test]
fn split_multi_comma_and_repeatable() {
    let dir = scratch("multi");
    let dumped = dump_config(&dir, &["--locale", "foo,bar", "--locale", "baz"]);
    for locale in ["foo", "bar", "baz"] {
        assert!(
            dumped.contains(&format!("<locale-element>{locale}</locale-element>")),
            "{dumped}"
        );
    }
    // Java `-locale=` (empty) is `Some(empty)`: the variable renders
    // its usage form (no values), unlike the absent flag (`en_US`).
    let dumped = dump_config(&dir, &["--locale="]);
    assert!(dumped.contains("<!-- compiler.locale usage:"), "{dumped}");
    assert!(
        !dumped.contains("<locale-element>en_US</locale-element>"),
        "{dumped}"
    );
}

#[test]
fn dump_config_relativizes_absolute_output_against_workdir() {
    // Runners rewrite `-output=output.swf` absolute; the dump shows
    // the value as given (relative), so it relativizes the output.
    let dir = scratch("dumpoutput");
    let previous = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(&dir).expect("chdir scratch");
    let absolute = dir.join("output.swf").to_string_lossy().into_owned();
    let dumped = dump_config(&dir, &["-output", &absolute]);
    std::env::set_current_dir(&previous).expect("restore cwd");
    assert!(dumped.contains("<output>output.swf</output>"), "{dumped}");
    assert!(!dumped.contains(&absolute), "{dumped}");
}

#[test]
fn movie_flags_parse_into_overrides() {
    let dir = scratch("movie");
    std::fs::write(dir.join("TinyMain.as"), TINY_AS).expect("write TinyMain.as");
    let out = dir.join("TinyMain.swf").to_string_lossy().into_owned();
    let (code, _, err) = compile(
        &dir,
        "TinyMain.as",
        &[
            "--output",
            &out,
            "--use-network=false",
            "--default-size",
            "800",
            "600",
            "--default-background-color",
            "#FF0000",
            "--default-script-limits",
            "2000",
            "90",
            "--default-frame-rate",
            "30",
        ],
    );
    assert_eq!(code, 0, "stderr was: {err}");
    let swf = std::fs::read(&out).expect("output.swf written");
    let buf = swf::decompress_swf(&swf[..]).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    // CLI movie overrides land in the emitted header/tags.
    let size = movie.header.stage_size();
    assert_eq!((size.x_max.get() - size.x_min.get()) / 20, 800);
    assert_eq!((size.y_max.get() - size.y_min.get()) / 20, 600);
    assert!((movie.header.frame_rate().to_f32() - 30.0).abs() < f32::EPSILON);
    let mut background = None;
    let mut limits = None;
    for tag in &movie.tags {
        match tag {
            swf::Tag::SetBackgroundColor(color) => background = Some((color.r, color.g, color.b)),
            swf::Tag::ScriptLimits {
                max_recursion_depth,
                timeout_in_seconds,
            } => {
                limits = Some((*max_recursion_depth, *timeout_in_seconds));
            }
            _ => {}
        }
    }
    assert_eq!(background, Some((255, 0, 0)));
    assert_eq!(limits, Some((2000, 90)));
    // use-network=false clears the network-sandbox bit (no-network SWF).
    let file_attrs = movie.tags.iter().find_map(|tag| match tag {
        swf::Tag::FileAttributes(attrs) => Some(attrs),
        _ => None,
    });
    assert_eq!(
        file_attrs.map(|attrs| attrs.contains(swf::FileAttributes::USE_NETWORK_SANDBOX)),
        Some(false)
    );
}

#[test]
fn movie_flags_absent_stay_default() {
    let dir = scratch("movie-default");
    std::fs::write(dir.join("TinyMain.as"), TINY_AS).expect("write TinyMain.as");
    let out = dir.join("TinyMain.swf").to_string_lossy().into_owned();
    let (code, _, err) = compile(&dir, "TinyMain.as", &["--output", &out]);
    assert_eq!(code, 0, "stderr was: {err}");
    let swf = std::fs::read(&out).expect("output.swf written");
    let buf = swf::decompress_swf(&swf[..]).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    // Absent flags fall through to the config file / baked defaults.
    let size = movie.header.stage_size();
    assert_eq!((size.x_max.get() - size.x_min.get()) / 20, 500);
    assert_eq!((size.y_max.get() - size.y_min.get()) / 20, 375);
}

#[test]
fn movie_flag_out_of_range_is_an_error() {
    let dir = scratch("movie-range");
    std::fs::write(dir.join("TinyMain.as"), TINY_AS).expect("write TinyMain.as");
    // Reference shape (binary SDK 4.16.1; fabricated `t28-size-zero`):
    // `command line: Error: variable default-size specifies illegal
    // dimensions '0,600'` with the help suffix, exit 1.
    let (code, _, err) = compile(&dir, "TinyMain.as", &["--default-size", "0", "600"]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains(
            "command line: Error: variable default-size specifies illegal dimensions '0,600'"
        ),
        "stderr was: {err}"
    );
    let (code, _, err) = compile(&dir, "TinyMain.as", &["--default-background-color=banana"]);
    assert_eq!(code, 2, "stderr was: {err}");
    assert!(
        err.contains("invalid -default-background-color"),
        "stderr was: {err}"
    );
}

#[test]
fn cli_rsl_entries_stage_swc_and_ignore_empty() {
    let dir = scratch("rsl");
    // A real staged SWC (catalog def) behind the RSL flag: the CLI
    // accepts the `swc,rsl-url[,failover]` shape and stages it (a missing
    // SWC is skipped quietly). The reference `Analyze1` import check below
    // proves the flag parsed: an unparsed flag would exit 2 as a clap
    // error instead.
    //
    // NOTE: SWC-defined imports do not resolve yet — `asc-frontend`
    // `Resolver::finish` runs catalog-less (driver gap, sibling work), so
    // Analyze rejects the import before the linker sees the staged SWC.
    // The `swc → urls` association itself is covered by the
    // `staging::validate::dynamic_rsl_links` unit tests.
    let libs = dir.join("libs");
    std::fs::create_dir_all(&libs).expect("create libs");
    let catalog = r#"<?xml version="1.0" encoding="utf-8"?>
<swc xmlns="http://www.adobe.com/flash/swccatalog/9">
  <versions><swc version="1.2" /></versions>
  <libraries>
    <library path="library.swf">
      <script name="test/RslClass" mod="1" signatureChecksum="2">
        <def id="test:RslClass" />
      </script>
    </library>
  </libraries>
</swc>"#;
    write_catalog_swc(&libs, "rsl.swc", catalog);
    std::fs::write(
        dir.join("NeedsRsl.as"),
        "package { import test.RslClass; public class NeedsRsl { public var c:RslClass; } }",
    )
    .expect("write NeedsRsl.as");
    let swc = libs.join("rsl.swc").to_string_lossy().into_owned();
    let rsl = format!("{swc},http://x/a.swf,http://y/a.swf");
    // A CLI `-runtime-shared-library-path` forces dynamic linking unless an
    // explicit `-static-link-runtime-shared-libraries=true` is also given
    // (`Configuration.setOverrideStaticLinkRsl`, "if you use -rslp on the
    // command line it will take effect"): the digest-less SWC fails with
    // the reference MissingUnsignedLibraryDigest body (exit 1).
    let (code, _, err) = compile(
        &dir,
        "NeedsRsl.as",
        &[&format!("--runtime-shared-library-path={rsl}")],
    );
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("No unsigned digest found in catalog.xml of the library"),
        "stderr was: {err}"
    );
    // Dynamic RSL linkage verifies digests at stage time (reference
    // `MissingUnsignedLibraryDigest`).
    let (code, _, err) = compile(
        &dir,
        "NeedsRsl.as",
        &[
            "--runtime-shared-library-path",
            &rsl,
            "--static-link-runtime-shared-libraries=false",
        ],
    );
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("No unsigned digest found in catalog.xml of the library"),
        "stderr was: {err}"
    );
    // An explicit CLI `-static-link-runtime-shared-libraries=true` wins
    // over the `-rslp` override (the option "takes effect" only without
    // it): no digest check runs, the SWC links statically instead.
    let (code, _, err) = compile(
        &dir,
        "NeedsRsl.as",
        &[
            "--runtime-shared-library-path",
            &rsl,
            "--static-link-runtime-shared-libraries=true",
        ],
    );
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        !err.contains("No unsigned digest found in catalog.xml of the library"),
        "static must skip digest verification, stderr was: {err}"
    );
    // Empty values stage nothing (same success as the absent flag).
    let (code, _, err) = compile(&dir, "NeedsRsl.as", &["--runtime-shared-library-path="]);
    let (plain_code, _, plain_err) = compile(&dir, "NeedsRsl.as", &[]);
    assert_eq!((code, err), (plain_code, plain_err));
}

fn write_catalog_swc(dir: &Path, name: &str, catalog: &str) {
    use std::io::Write as _;
    let file = std::fs::File::create(dir.join(name)).expect("create swc");
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("catalog.xml", opts).expect("zip catalog");
    zip.write_all(catalog.as_bytes()).expect("write catalog");
    zip.finish().expect("finish swc");
}
