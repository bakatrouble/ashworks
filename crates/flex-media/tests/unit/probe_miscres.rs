//! Java probe adaptation for `mr-media-probe`: `PBJTranscoder`
//! supports no embed attributes (`PBJTranscoder.java:73-76`,
//! `isSupportedAttribute` always false) and
//! `LosslessImageTranscoder` maps a non-numeric or out-of-range
//! `quality` under `compression="true"` to `InvalidQuality`
//! (`LosslessImageTranscoder.java:98-121`).
//!
//! Already covered elsewhere and not repeated: the XML/data
//! unsupported-attribute and unresolvable-source arms
//! (`probe_sweep`), the numeric `quality` range at the image layer
//! (`image::jpeg3_branch_reencodes_and_splits_alpha`), and
//! `QualityRequiresCompression` at the image layer. The probe's
//! stream-close arms (`JPEGImage.dispose`, the `JPEGTranscoder`
//! finally-`Throwable` catch, close-throwing XML/data sources)
//! have no Rust surface — Java streams have a `close()` the port's
//! byte-slice inputs never perform; recorded in
//! `docs/workflow/probe-adaptation.md`.

use flex_media::EmbedContext;
use flex_media::transcoder::TranscoderKind;
use flex_media::{EmbedRequest, EmbedTranscodeError, transcode_embed};
use std::collections::HashMap;

fn run(
    req: &EmbedRequest,
    files: &HashMap<String, Vec<u8>>,
) -> Result<flex_media::DispatchOutcome, EmbedTranscodeError> {
    let resolve = |path: &str| files.get(path).cloned();
    let find = |_: &str| false;
    let context = EmbedContext {
        resolve: &resolve,
        find_skin_source: &find,
        fxg_resolver: None,
    };
    transcode_embed(req, &context)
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

#[test]
fn pbj_supported_attributes_is_empty() {
    // `PBJTranscoder.isSupportedAttribute` returns false for every
    // attribute (`PBJTranscoder.java:73-76`); the probe calls it
    // with "source". At the dispatch layer that is the empty
    // supported set: any non-reserved attribute is rejected naming
    // the Java transcoder class (`AbstractTranscoder.java:101-112`).
    assert!(
        TranscoderKind::Pbj
            .supported_attributes("application/x-pbj")
            .is_empty()
    );
    assert_eq!(
        TranscoderKind::Pbj.java_class_name("application/x-pbj"),
        "flex2.compiler.media.PBJTranscoder"
    );
    let req = EmbedRequest::from_attributes(
        "com.foo.Shader",
        vec![
            ("source".into(), "shader.pbj".into()),
            ("mimeType".into(), "application/x-pbj".into()),
            ("bogus".into(), "1".into()),
        ],
    );
    let err = run(&req, &HashMap::new()).unwrap_err();
    assert_eq!(
        err.to_string(),
        "transcoding parameter 'bogus' is not supported by 'flex2.compiler.media.PBJTranscoder'"
    );
}

#[test]
fn lossless_quality_abc_and_out_of_range_are_invalid_quality() {
    // `LosslessImageTranscoder.getImage` with `compression=true`:
    // `Double.parseDouble(quality)` failing (`NumberFormatException`
    // catch) or the value falling outside 0..=100 both throw
    // `InvalidQuality` (`LosslessImageTranscoder.java:98-121`); the
    // probe drives the `"abc"` arm. The bundle text is
    // `Quality must be a double between 0 and 100.`
    // (`LosslessImageTranscoder.InvalidQuality`).
    let files = HashMap::from([("x.png".to_string(), png_2x2())]);
    let mk = |quality: &str| {
        EmbedRequest::from_attributes(
            "com.foo.Img",
            vec![
                ("source".into(), "x.png".into()),
                ("mimeType".into(), "image/png".into()),
                ("compression".into(), "true".into()),
                ("quality".into(), quality.to_string()),
            ],
        )
    };
    for quality in ["abc", "101", "-1"] {
        let err = run(&mk(quality), &files).unwrap_err();
        assert_eq!(
            err,
            EmbedTranscodeError::InvalidQuality,
            "quality={quality}"
        );
        assert_eq!(
            err.to_string(),
            "Quality must be a double between 0 and 100.",
            "quality={quality}"
        );
    }
}
