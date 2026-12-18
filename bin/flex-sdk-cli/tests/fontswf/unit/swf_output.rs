//! Generated-SWF shape tests: DF4 CFF passthrough, the
//! compiler-side consumer lookup, and the TTC/wildcard gates.
//! Shared fixtures/helpers live in `cli`.

use crate::cli::{lato_otf, parse_output, roboto_ttf, run, temp_swf};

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
    assert!(
        messages(&src, "Roboto", Some("bold"))
            .iter()
            .any(|m| m.contains("not found"))
    );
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
    assert!(
        messages(&src, "Lato", Some("bold"))
            .iter()
            .any(|m| m.contains("not found"))
    );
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
