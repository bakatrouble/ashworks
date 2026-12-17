//! End-to-end `fontswf_cli::run` tests over the SDK-source font
//! fixtures (Roboto TTF/glyf, Lato OTF/CFF). Oracle for the
//! parse assertions: the `swf` reader plus the consumer lookup
//! rule of `MovieTranscoder.extractDefineFont` (tag name =
//! alias, bold/italic flags) — see `docs/workflow/fontswf.md`.

use std::path::PathBuf;

fn roboto_ttf() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apache-flex-sdk-4.16.1-src/frameworks/projects/mobiletheme",
        "/src/spark/skins/android4/assets/fonts/Roboto-Regular.ttf"
    )
    .to_string()
}

fn lato_otf() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apache-flex-sdk-4.16.1-src/frameworks/projects/flatspark",
        "/src/flatspark/assets/fonts/lato/Lato_Regular.otf"
    )
    .to_string()
}

fn temp_swf(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("fontswf-test-{}-{name}.swf", std::process::id()))
}

fn run(args: &[String]) -> (i32, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = fontswf_cli::run(args, &mut out, &mut err);
    (code, out, err)
}

fn parse_output(path: &PathBuf) -> swf::Swf<'static> {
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
fn df4_passthrough_carries_verbatim_cff_bytes() {
    let out_path = temp_swf("df4-cff");
    let args: Vec<String> = vec![
        "-4".into(),
        "-o".into(),
        out_path.to_string_lossy().into_owned(),
        lato_otf(),
    ];
    let (code, _out, err) = run(&args);
    assert_eq!(code, 0, "err: {err}");
    let font_bytes = std::fs::read(lato_otf()).expect("lato fixture");
    let expected_cff =
        flex_media::font::cff_table_bytes(&font_bytes, 0).expect("Lato carries a CFF table");
    let movie = parse_output(&out_path);
    let font4 = movie
        .tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont4(f) => Some(f),
            _ => None,
        })
        .expect("DefineFont4 tag present");
    assert_eq!(font4.name.as_bytes(), b"Lato");
    assert_eq!(font4.data, Some(expected_cff.as_slice()));
    // No license tag on the DF4 path (linker parity).
    assert!(
        !movie
            .tags
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineFontName { .. }))
    );
    let _ = std::fs::remove_file(&out_path);
}

#[test]
fn df4_with_unicode_range_warns_cff_subset_gate() {
    let out_path = temp_swf("df4-range");
    let args: Vec<String> = vec![
        "-4".into(),
        "-u".into(),
        "U+0041-U+005A".into(),
        "-o".into(),
        out_path.to_string_lossy().into_owned(),
        lato_otf(),
    ];
    let (code, _out, err) = run(&args);
    assert_eq!(code, 0, "err: {err}");
    assert!(err.contains("fontswf-cff-subset"), "{err}");
    let movie = parse_output(&out_path);
    assert!(
        movie
            .tags
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineFont4(_)))
    );
    let _ = std::fs::remove_file(&out_path);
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

/// Compiler-side consumer proof: a generated font SWF must
/// satisfy the `check_embed` font-face lookup (the port of
/// `MovieTranscoder.extractDefineFont` / `Dictionary.getFontFace`)
/// for its own alias+style, and miss on a wrong style.
#[test]
fn generated_swfs_satisfy_compiler_font_face_lookup() {
    use flex_media::{EmbedMeta, check_embed};

    fn messages(source: &str, name: &str, weight: Option<&str>) -> Vec<String> {
        let mut args = vec![
            ("source".to_string(), source.to_string()),
            (
                "mimeType".to_string(),
                "application/x-shockwave-flash".to_string(),
            ),
            ("fontName".to_string(), name.to_string()),
        ];
        if let Some(w) = weight {
            args.push(("fontWeight".to_string(), w.to_string()));
        }
        let meta = EmbedMeta {
            line: 1,
            col: 1,
            args,
            positional: Vec::new(),
        };
        check_embed(std::env::temp_dir().as_path(), &meta, &|_| false)
            .into_iter()
            .map(|d| d.message)
            .collect()
    }

    // DF3 (Roboto, plain): found as Roboto, missing as bold.
    let df3 = temp_swf("consumer-df3");
    let (code, _out, err) = run(&[
        "-3".into(),
        "-o".into(),
        df3.to_string_lossy().into_owned(),
        roboto_ttf(),
    ]);
    assert_eq!(code, 0, "err: {err}");
    let src = df3.to_string_lossy().into_owned();
    assert!(messages(&src, "Roboto", None).is_empty());
    assert!(messages(&src, "Roboto", Some("bold"))
        .iter()
        .any(|m| m.contains("not found")));
    let _ = std::fs::remove_file(&df3);

    // DF4 (Lato, plain): found as Lato.
    let df4 = temp_swf("consumer-df4");
    let (code, _out, err) = run(&[
        "-4".into(),
        "-o".into(),
        df4.to_string_lossy().into_owned(),
        lato_otf(),
    ]);
    assert_eq!(code, 0, "err: {err}");
    let src = df4.to_string_lossy().into_owned();
    assert!(messages(&src, "Lato", None).is_empty());
    assert!(messages(&src, "Lato", Some("bold"))
        .iter()
        .any(|m| m.contains("not found")));
    let _ = std::fs::remove_file(&df4);
}

/// TTC gate: collections embed face 0 with a named warning
/// (skip-if-absent, like the flex-media system-font probes).
#[test]
fn ttc_collection_warns_face_index_gate() {
    let ttc = "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc";
    if !std::path::Path::new(ttc).exists() {
        eprintln!("skip: {ttc} absent");
        return;
    }
    let out_path = temp_swf("ttc-face0");
    let (code, _out, err) = run(&[
        "-3".into(),
        "-u".into(),
        "U+0041-U+0043".into(),
        "-o".into(),
        out_path.to_string_lossy().into_owned(),
        ttc.to_string(),
    ]);
    assert_eq!(code, 0, "err: {err}");
    assert!(err.contains("fontswf-face-index"), "{err}");
    let _ = std::fs::remove_file(&out_path);
}

/// `-u '*'` is the documented full-face default, not a range error.
#[test]
fn wildcard_unicode_range_means_full_face() {
    let out_path = temp_swf("wildcard");
    let (code, _out, err) = run(&[
        "-3".into(),
        "-u".into(),
        "*".into(),
        "-o".into(),
        out_path.to_string_lossy().into_owned(),
        roboto_ttf(),
    ]);
    assert_eq!(code, 0, "err: {err}");
    let movie = parse_output(&out_path);
    let glyphs = movie
        .tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(f) => Some(f.glyphs.len()),
            _ => None,
        })
        .expect("font tag present");
    // Full-face walk covers far more than the 95 printable ASCII.
    assert!(glyphs > 200, "full Roboto walk, got {glyphs}");
    let _ = std::fs::remove_file(&out_path);
}

#[test]
fn args_parser_surface() {
    use fontswf_cli::args::{FontMode, parse};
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
