//! Java-derived FXG DOM/util + compiler-misc semantics (longtail
//! probe adaptation for `fxg-dom-probe`, `fxg-util-probe`,
//! `compiler-misc-probe`, and the `ImageUtil` arm of `util-probe`).
//!
//! Java references (`modules/fxgutils/src/java/com/adobe/...`,
//! `modules/compiler/src/java/flex2/compiler/media/...`):
//! - `internal/fxg/dom/strokes/{Linear,Radial}GradientStrokeNode`,
//!   `dom/fills/{Linear,Radial}GradientFillNode`, inherited
//!   `AbstractStrokeNode` attrs (`scaleMode` none/horizontal/
//!   vertical, `caps`, `joints`, `weight`, `pixelHinting`,
//!   `miterLimit`, `id`): `setAttribute` accepts exactly these
//!   names; `focalPointRatio` exists only on the radial nodes
//!   (ranged `DOMParserHelper.parseDouble`, -1..1).
//! - `FXG2SWF` gradient emission: `spreadMethod`
//!   pad/reflect/repeat and `interpolationMethod` rgb/linearRGB
//!   land on the SWF gradient record; radial always emits the
//!   focal-gradient fill type.
//! - `dom/filters/DropShadowFilterNode` and
//!   `dom/transforms/ColorTransformNode`: their attribute sets
//!   (`alpha/angle/blurX/blurY/color/distance/hideObject/inner/
//!   knockout/quality/strength`, and the multiplier/offset set).
//! - `dom/CDATANode`: CDATA text is ordinary text content
//!   (the DOM probe's `addTextProperty` arm); the Rust text tree
//!   pushes `Event::CData` verbatim (`fxg/text.rs`).
//! - `flash.fonts.FontManager.throwFontNotFound`
//!   (`swfutils/.../FontManager.java:291-319`): style 0/1/2/3
//!   renders plain/bold/italic/bold+italic wording, with a
//!   location arm (`was not found at:`) and a family arm.
//! - `media/SVGTranscoder.isSupportedAttribute:68-71` accepts
//!   exactly the four `scaleGrid*` constants
//!   (`AbstractTranscoder.java:59-62`); the probe's literal
//!   `"scale9Top"` is therefore false.
//! - `flash.graphics.images.ImageUtil.getImage/
//!   getPixelGrabber`: decode bytes and grab pixels; the Rust
//!   surface is `transcode_png` (dims + premultiplied ARGB).
//!
//! Already covered and not re-tested here: FXG version-handler
//! vocabulary selection and unknown-attr/element warnings
//! (`fxg_probe.rs`), filters gated at transcode, the
//! `SystemLogger`/`FXGLocalizationUtil`/mobile-handler registry
//! surface (no Rust equivalents — probe-adaptation.md), SVG gzip
//! sniffing (`svg.rs::svgz_gzip_input_parses`), and
//! `parse_unicode_ranges` grammar (`font.rs`).

use flex_media::fxg::{fxg_text_wrappers_with_seed, fxg_to_swf, validate_fxg};
use flex_media::{EmbedMeta, TranscoderKind, check_embed, transcode_png};

const NS: &str = "http://ns.adobe.com/fxg/2008";

fn doc(body: &str) -> String {
    format!(
        "<Graphic xmlns=\"{NS}\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\">{body}</Graphic>"
    )
}

#[test]
fn gradient_stroke_and_fill_attributes_validate() {
    // Probe gradientAttrs arm over both stroke nodes and the
    // radial fill: x/y/rotation/scaleX/scaleY/spreadMethod/
    // interpolationMethod (+ focalPointRatio on radial only),
    // plus the inherited stroke set.
    let stroke_attrs = "scaleMode=\"none\" caps=\"round\" joints=\"round\" weight=\"2\" \
                        pixelHinting=\"true\" miterLimit=\"3\" id=\"s1\"";
    let grad = "x=\"1\" y=\"2\" rotation=\"45\" scaleX=\"1\" spreadMethod=\"reflect\" \
                interpolationMethod=\"linearRGB\"";
    let radial_stroke = format!(
        "<Rect width=\"10\" height=\"10\"><stroke><RadialGradientStroke {grad} scaleY=\"1\" \
         focalPointRatio=\"0.5\" {stroke_attrs}>\
         <GradientEntry color=\"#FF0000\" ratio=\"0\"/></RadialGradientStroke></stroke></Rect>"
    );
    validate_fxg(doc(&radial_stroke).as_bytes()).expect("radial gradient stroke attrs");
    let linear_stroke = format!(
        "<Rect width=\"10\" height=\"10\"><stroke><LinearGradientStroke {grad} {stroke_attrs}>\
         <GradientEntry color=\"#FF0000\" ratio=\"0\"/></LinearGradientStroke></stroke></Rect>"
    );
    validate_fxg(doc(&linear_stroke).as_bytes()).expect("linear gradient stroke attrs");
    // focalPointRatio is radial-only: on a linear gradient the
    // Java setAttribute chain has no such arm and throws.
    let bad_linear = format!(
        "<Rect width=\"10\" height=\"10\"><fill><LinearGradient {grad} focalPointRatio=\"0.5\">\
         <GradientEntry color=\"#FF0000\" ratio=\"0\"/></LinearGradient></fill></Rect>"
    );
    let err = validate_fxg(doc(&bad_linear).as_bytes()).expect_err("linear focal must fail");
    assert!(
        err.message
            .contains("'focalPointRatio' not supported by node 'LinearGradient'"),
        "got: {}",
        err.message
    );
    // scaleY is likewise absent from the linear gradient set
    // (LINEAR_GRADIENT_ATTRS has scaleX only).
    let bad_scaley = format!(
        "<Rect width=\"10\" height=\"10\"><fill><LinearGradient {grad} scaleY=\"1\">\
         <GradientEntry color=\"#FF0000\" ratio=\"0\"/></LinearGradient></fill></Rect>"
    );
    assert!(validate_fxg(doc(&bad_scaley).as_bytes()).is_err());
}

#[test]
fn gradient_spread_interpolation_and_focal_reach_styles() {
    // spreadMethod/interpolationMethod/focalPointRatio land on
    // the emitted SWF gradient records (defaults Pad/Rgb/0).
    let view = concat!(
        "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\">",
        "<Rect width=\"100\" height=\"20\"><fill>",
        "<LinearGradient spreadMethod=\"reflect\" interpolationMethod=\"linearRGB\">",
        "<GradientEntry color=\"#FF0000\" ratio=\"0\"/><GradientEntry color=\"#0000FF\" ratio=\"1\"/>",
        "</LinearGradient></fill>",
        "<stroke><RadialGradientStroke spreadMethod=\"repeat\" focalPointRatio=\"0.5\">",
        "<GradientEntry color=\"#00FF00\" ratio=\"0\"/></RadialGradientStroke></stroke>",
        "</Rect></Graphic>"
    );
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("gradient view");
    let shape = &swf.main.shapes[0];
    let swf::FillStyle::LinearGradient(g) = &shape.styles.fill_styles[0] else {
        panic!(
            "linear gradient fill expected, got {:?}",
            shape.styles.fill_styles[0]
        );
    };
    assert_eq!(g.spread, swf::GradientSpread::Reflect);
    assert_eq!(g.interpolation, swf::GradientInterpolation::LinearRgb);
    let fill = shape.styles.line_styles[0].fill_style();
    let swf::FillStyle::FocalGradient {
        gradient,
        focal_point,
    } = fill
    else {
        panic!("focal gradient stroke fill expected, got {fill:?}");
    };
    assert_eq!(gradient.spread, swf::GradientSpread::Repeat);
    assert_eq!(
        gradient.interpolation,
        swf::GradientInterpolation::Rgb,
        "default interp"
    );
    assert_eq!(*focal_point, swf::Fixed8::from_f32(0.5));
    // Defaults: no attrs -> Pad / Rgb.
    let plain = concat!(
        "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\">",
        "<Rect width=\"10\" height=\"10\"><fill><LinearGradient>",
        "<GradientEntry color=\"#FF0000\" ratio=\"0\"/></LinearGradient></fill></Rect></Graphic>"
    );
    let swf = fxg_to_swf(plain.as_bytes(), 1).expect("plain gradient");
    let swf::FillStyle::LinearGradient(g) = &swf.main.shapes[0].styles.fill_styles[0] else {
        panic!("linear gradient expected");
    };
    assert_eq!(g.spread, swf::GradientSpread::Pad);
    assert_eq!(g.interpolation, swf::GradientInterpolation::Rgb);
}

#[test]
fn stroke_scale_mode_caps_and_joints_variants() {
    // AbstractStrokeNode arms not asserted by fxg_emit's combined
    // miter test: scaleMode none/horizontal/vertical flag
    // mapping, caps round (default) / none, joints round
    // (default) / bevel, and the miter-limit default.
    fn line_style(attrs: &str) -> swf::LineStyle {
        let view = format!(
            "<Graphic xmlns=\"{NS}\" version=\"2.0\"><Rect width=\"10\" height=\"10\">\
             <stroke><SolidColorStroke color=\"#000000\" {attrs}/></stroke></Rect></Graphic>"
        );
        let swf = fxg_to_swf(view.as_bytes(), 1).expect("stroke view");
        swf.main.shapes[0].styles.line_styles[0].clone()
    }
    let none = line_style("scaleMode=\"none\"");
    assert!(
        !none.allow_scale_x() && !none.allow_scale_y(),
        "none: no scaling either axis"
    );
    let horiz = line_style("scaleMode=\"horizontal\"");
    assert!(
        !horiz.allow_scale_x() && horiz.allow_scale_y(),
        "horizontal: no x scaling"
    );
    let vert = line_style("scaleMode=\"vertical\"");
    assert!(
        vert.allow_scale_x() && !vert.allow_scale_y(),
        "vertical: no y scaling"
    );
    let normal = line_style("");
    assert!(
        normal.allow_scale_x() && normal.allow_scale_y(),
        "default scales both axes"
    );
    assert_eq!(
        normal.start_cap(),
        swf::LineCapStyle::Round,
        "default caps round"
    );
    assert_eq!(
        line_style("caps=\"none\"").start_cap(),
        swf::LineCapStyle::None
    );
    assert_eq!(
        line_style("caps=\"square\"").end_cap(),
        swf::LineCapStyle::Square
    );
    assert_eq!(
        line_style("joints=\"round\"").join_style(),
        swf::LineJoinStyle::Round,
        "default joints round"
    );
    assert_eq!(
        line_style("joints=\"bevel\"").join_style(),
        swf::LineJoinStyle::Bevel
    );
    assert_eq!(
        line_style("joints=\"miter\"").join_style(),
        swf::LineJoinStyle::Miter(swf::Fixed8::from_f32(3.0)),
        "miterLimit defaults to 3 (createGenericLineStyle)"
    );
    assert!(!line_style("pixelHinting=\"false\"").is_pixel_hinted());
    assert_eq!(
        line_style("weight=\"3\"").width().get(),
        60,
        "weight 3 -> 60 twips"
    );
}

#[test]
fn drop_shadow_and_color_transform_attributes_validate() {
    // DropShadowFilterNode + ColorTransformNode probe arms.
    let body = concat!(
        "<Rect width=\"10\" height=\"10\"><filters>",
        "<DropShadowFilter alpha=\"0.5\" angle=\"45\" blurX=\"2\" blurY=\"2\" ",
        "color=\"#ff0000\" distance=\"3\" hideObject=\"true\" inner=\"true\" ",
        "knockout=\"false\" quality=\"2\" strength=\"1\"/>",
        "</filters><transform><ColorTransform redMultiplier=\"1\" alphaOffset=\"0\"/></transform></Rect>"
    );
    validate_fxg(doc(body).as_bytes()).expect("drop shadow + color transform attrs");
    let bogus = "<Rect width=\"10\" height=\"10\"><filters><DropShadowFilter bogus=\"1\"/></filters></Rect>";
    let err = validate_fxg(doc(bogus).as_bytes()).expect_err("bogus drop shadow attr");
    assert_eq!(
        err.message,
        "Attribute 'bogus' not supported by node 'DropShadowFilter'."
    );
}

#[test]
fn cdata_text_reaches_rich_text_wrapper() {
    // CDATANode text surface: CDATA content is text, kept
    // verbatim by the text tree (no entity escaping applied).
    let view = concat!(
        "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\">",
        "<RichText><content><p><![CDATA[a < b & c]]></p></content></RichText></Graphic>"
    );
    let wrappers = fxg_text_wrappers_with_seed(view.as_bytes(), "pkg", "View", 42);
    assert_eq!(wrappers.len(), 1, "one text wrapper: {wrappers:?}");
    assert!(
        wrappers[0].source.contains("a < b & c"),
        "CDATA text preserved verbatim: {}",
        wrappers[0].source
    );
    // Plain (non-CDATA) paragraph text reaches the same wrapper.
    // (Escaped entities `&lt;`/`&amp;` in text are stripped by
    // the Rust text tree instead of decoded — a recorded gap in
    // probe-adaptation.md, so no assertion is made for them.)
    let plain = concat!(
        "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\">",
        "<RichText><content><p>hello cdata</p></content></RichText></Graphic>"
    );
    let wrappers = fxg_text_wrappers_with_seed(plain.as_bytes(), "pkg", "View", 42);
    assert_eq!(wrappers.len(), 1);
    assert!(
        wrappers[0].source.contains("hello cdata"),
        "{}",
        wrappers[0].source
    );
}

#[test]
fn font_not_found_style_messages_match_java_styles() {
    // FontManager.throwFontNotFound style arms (0 plain, 1 bold,
    // 2 italic, 3 bold+italic) as logged by the embed check loop.
    let dir =
        std::env::temp_dir().join(format!("flex-media-longtail-fonts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let cases: [(&[(&str, &str)], &str); 4] = [
        (&[], "with plain weight and style"),
        (&[("fontWeight", "bold")], "with bold weight"),
        (&[("fontStyle", "italic")], "with italic style"),
        (
            &[("fontWeight", "bold"), ("fontStyle", "italic")],
            "with bold weight and italic style",
        ),
    ];
    for (extra, want) in cases {
        let mut args: Vec<(&str, &str)> =
            vec![("fontName", "Face"), ("systemFont", "NoSuchFamilyXYZ")];
        args.extend_from_slice(extra);
        let meta = EmbedMeta {
            line: 3,
            col: 1,
            args: args
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
            positional: vec![],
        };
        let diags = check_embed(&dir, &meta, &|_| false);
        let messages: Vec<&str> = diags.iter().map(|d| d.message.as_str()).collect();
        assert!(
            messages.iter().any(|m| m.contains(&format!(
                "Font for alias 'Face' {want} was not found by family name 'NoSuchFamilyXYZ'"
            ))),
            "want {want:?} in {messages:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn svg_supported_attributes_are_the_scale_grid_names() {
    // SVGTranscoder.isSupportedAttribute: exactly the four
    // AbstractTranscoder SCALE9* constants, whose values are the
    // scaleGrid* spellings — "scale9Top" (the probe's literal)
    // is not supported.
    let attrs = TranscoderKind::Svg.supported_attributes("image/svg+xml");
    assert_eq!(
        attrs,
        &[
            "scaleGridTop",
            "scaleGridLeft",
            "scaleGridBottom",
            "scaleGridRight"
        ]
    );
    assert!(!attrs.contains(&"scale9Top"));
    assert!(!attrs.contains(&"symbol"));
    let jpeg = TranscoderKind::Jpeg.supported_attributes("image/jpeg");
    assert!(
        jpeg.contains(&"scaleGridTop") && jpeg.contains(&"smoothing"),
        "{jpeg:?}"
    );
    assert!(
        TranscoderKind::Mp3Sound
            .supported_attributes("audio/mpeg")
            .is_empty()
    );
}

#[test]
fn png_probe_bytes_decode_to_pixels_and_invalid_bytes_error() {
    // ImageUtil.getImage/getPixelGrabber arm: the probe's 1x1
    // PNG (one pixel, RGBA 255,0,0,127) decodes to premultiplied
    // ARGB [127, 127, 0, 0] by the Java builder's integer math
    // ((255 * 127) / 255 = 127); the probe's invalid [1, 2, 3]
    // bytes are an error, not an image.
    const PNG_1X1: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0xFC,
        0xCF, 0xC0, 0x50, 0x0F, 0x00, 0x04, 0x85, 0x01, 0x80, 0x84, 0xA9, 0x8C, 0x21, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let asset = transcode_png(PNG_1X1).expect("1x1 png decodes");
    assert_eq!((asset.width, asset.height), (1, 1));
    assert_eq!(asset.argb, vec![127, 127, 0, 0], "premultiplied ARGB pixel");
    assert!(
        transcode_png(&[1, 2, 3]).is_err(),
        "invalid bytes must error"
    );
    assert!(transcode_png(b"").is_err());
}
