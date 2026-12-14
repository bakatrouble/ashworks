//! Unified `[Embed]` dispatch + font loop + FXG symbol class +
//! SVG text gate. Synthetic inputs only.

use flex_media::{
    EmbedContext, EmbedMeta, EmbedRequest, EmbedTranscodeError, FlexResourceResolver,
    TranscodedAsset, check_embed, mime_for_source, route_embed, transcode_embed,
    transcode_fxg_symbol_class,
};
use std::collections::HashMap;
use std::path::PathBuf;

fn sdk_roboto() -> Vec<u8> {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apache-flex-sdk-4.16.1-src/frameworks/projects/mobiletheme",
        "/src/spark/skins/android4/assets/fonts/Roboto-Regular.ttf"
    );
    std::fs::read(p).expect("SDK Roboto-Regular.ttf fixture")
}

fn png_2x2() -> Vec<u8> {
    let image: image::RgbaImage =
        image::ImageBuffer::from_pixel(2, 2, image::Rgba([255u8, 0, 0, 255]));
    let mut out = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode png");
    out
}

fn run(
    req: &EmbedRequest,
    files: &HashMap<String, Vec<u8>>,
    skin_found: bool,
) -> Result<flex_media::DispatchOutcome, EmbedTranscodeError> {
    let resolve = |path: &str| files.get(path).cloned();
    let find = |_: &str| skin_found;
    let context = EmbedContext {
        resolve: &resolve,
        find_skin_source: &find,
        fxg_resolver: None,
    };
    transcode_embed(req, &context)
}

fn no_files() -> HashMap<String, Vec<u8>> {
    HashMap::new()
}

#[test]
fn route_infers_mime_and_inserts_export_symbol() {
    let routed =
        route_embed(None, Some("a/b.png"), None, None, None, "pkg.Img").expect("png route");
    assert_eq!(routed.mime_type, "image/png");
    assert_eq!(routed.export_symbol.as_deref(), Some("pkg.Img"));
    let routed =
        route_embed(None, Some("a/b.png"), None, Some("Sym"), None, "pkg.Img").expect("png route");
    assert_eq!(routed.export_symbol, None);
    let routed = route_embed(None, None, Some("skins.PlainSkin"), None, None, "pkg.Skin")
        .expect("skin route");
    assert_eq!(routed.mime_type, "skin");
}

#[test]
fn route_unrecognized_extension_and_no_matching_transcoder() {
    let err = route_embed(None, Some("a.zzz"), None, None, None, "pkg.X").unwrap_err();
    assert!(
        matches!(err, EmbedTranscodeError::UnrecognizedExtension { .. }),
        "{err}"
    );
    assert_eq!(
        err.to_string(),
        "'a.zzz' does not have a recognized extension, and a mimeType was not provided"
    );
    let err = route_embed(
        Some("application/x-nope"),
        Some("a.bin"),
        None,
        None,
        None,
        "pkg.X",
    )
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        "no transcoder registered for mimeType 'application/x-nope'"
    );
    assert_eq!(mime_for_source("x/y/fxg.fxg"), Some("text/fxg"));
    assert_eq!(mime_for_source("x/y/pic.SVGZ"), Some("image/svg"));
    assert_eq!(
        mime_for_source("x/y/f.ttf"),
        Some("application/x-font-truetype")
    );
    assert_eq!(mime_for_source(".png"), None);
}

#[test]
fn dispatch_rejects_unsupported_attribute_but_skips_reserved() {
    let files = HashMap::from([("a.png".to_string(), png_2x2())]);
    let req = EmbedRequest::from_attributes(
        "pkg.Img",
        vec![
            ("source".into(), "a.png".into()),
            ("_file".into(), "Main.as".into()),
            ("original".into(), "a.png".into()),
            ("bogus".into(), "1".into()),
        ],
    );
    let err = run(&req, &files, false).unwrap_err();
    assert_eq!(
        err.to_string(),
        "transcoding parameter 'bogus' is not supported by 'flex2.compiler.media.LosslessImageTranscoder'"
    );
    let req = EmbedRequest::from_attributes(
        "pkg.Img",
        vec![
            ("source".into(), "a.png".into()),
            ("_file".into(), "Main.as".into()),
            ("original".into(), "a.png".into()),
        ],
    );
    let outcome = run(&req, &files, false).expect("png dispatch");
    assert!(matches!(outcome.asset, TranscodedAsset::Lossless(_)));
    assert_eq!(outcome.export_symbol.as_deref(), Some("pkg.Img"));
}

#[test]
fn dispatch_skin_codegen_gate_then_not_found_then_ok() {
    let files = no_files();
    let mut req = EmbedRequest::from_attributes(
        "pkg.Skin",
        vec![("skinClass".into(), "skins.PlainSkin".into())],
    );
    req.generate_code = false;
    let err = run(&req, &files, true).unwrap_err();
    assert!(
        matches!(err, EmbedTranscodeError::EmbedRequiresCodegen { .. }),
        "{err}"
    );
    req.generate_code = true;
    let err = run(&req, &files, false).unwrap_err();
    assert_eq!(
        err.to_string(),
        "class for skin 'skins.PlainSkin' not found"
    );
    let outcome = run(&req, &files, true).expect("skin dispatch");
    assert!(matches!(outcome.asset, TranscodedAsset::Skin { .. }));
}

#[test]
fn dispatch_font_bad_flash_type_and_bad_advanced_aliasing() {
    let files = HashMap::from([("f.ttf".to_string(), sdk_roboto())]);
    let mk = |extra: (&str, &str)| {
        EmbedRequest::from_attributes(
            "pkg.F",
            vec![
                ("source".into(), "f.ttf".into()),
                ("fontName".into(), "Face".into()),
                (extra.0.into(), extra.1.into()),
            ],
        )
    };
    let err = run(&mk(("flashType", "maybe")), &files, false).unwrap_err();
    assert_eq!(err.to_string(), "flashType must be true or false.");
    let err = run(&mk(("advancedAntiAliasing", "maybe")), &files, false).unwrap_err();
    assert_eq!(
        err.to_string(),
        "advancedAntiAliasing must be true or false."
    );
    let req = EmbedRequest::from_attributes(
        "pkg.F",
        vec![
            ("source".into(), "f.ttf".into()),
            ("fontName".into(), "Face".into()),
            ("flashType".into(), "maybe".into()),
            ("advancedAntiAliasing".into(), "true".into()),
        ],
    );
    assert!(run(&req, &files, false).is_ok());
}

#[test]
fn dispatch_font_location_loop_falls_through_to_second() {
    let files = HashMap::from([
        ("bad.ttf".to_string(), vec![0xAAu8; 16]),
        ("good.ttf".to_string(), sdk_roboto()),
    ]);
    let req = EmbedRequest::from_attributes(
        "pkg.F",
        vec![
            ("mimeType".into(), "application/x-font-truetype".into()),
            ("fontName".into(), "Face".into()),
            (
                "sourceList".into(),
                "url('bad.ttf'), url('good.ttf')".into(),
            ),
        ],
    );
    let outcome = run(&req, &files, false).expect("second location wins");
    assert!(matches!(outcome.asset, TranscodedAsset::Font(_)));
    assert_eq!(outcome.logged.len(), 1, "{:?}", outcome.logged);
    assert!(
        outcome.logged[0].starts_with("exception during transcoding:"),
        "{}",
        outcome.logged[0]
    );
    let files = HashMap::from([
        ("bad.ttf".to_string(), vec![0xAAu8; 16]),
        ("good.ttf".to_string(), vec![0xBBu8; 16]),
    ]);
    let err = run(&req, &files, false).unwrap_err();
    assert_eq!(err.to_string(), "unable to build font 'Face'");
}

#[test]
fn dispatch_font_bad_parameters_combinations() {
    let files = HashMap::from([("f.ttf".to_string(), sdk_roboto())]);
    let req = EmbedRequest::from_attributes(
        "pkg.F",
        vec![
            ("source".into(), "f.ttf".into()),
            ("systemFont".into(), "Arial".into()),
            ("fontName".into(), "Face".into()),
        ],
    );
    let err = run(&req, &files, false).unwrap_err();
    assert_eq!(
        err.to_string(),
        "font transcoding requires you to specify 'fontName' and one of 'source', 'systemFont', or 'sourceList'"
    );
    let req = EmbedRequest::from_attributes("pkg.F", vec![("source".into(), "f.ttf".into())]);
    let err = run(&req, &files, false).unwrap_err();
    assert!(matches!(err, EmbedTranscodeError::BadParameters), "{err}");
    let req = EmbedRequest::from_attributes(
        "pkg.F",
        vec![
            ("mimeType".into(), "application/x-font-truetype".into()),
            ("systemFont".into(), "NoSuchFamilyXYZ".into()),
        ],
    );
    let err = run(&req, &files, false).unwrap_err();
    assert_eq!(err.to_string(), "unable to build font 'NoSuchFamilyXYZ'");
}

struct TempDir(PathBuf);
impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "flex-media-embed-dispatch-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        Self(dir)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn embed_meta(args: &[(&str, &str)]) -> EmbedMeta {
    EmbedMeta {
        line: 3,
        col: 1,
        args: args
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        positional: vec![],
    }
}

#[test]
fn check_font_source_list_loop_succeeds_on_second_location() {
    // bad.ttf fails, good.ttf succeeds → no diagnostics.
    let dir = TempDir::new("font-loop");
    std::fs::write(dir.0.join("bad.ttf"), [0xAAu8; 16]).expect("bad font");
    std::fs::write(dir.0.join("good.ttf"), sdk_roboto()).expect("good font");
    let meta = embed_meta(&[
        ("fontName", "Face"),
        ("sourceList", "url('bad.ttf'), url('good.ttf')"),
    ]);
    let diags = check_embed(&dir.0, &meta, &|_| false);
    assert!(diags.is_empty(), "{diags:?}");
    std::fs::write(dir.0.join("good.ttf"), [0xBBu8; 16]).expect("bad font 2");
    let diags = check_embed(&dir.0, &meta, &|_| false);
    let messages: Vec<&str> = diags.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(messages.len(), 4, "{messages:?}");
    assert!(
        messages[0].contains("exception during transcoding:"),
        "{messages:?}"
    );
    assert!(
        messages[1].contains("exception during transcoding:"),
        "{messages:?}"
    );
    assert_eq!(messages[2], "unable to build font 'Face'");
    assert!(
        messages[3].starts_with("Unable to transcode "),
        "{messages:?}"
    );
}

#[test]
fn check_embed_unrecognized_extension_and_no_matching_transcoder() {
    let dir = TempDir::new("routing");
    let meta = embed_meta(&[("source", "a.zzz")]);
    let diags = check_embed(&dir.0, &meta, &|_| false);
    assert_eq!(diags.len(), 2, "{diags:?}");
    assert_eq!(
        diags[0].message,
        "'a.zzz' does not have a recognized extension, and a mimeType was not provided"
    );
    let meta = embed_meta(&[("source", "a.bin"), ("mimeType", "application/x-nope")]);
    let diags = check_embed(&dir.0, &meta, &|_| false);
    assert_eq!(diags.len(), 2, "{diags:?}");
    assert_eq!(
        diags[0].message,
        "no transcoder registered for mimeType 'application/x-nope'"
    );
}

#[test]
fn fxg_symbol_class_and_resolver() {
    let dir = TempDir::new("fxg-resolver");
    std::fs::write(dir.0.join("a.png"), png_2x2()).expect("png");
    let resolver = FlexResourceResolver::new(&dir.0);
    assert!(resolver.resolve("a.png").is_some());
    assert!(resolver.resolve("file:a.png").is_some());
    assert!(resolver.resolve("missing.png").is_none());
    assert!(resolver.open_stream("a.png").is_some());

    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"80\">\
        <BitmapImage source=\"@Embed('a.png')\" x=\"0\" y=\"0\" width=\"20\" height=\"20\"/>\
        <RichText><content><p><span>hi</span></p></content></RichText></Graphic>";
    let symbol =
        transcode_fxg_symbol_class(view.as_bytes(), 1, "fxg.views", "Main", Some(&resolver))
            .expect("symbol class");
    assert_eq!(symbol.qualified_class_name(), "fxg.views.Main");
    let source = symbol.generated_source.as_ref().expect("root source");
    assert!(
        source.contains("public class Main extends SpriteVisualElement"),
        "{source}"
    );
    assert!(source.contains("viewWidth = 100;"), "{source}");
    assert!(source.contains("viewHeight = 80;"), "{source}");
    let build = symbol.symbol.as_ref().expect("sprite build");
    assert_eq!(build.main.bitmaps.len(), 1, "resolver supplied the bitmap");
    assert_eq!(symbol.additional_symbol_classes.len(), 1);
    assert!(
        symbol.additional_symbol_classes[0]
            .generated_source
            .as_deref()
            .is_some_and(|s| s.contains("public class")),
        "{symbol:?}"
    );
    let symbol = transcode_fxg_symbol_class(view.as_bytes(), 1, "fxg.views", "Main", None)
        .expect("symbol class without resolver");
    assert_eq!(symbol.symbol.as_ref().expect("build").main.bitmaps.len(), 0);
}

#[test]
fn dispatch_svg_text_is_gated_not_dropped() {
    let text = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\">\
        <text x=\"1\" y=\"8\" font-size=\"6\" fill=\"black\">Hi</text></svg>";
    let files = HashMap::from([("v.svg".to_string(), text.as_bytes().to_vec())]);
    let req = EmbedRequest::from_attributes("pkg.S", vec![("source".into(), "v.svg".into())]);
    let outcome = run(&req, &files, false).expect("svg dispatch");
    let TranscodedAsset::Svg(sprite) = outcome.asset else {
        panic!("expected Svg asset");
    };
    assert!(
        sprite.gates.iter().any(|g| g.element == "text"),
        "{:?}",
        sprite.gates
    );
}

#[test]
fn svg_emit_with_empty_fonts_gates_dropped_text() {
    let text = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\">\
        <text x=\"1\" y=\"8\" font-size=\"6\" fill=\"black\">Hi</text></svg>";
    let build = flex_media::svg_to_swf_with_fonts(text.as_bytes(), 1, 1, &[], false).expect("emit");
    assert!(
        build.gates.iter().any(|g| g.element == "text"),
        "dropped text must gate: {:?}",
        build.gates
    );
}
