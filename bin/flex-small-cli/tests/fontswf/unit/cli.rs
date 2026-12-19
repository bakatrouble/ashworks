//! End-to-end `flex_fontswf::run` tests over the SDK-source font
//! fixtures (Roboto TTF/glyf, Lato OTF/CFF). Oracle for the
//! parse assertions: the `swf` reader plus the consumer lookup
//! rule of `MovieTranscoder.extractDefineFont` (tag name =
//! alias, bold/italic flags) — see `docs/workflow/fontswf.md`.

use std::path::PathBuf;

pub(crate) fn roboto_ttf() -> String {
    golden_harness::corpus::sdk_src_dir()
        .join("frameworks/projects/mobiletheme/src/spark/skins/android4/assets/fonts/Roboto-Regular.ttf")
        .to_string_lossy()
        .into_owned()
}

pub(crate) fn lato_otf() -> String {
    golden_harness::corpus::sdk_src_dir()
        .join("frameworks/projects/flatspark/src/flatspark/assets/fonts/lato/Lato_Regular.otf")
        .to_string_lossy()
        .into_owned()
}

pub(crate) fn temp_swf(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("fontswf-test-{}-{name}.swf", std::process::id()))
}

pub(crate) fn run(args: &[String]) -> (i32, String, String) {
    let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let mut inv = flex_cli_kit::Invocation::new(args, &mut out, &mut err);
    let code = flex_fontswf::run(&mut inv).as_i32();
    (
        code,
        String::from_utf8(out).expect("fontswf stdout is utf8"),
        String::from_utf8(err).expect("fontswf stderr is utf8"),
    )
}

pub(crate) fn parse_output(path: &PathBuf) -> swf::Swf<'static> {
    let bytes = std::fs::read(path).expect("output swf exists");
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress output");
    // Test-only leak: the parsed movie borrows the decompressed buf.
    let buf: &'static swf::SwfBuf = Box::leak(Box::new(buf));
    swf::parse_swf(buf).expect("parse output")
}

#[test]
fn missing_input_prints_error_and_usage() {
    let (code, out, _err) = run(&[]);
    assert_eq!(code, 1);
    assert!(out.contains("Error: Missing font input path"), "{out}");
    assert!(
        out.contains("Usage: fontswf [options] <Font File>"),
        "{out}"
    );
}

#[test]
fn help_exits_zero_with_options_table() {
    for flag in ["-help", "--help"] {
        let (code, out, _err) = run(&[flag.to_string()]);
        assert_eq!(code, 0, "{flag}");
        assert!(out.contains("-4"), "{out}");
        assert!(out.contains("-aaa"), "{out}");
        assert!(out.contains("-unicode-range"), "{out}");
    }
}

#[test]
fn unknown_option_is_an_error() {
    let (code, _out, err) = run(&["-bogus".to_string(), roboto_ttf()]);
    assert_eq!(code, 1);
    assert!(err.contains("unknown option"), "{err}");
}

#[test]
fn missing_input_file_is_an_error() {
    let (code, _out, err) = run(&["/nonexistent/font.ttf".to_string()]);
    assert_eq!(code, 1);
    assert!(err.contains("/nonexistent/font.ttf"), "{err}");
}

#[test]
fn define_font3_subset_roundtrips_through_consumer_shape() {
    let out_path = temp_swf("df3-subset");
    let _ = std::fs::remove_file(&out_path);
    let args: Vec<String> = vec![
        "-3".into(),
        "-u".into(),
        "U+0041-U+0043".into(),
        "-o".into(),
        out_path.to_string_lossy().into_owned(),
        roboto_ttf(),
    ];
    let (code, out, err) = run(&args);
    assert_eq!(code, 0, "err: {err}");
    assert!(out.contains("Reading font from file:"), "{out}");
    assert!(out.contains("Generated SWF at "), "{out}");
    assert!(out.contains(" in "), "{out}");

    let movie = parse_output(&out_path);
    let font = movie
        .tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(f) if f.version == 3 => Some(f.as_ref()),
            _ => None,
        })
        .expect("DefineFont3 tag present");
    // Consumer rule (extractDefineFont): name = family by default.
    assert_eq!(font.name.as_bytes(), b"Roboto");
    assert!(!font.flags.contains(swf::FontFlag::IS_BOLD));
    assert!(!font.flags.contains(swf::FontFlag::IS_ITALIC));
    // Always-space + A,B,C (FontBuilder.addCharset budget rule).
    let codes: Vec<u32> = font.glyphs.iter().map(|g| u32::from(g.code)).collect();
    assert_eq!(codes, vec![0x20, 0x41, 0x42, 0x43]);
    assert!(font.layout.is_some());
    // Java-canonical name encoding (SwfEncoder.writeLengthString):
    // length byte includes the trailing NUL the Java reader drops.
    let raw = std::fs::read(&out_path).expect("output swf exists");
    let plain = swf::decompress_swf(&raw[..]).expect("decompress");
    assert!(
        plain.data.windows(8).any(|w| w == b"\x07Roboto\x00"),
        "DF3 name must be length-prefixed with trailing NUL"
    );
    // License tag (FontBuilder.java:342-349) and symbol export.
    assert!(
        movie
            .tags
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineFontName { .. }))
    );
    let exported = movie.tags.iter().any(|t| match t {
        swf::Tag::ExportAssets(list) => list
            .iter()
            .any(|a| a.id == 1 && a.name.as_bytes() == b"Roboto"),
        _ => false,
    });
    assert!(exported, "ExportAssets must carry the alias");
    assert!(movie.tags.iter().any(|t| matches!(t, swf::Tag::ShowFrame)));
    let _ = std::fs::remove_file(&out_path);
}

#[test]
fn alias_and_declared_style_land_on_the_tag() {
    let out_path = temp_swf("alias-bold");
    let args: Vec<String> = vec![
        "-3".into(),
        "-a".into(),
        "MyAlias".into(),
        "-bold".into(),
        "-italic".into(),
        "-o".into(),
        out_path.to_string_lossy().into_owned(),
        roboto_ttf(),
    ];
    let (code, _out, err) = run(&args);
    assert_eq!(code, 0, "err: {err}");
    let movie = parse_output(&out_path);
    let font = movie
        .tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(f) => Some(f.as_ref()),
            _ => None,
        })
        .expect("font tag present");
    assert_eq!(font.name.as_bytes(), b"MyAlias");
    assert!(
        font.flags
            .contains(swf::FontFlag::IS_BOLD | swf::FontFlag::IS_ITALIC)
    );
    let _ = std::fs::remove_file(&out_path);
}

#[test]
fn default_mode_on_glyf_face_falls_back_to_df3_with_gate_warning() {
    let out_path = temp_swf("default-glyf");
    let args: Vec<String> = vec![
        "-o".into(),
        out_path.to_string_lossy().into_owned(),
        roboto_ttf(),
    ];
    let (code, _out, err) = run(&args);
    assert_eq!(code, 0, "err: {err}");
    assert!(err.contains("fontswf-cff-synthesis"), "{err}");
    let movie = parse_output(&out_path);
    assert!(movie.tags.iter().any(|t| matches!(
        t,
        swf::Tag::DefineFont2(f) if f.version == 3
    )));
    let _ = std::fs::remove_file(&out_path);
}

#[test]
fn explicit_df4_on_glyf_face_is_the_named_gate_error() {
    let args: Vec<String> = vec!["-4".into(), roboto_ttf()];
    let (code, _out, err) = run(&args);
    assert_eq!(code, 1);
    assert!(err.contains("fontswf-cff-synthesis"), "{err}");
    assert!(err.contains("-3"), "{err}");
}

#[test]
fn invalid_unicode_range_is_an_error() {
    let args: Vec<String> = vec!["-u".into(), "U+ZZZZ".into(), roboto_ttf()];
    let (code, _out, err) = run(&args);
    assert_eq!(code, 1);
    assert!(err.contains("invalid unicodeRange"), "{err}");
}

#[test]
fn default_output_path_derives_swf_extension() {
    let stem = std::env::temp_dir().join(format!("fontswf-test-{}-derived", std::process::id()));
    let input = stem.with_extension("ttf");
    let expected = stem.with_extension("swf");
    std::fs::copy(roboto_ttf(), &input).expect("copy fixture");
    let _ = std::fs::remove_file(&expected);
    let args: Vec<String> = vec!["-3".into(), input.to_string_lossy().into_owned()];
    let (code, out, err) = run(&args);
    assert_eq!(code, 0, "err: {err}");
    assert!(expected.exists(), "derived output at {expected:?}: {out}");
    let _ = std::fs::remove_file(&input);
    let _ = std::fs::remove_file(&expected);
}

#[test]
fn args_parser_surface() {
    use flex_fontswf::args::{FontMode, parse};
    let parsed = parse(&[
        "-4".into(),
        "-aaa".into(),
        "false".into(),
        "-alias=Eq".into(),
        "--".into(),
        "in.ttf".into(),
    ])
    .expect("parse");
    assert_eq!(parsed.mode, FontMode::DefineFont4 { explicit: true });
    assert_eq!(parsed.advanced_anti_aliasing, Some(false));
    assert_eq!(parsed.alias.as_deref(), Some("Eq"));
    assert_eq!(parsed.input.as_deref(), Some("in.ttf"));

    let parsed = parse(&["-bold=false".into(), "in.ttf".into()]).expect("parse");
    assert_eq!(parsed.bold, Some(false));

    assert!(parse(&["-a".into()]).is_err(), "missing value errors");
    assert!(parse(&["-aaa=maybe".into(), "in.ttf".into()]).is_err());
    assert!(parse(&["one.ttf".into(), "two.ttf".into()]).is_err());
}
