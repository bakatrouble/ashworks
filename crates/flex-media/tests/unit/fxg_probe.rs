//! Java-derived FXG DOM/SAX validation semantics (fxg-dom + sax-logger
//! probe adaptation).
//!
//! Java references (`modules/fxgutils/src/java/com/adobe/...`):
//! - `internal/fxg/dom/AbstractFXGNode.setAttribute`: an unknown
//!   attribute throws unless the document version is greater than the
//!   compiler version, in which case it logs and returns (warn arm).
//! - `internal/fxg/sax/FXGSAXParser` / `AbstractFXGVersionHandler`:
//!   the handler selected by the document `version` decides the
//!   element vocabulary (`FXG_v1_0_Handler` has no `BitmapImage` /
//!   `RichText`; `FXG_v2_0_Handler` does), `Private` subtrees are
//!   skipped, and a newer-than-compiler document warns on unknown
//!   elements/attributes instead of failing. Malformed or empty
//!   input surfaces as a parse error.
//! - `internal/fxg/dom/fills/BitmapFillNode`: v1 documents carry
//!   `repeat` (default `true`), v2 documents carry `fillMode`
//!   (`scale`/`clip`/`repeat`, default `scale`).
//! - `internal/fxg/dom/filters/{BevelFilterNode,GradientGlowFilterNode}`:
//!   `highlightAlpha`/`shadowAlpha`/`quality`/`knockout`/`strength`
//!   (bevel) and `inner`/`knockout` (gradient glow) are accepted.
//! - `FXGVersion`: NaN or `< 1.0` construction throws; a document
//!   version greater than the compiler's warns and continues.
//!
//! The Rust equivalents are `validate_fxg` (vocabulary + drift
//! warnings) and the bitmap-fill lowering in `fxg_to_swf_with_images`.
//! No Rust counterpart exists for the DOM node classes themselves,
//! `FXGVersion` as a value type, the `>15` gradient-entry truncation
//! (`GradientGlowFilterNode` logs and drops the 16th entry), the
//! `DefinitionNode` second-group/reserved-name throws, or
//! `FlexLoggerAdapter` level routing — recorded in
//! `docs/workflow/probe-adaptation.md`.

use flex_media::fxg::{FlexResourceResolver, fxg_to_swf_with_images, transcode_fxg, validate_fxg};

const NS: &str = "http://ns.adobe.com/fxg/2008";

fn doc(version: &str, body: &str) -> String {
    format!(
        "<Graphic xmlns=\"{NS}\" version=\"{version}\" viewWidth=\"100\" viewHeight=\"100\">{body}</Graphic>"
    )
}

#[test]
fn unknown_attribute_errors_unless_version_is_newer() {
    let body = "<Rect x=\"1\" y=\"2\" width=\"3\" height=\"4\" bogus=\"x\"/>";
    // AbstractFXGNode.setAttribute non-greater arm: throw.
    let err = validate_fxg(doc("2.0", body).as_bytes()).expect_err("bogus attr must fail");
    assert_eq!(
        err.message, "Attribute 'bogus' not supported by node 'Rect'.",
        "got: {}",
        err.message
    );
    // Greater-version arm (2.1 > compiler 2.0): log + return, i.e. a
    // warning and a successful validation.
    let ok = validate_fxg(doc("2.1", body).as_bytes()).expect("newer doc warns");
    assert_eq!(ok.version, "2.1");
    assert!(
        ok.warnings
            .iter()
            .any(|w| w.message == "Unknown attribute 'bogus' for node 'Rect'."),
        "warnings: {:?}",
        ok.warnings
    );
}

#[test]
fn unknown_element_errors_unless_version_is_newer() {
    let body = "<Widget/>";
    let err = validate_fxg(doc("2.0", body).as_bytes()).expect_err("unknown element must fail");
    assert_eq!(
        err.message, "Element name 'Widget' is unknown in FXG Version '2.0'.",
        "got: {}",
        err.message
    );
    // Major 3 > compiler major 2: warned and skipped, doc validates.
    let ok = validate_fxg(doc("3.0", body).as_bytes()).expect("newer major warns");
    assert!(ok.warnings.iter().any(|w| {
        w.message
            == "Major version of this FXG file is greater than major version supported by this compiler."
    }));
    assert!(
        ok.warnings
            .iter()
            .any(|w| w.message == "Unknown element 'Widget' in FXG version '3.0'.")
    );
}

#[test]
fn version_selects_element_vocabulary() {
    // FXG_v1_0_Handler has no BitmapImage/RichText; v2 does.
    let v1_image = doc("1.0", "<BitmapImage source=\"a.png\"/>");
    let err = validate_fxg(v1_image.as_bytes()).expect_err("BitmapImage is v2-only");
    assert!(
        err.message.contains("'BitmapImage' is unknown"),
        "got: {}",
        err.message
    );
    let v2_image = doc("2.0", "<BitmapImage source=\"a.png\"/>");
    validate_fxg(v2_image.as_bytes()).expect("BitmapImage valid in v2");
    let v1_rich = doc("1.0", "<RichText><p>hi</p></RichText>");
    let err = validate_fxg(v1_rich.as_bytes()).expect_err("RichText is v2-only");
    assert!(
        err.message.contains("'RichText' is unknown"),
        "got: {}",
        err.message
    );
    let v2_rich = doc("2.0", "<RichText><p>hi</p></RichText>");
    validate_fxg(v2_rich.as_bytes()).expect("RichText valid in v2");
}

#[test]
fn private_subtrees_are_skipped() {
    // AbstractFXGVersionHandler skipped elements (Private): contents
    // are never validated, even with bogus elements/attributes. The
    // Private must be the last Graphic child (`validatePrivateElement`
    // — see `fxg_private` tests), so the Rect comes first.
    let body =
        "<Rect width=\"5\" height=\"5\"/><Private><Bogus anything=\"1\"><Deep/></Bogus></Private>";
    let ok = validate_fxg(doc("2.0", body).as_bytes()).expect("Private skipped");
    assert!(ok.warnings.is_empty(), "warnings: {:?}", ok.warnings);
}

fn png_2x2() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
    let mut out = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode png");
    out
}

#[test]
fn malformed_empty_and_versionless_documents_error() {
    // FXGSAXParser SAX exception arms: malformed and empty input.
    // (A merely unclosed document is a recorded gap: the Rust
    // validator accepts EOF with open elements — see
    // docs/workflow/probe-adaptation.md.)
    let malformed = validate_fxg(
        format!(
            "<Graphic xmlns=\"{NS}\" version=\"2.0\"><Rect width=\"1\" height=\"1\"></Graphic>"
        )
        .as_bytes(),
    );
    assert!(malformed.is_err(), "mismatched tags must fail");
    let empty = validate_fxg(b"").expect_err("empty input must fail");
    assert_eq!(empty.message, "empty FXG document");
    // GraphicNode.setAttribute("version", ...) is required.
    let versionless = format!("<Graphic xmlns=\"{NS}\"></Graphic>");
    let err = validate_fxg(versionless.as_bytes()).expect_err("version required");
    assert_eq!(err.message, "Missing version attribute in <Graphic>.");
    // Wrong root element is rejected before version handling.
    let wrong_root = format!("<NotGraphic xmlns=\"{NS}\" version=\"2.0\"/>");
    let err = validate_fxg(wrong_root.as_bytes()).expect_err("root must be Graphic");
    assert_eq!(
        err.message,
        "<Graphic> must be the root node of an FXG document."
    );
}

#[test]
fn filter_attributes_are_accepted() {
    // BevelFilterNode / GradientGlowFilterNode attribute arms.
    let body = concat!(
        "<Rect width=\"10\" height=\"10\"><filters>",
        "<BevelFilter blurX=\"2\" highlightAlpha=\"0.5\" shadowAlpha=\"0.25\" ",
        "highlightColor=\"#ffffff\" type=\"outer\" quality=\"2\" knockout=\"true\" strength=\"1.5\"/>",
        "<GradientGlowFilter angle=\"30\" inner=\"true\" knockout=\"false\"/>",
        "</filters></Rect>"
    );
    validate_fxg(doc("2.0", body).as_bytes()).expect("filter attrs valid");
    // A bogus filter attribute still fails on a current-version doc.
    let bogus =
        "<Rect width=\"10\" height=\"10\"><filters><BevelFilter bogus=\"1\"/></filters></Rect>";
    let err = validate_fxg(doc("2.0", bogus).as_bytes()).expect_err("bogus filter attr");
    assert_eq!(
        err.message,
        "Attribute 'bogus' not supported by node 'BevelFilter'."
    );
}

#[test]
fn definition_references_resolve_through_library() {
    // DefinitionNode registration: a Library/Definition name becomes
    // a usable element; an unregistered name is unknown.
    let body = concat!(
        "<Library><Definition name=\"MyDef\"><Group>",
        "<Rect width=\"5\" height=\"5\"/></Group></Definition></Library>",
        "<MyDef/>"
    );
    validate_fxg(doc("2.0", body).as_bytes()).expect("definition ref resolves");
    let sprite = transcode_fxg(doc("2.0", body).as_bytes()).expect("transcode");
    assert_eq!(sprite.definitions, vec!["MyDef".to_string()]);
    let missing = doc("2.0", "<NoSuchDef/>");
    let err = validate_fxg(missing.as_bytes()).expect_err("unregistered ref");
    assert!(
        err.message.contains("'NoSuchDef' is unknown"),
        "got: {}",
        err.message
    );
}

#[test]
fn file_resolver_joins_relative_and_passes_absolute() {
    // FileResolver.resolve/openStream arms (fxg-dom probe): a
    // relative path resolves under the root, an absolute path passes
    // through, and openStream reads the file. The Rust
    // FlexResourceResolver is existence-gated (`None` when the file
    // is missing, where Java's resolve still returns a path and
    // openStream throws) — the found-file arms agree.
    let dir = std::env::temp_dir().join(format!("fxg-resolver-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let file = dir.join("probe-res.fxg");
    std::fs::write(&file, b"x").expect("stage file");
    let resolver = FlexResourceResolver::new(&dir);
    let expected = file.to_string_lossy().into_owned();
    assert_eq!(
        resolver.resolve("probe-res.fxg").as_deref(),
        Some(expected.as_str())
    );
    assert_eq!(
        resolver.resolve(&expected).as_deref(),
        Some(expected.as_str())
    );
    assert_eq!(
        resolver.open_stream("probe-res.fxg").as_deref(),
        Some(b"x".as_slice())
    );
    assert_eq!(resolver.open_stream("missing.fxg"), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bitmap_fill_v1_repeat_defaults_to_tiling() {
    // BitmapFillNode v1 arm: `repeat` defaults true; `repeat="false"`
    // disables tiling (ResizeMode/repeat semantics).
    let images = [("a.png".to_string(), png_2x2())];
    let plain = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"1.0\"><Rect width=\"30\" height=\"30\"><fill><BitmapFill source=\"@Embed('a.png')\"/></fill></Rect></Graphic>";
    let swf = fxg_to_swf_with_images(plain.as_bytes(), 1, &images).expect("v1 bitmap fill");
    assert_eq!(swf.main.shapes.len(), 1);
    let fill = swf.main.shapes[0]
        .styles
        .fill_styles
        .first()
        .expect("one fill");
    assert!(
        matches!(
            fill,
            swf::FillStyle::Bitmap {
                is_repeating: true,
                ..
            }
        ),
        "v1 default repeat=true, got {fill:?}"
    );
    let no_repeat = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"1.0\"><Rect width=\"30\" height=\"30\"><fill><BitmapFill source=\"@Embed('a.png')\" repeat=\"false\"/></fill></Rect></Graphic>";
    let swf = fxg_to_swf_with_images(no_repeat.as_bytes(), 1, &images).expect("v1 no-repeat");
    // `repeat="false"` takes the clip path, so the bitmap fill rides
    // the image shape behind the clip shape.
    let fill = swf
        .main
        .shapes
        .iter()
        .flat_map(|s| &s.styles.fill_styles)
        .find(|f| matches!(f, swf::FillStyle::Bitmap { .. }))
        .expect("one bitmap fill");
    assert!(
        matches!(
            fill,
            swf::FillStyle::Bitmap {
                is_repeating: false,
                ..
            }
        ),
        "repeat=false disables tiling, got {fill:?}"
    );
    // The transcode census still sees the leaf shape (the bitmap
    // raster itself gates at emit time without the embed pipeline).
    let sprite = transcode_fxg(plain.as_bytes()).expect("transcode v1");
    assert_eq!(
        sprite
            .shapes
            .iter()
            .filter(|s| s.mapping == flex_media::fxg::FxgMapping::Shape)
            .count(),
        1
    );
}
