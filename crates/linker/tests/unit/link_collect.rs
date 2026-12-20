//! `[Embed]` staging tests: metadata args → [`EmbedAsset`] routing.
use flex_linker::link::{
    AssetKind, CollectError, EmbedSpec, collect_embed_assets, collect_embed_assets_with_context,
    prepare_assets,
};
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let dir: PathBuf = {
        let mut path = crate::manifest_dir();
        path.push("..");
        path.push("..");
        path.push("target");
        path.push("tmp");
        path.push("collect");
        path
    }
    .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn spec(class: &str, args: &[(&str, &str)], positional: &[&str]) -> EmbedSpec {
    EmbedSpec {
        class_name: class.to_string(),
        args: args
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect(),
        positional: positional
            .iter()
            .map(|value| (*value).to_string())
            .collect(),
    }
}

fn write_file(dir: &std::path::Path, name: &str, bytes: &[u8]) -> String {
    std::fs::write(dir.join(name), bytes).unwrap();
    name.to_string()
}

#[test]
fn png_routes_to_lossless_without_options() {
    let dir = scratch("png");
    let source = write_file(&dir, "a.png", b"fake-png-bytes");
    let assets = collect_embed_assets(&dir, &[spec("Main_ImgP", &[], &[&source])]).unwrap();
    assert_eq!(assets.len(), 1);
    assert_eq!(assets[0].class_name, "Main_ImgP");
    assert!(matches!(
        assets[0].kind,
        AssetKind::Png {
            compress: false,
            quality: None,
            scale9: None,
            smoothing: false,
        }
    ));
}

#[test]
fn jpeg_scale9_and_smoothing_round_trip() {
    let dir = scratch("jpg");
    let source = write_file(&dir, "b.jpg", b"fake-jpg-bytes");
    let full = spec(
        "Main_ImgJ",
        &[
            ("scaleGridTop", "2"),
            ("scaleGridLeft", "2"),
            ("scaleGridBottom", "18"),
            ("scaleGridRight", "18"),
            ("smoothing", "true"),
        ],
        &[&source],
    );
    let assets = collect_embed_assets(&dir, std::slice::from_ref(&full)).unwrap();
    assert!(matches!(
        assets[0].kind,
        AssetKind::Jpeg {
            scale9: Some(_),
            smoothing: true,
        }
    ));
    let partial = spec("Main_ImgJ", &[("scaleGridTop", "2")], &[&source]);
    let error =
        collect_embed_assets(&dir, std::slice::from_ref(&partial)).expect_err("partial grid");
    assert!(matches!(error, CollectError::InvalidGrid { .. }), "{error}");
}

#[test]
fn mime_type_overrides_extension() {
    let dir = scratch("mime");
    let source = write_file(&dir, "s.swf", b"FWSfake");
    let assets = collect_embed_assets(
        &dir,
        &[spec(
            "Main_S3",
            &[("mimeType", "application/x-shockwave-flash")],
            &[&source],
        )],
    )
    .unwrap();
    // Whole-SWF branch (`MovieTranscoder`): empty loader sprite, no
    // symbol extraction.
    assert!(matches!(assets[0].kind, AssetKind::WholeSwf));
    let with_symbol = spec(
        "Main_S1",
        &[("symbol", "SymOne")],
        &[&format!("{source}#ignored")],
    );
    let assets = collect_embed_assets(&dir, std::slice::from_ref(&with_symbol)).unwrap();
    assert!(matches!(assets[0].kind, AssetKind::SwfSymbol { .. }));
}

#[test]
fn font_flags_map_to_cff_passthrough() {
    let dir = scratch("font");
    let source = write_file(&dir, "f.ttf", b"fake-font-bytes");
    let cff = spec(
        "Main_F1",
        &[
            ("fontName", "CffFace"),
            ("mimeType", "application/x-font"),
            ("embedAsCFF", "true"),
        ],
        &[&source],
    );
    let assets = collect_embed_assets(&dir, std::slice::from_ref(&cff)).unwrap();
    assert!(matches!(
        assets[0].kind,
        AssetKind::Font {
            define_font4_passthrough: true,
            define_font3: false,
            ..
        }
    ));
    let outline = spec(
        "Main_F2",
        &[("fontName", "CffFace2"), ("unicodeRange", "U+0020-U+007E")],
        &[&source],
    );
    let assets = collect_embed_assets(&dir, std::slice::from_ref(&outline)).unwrap();
    match &assets[0].kind {
        AssetKind::Font {
            unicode_range,
            define_font4_passthrough: false,
            ..
        } => assert_eq!(unicode_range.as_deref(), Some("U+0020-U+007E")),
        other => panic!("unexpected font kind: {other:?}"),
    }
}

#[test]
fn font_declared_style_parses_weight_and_style_params() {
    // `FontTranscoder.getFontStyle` parity: the pair is present when
    // either param appears; numeric weights >= 700 count as bold.
    let dir = scratch("font-style");
    let source = write_file(&dir, "f.ttf", b"fake-font-bytes");
    let styled = |class: &str, args: &[(&str, &str)]| {
        let assets =
            collect_embed_assets(&dir, std::slice::from_ref(&spec(class, args, &[&source])))
                .unwrap();
        match &assets[0].kind {
            AssetKind::Font { declared_style, .. } => *declared_style,
            other => panic!("unexpected font kind: {other:?}"),
        }
    };
    assert_eq!(
        styled(
            "Main_S1",
            &[
                ("fontName", "Styled"),
                ("fontWeight", "bold"),
                ("fontStyle", "italic"),
            ],
        ),
        Some((true, true))
    );
    assert_eq!(
        styled("Main_S2", &[("fontWeight", "700")]),
        Some((true, false))
    );
    assert_eq!(
        styled("Main_S3", &[("fontStyle", "oblique")]),
        Some((false, true))
    );
    assert_eq!(
        styled("Main_S4", &[("fontWeight", "normal")]),
        Some((false, false))
    );
    assert_eq!(styled("Main_S5", &[("fontName", "Plain")]), None);
}

#[test]
fn data_kinds_route_to_binary_svg_pbj_fxg() {
    let dir = scratch("data");
    for (name, kind_check) in [
        ("m.mp3", "mp3"),
        ("v.svg", "svg"),
        ("s.pbj", "pbj"),
        ("x.fxg", "fxg"),
        ("d.xml", "xml"),
    ] {
        let source = write_file(&dir, name, b"fake-bytes");
        let assets = collect_embed_assets(&dir, &[spec("Main_A", &[], &[&source])]).unwrap();
        if kind_check == "xml" {
            // `XMLTranscoder` (extension-routed `text/xml`) generates a
            // data-literal class and stages no tag.
            assert!(assets.is_empty(), "xml stages no asset: {assets:?}");
            continue;
        }
        let ok = matches!(
            (kind_check, &assets[0].kind),
            ("mp3", AssetKind::Mp3)
                | ("svg", AssetKind::Svg)
                | ("pbj", AssetKind::Pbj)
                | ("fxg", AssetKind::Fxg { .. })
        );
        assert!(ok, "{kind_check}: {:?}", assets[0].kind);
    }
}

#[test]
fn missing_file_and_unknown_kind_error() {
    let dir = scratch("missing");
    let error =
        collect_embed_assets(&dir, &[spec("Main_M", &[], &["gone.png"])]).expect_err("absent");
    assert!(matches!(error, CollectError::Unresolved { .. }), "{error}");
    let source = write_file(&dir, "data.zzz", b"fake-bytes");
    let error =
        collect_embed_assets(&dir, &[spec("Main_Z", &[], &[&source])]).expect_err("no transcoder");
    assert!(matches!(error, CollectError::UnknownKind { .. }), "{error}");
}

#[test]
fn skin_class_only_stages_nothing() {
    let dir = scratch("skin");
    let assets = collect_embed_assets(
        &dir,
        &[spec("Main_S", &[("skinClass", "skins.PlainSkin")], &[])],
    )
    .unwrap();
    assert!(assets.is_empty());
}

#[test]
fn hash_symbol_splits_source() {
    let dir = scratch("hash");
    let source = write_file(&dir, "s.swf", b"FWSfake");
    let combined = format!("{source}#SymOne");
    let assets = collect_embed_assets(&dir, &[spec("Main_S", &[], &[&combined])]).unwrap();
    assert!(matches!(assets[0].kind, AssetKind::SwfSymbol { .. }));
}

#[test]
fn collected_png_prepares_to_lossless() {
    // Java `LosslessImageTranscoder` turns an uncompressed PNG (no
    // `compress`/`quality` args) into `DefineBitsLossless`, while
    // `quality` without `compress` is rejected
    // (LosslessImageTranscoder.java:125-134). Stage a synthetic
    // one-pixel PNG through the same collect → prepare path.
    const PIXEL_PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6,
        0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240,
        31, 0, 5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    let dir = scratch("png-lossless");
    let source = write_file(&dir, "pixel.png", PIXEL_PNG);
    let assets = collect_embed_assets(&dir, &[spec("Main_ImgP", &[], &[&source])]).unwrap();
    assert_eq!(assets.len(), 1);
    let (prepared, _) = prepare_assets(&assets).unwrap();
    assert_eq!(prepared.len(), 1);
    assert!(matches!(
        prepared[0],
        flex_linker::link::PreparedAsset::Lossless { .. }
    ));
}

#[test]
fn collect_error_display_is_byte_identical_and_has_no_source() {
    // #58: thiserror derive over `embed_path` (the embed path, never an
    // error source). Display strings are the former manual impl's text,
    // and Error::source() stays None for every variant.
    use std::error::Error as _;
    let cases = [
        (
            CollectError::Unresolved {
                embed_path: "img/a.png".to_string(),
            },
            "unable to resolve 'img/a.png' for transcoding",
        ),
        (
            CollectError::UnknownKind {
                embed_path: "img/a.xyz".to_string(),
            },
            "unable to transcode 'img/a.xyz'",
        ),
        (
            CollectError::InvalidGrid {
                embed_path: "img/a.png".to_string(),
            },
            "the scaling grid for 'img/a.png' must have all four corners defined",
        ),
    ];
    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
        assert!(
            error.source().is_none(),
            "{error} must have no source chain"
        );
    }
}

/// Leading-slash embed sources resolve under the owning source's
/// path root (`EmbedUtil.java:60-72`) when the caller supplies the
/// context; the context-free entry point keeps the old
/// document-dir-only behavior (unresolved).
#[test]
fn leading_slash_source_resolves_under_path_root() {
    let root = scratch("leading-slash");
    let src_dir = root.join("skins");
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(&src_dir).unwrap();
    write_file(&root.join("assets"), "pic.png", b"fake-png-bytes");
    let spec = spec("Main_ImgP", &[], &["/assets/pic.png"]);
    let err = collect_embed_assets(&src_dir, std::slice::from_ref(&spec)).unwrap_err();
    assert_eq!(
        err,
        CollectError::Unresolved {
            embed_path: "/assets/pic.png".to_string()
        }
    );
    let dirs = vec![root.clone()];
    let path_root = flex_media::path_root_for(&src_dir.join("Skin.as"), &dirs).unwrap();
    assert_eq!(path_root, root);
    let ctx = flex_media::EmbedResolveContext::with_roots(&src_dir, Some(&path_root), &dirs);
    let assets = collect_embed_assets_with_context(&src_dir, &[spec], &ctx).unwrap();
    assert_eq!(assets.len(), 1);
    assert_eq!(assets[0].class_name, "Main_ImgP");
}
