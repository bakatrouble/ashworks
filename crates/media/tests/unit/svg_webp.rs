//! Unit tests for SVG WebP image handling (`ash_media::svg` +
//! embed-check diagnostics).
//!
//! Java rule (probed exit 2 against the reference SDK): Batik's
//! image bridge dies with a helpful NPE — `imgDocument is null` —
//! because the JDK ImageIO path had no WebP decoder
//! (`Cannot invoke "…SVGOMDocument.getCSSEngine()" because
//! "imgDocument" is null`). The emission paths raise that error;
//! classification records its gate; embed-check surfaces the fault
//! at the image's document position.
use ash_media::svg::*;
use ash_media::{EmbedMeta, check_embed};
use std::path::PathBuf;

/// 4×4 red lossless WebP (68 bytes).
const RED_WEBP: [u8; 68] = [
    82, 73, 70, 70, 60, 0, 0, 0, 87, 69, 66, 80, 86, 80, 56, 32, 48, 0, 0, 0, 208, 1, 0, 157, 1,
    42, 4, 0, 4, 0, 1, 64, 38, 37, 160, 2, 116, 186, 1, 248, 0, 3, 176, 0, 254, 242, 235, 127, 252,
    216, 21, 205, 115, 239, 247, 255, 210, 224, 253, 46, 15, 210, 224, 255, 210, 144, 0, 0,
];

const WEBP_DATA_URI: &str = "data:image/webp;base64,\
UklGRjwAAABXRUJQVlA4IDAAAADQAQCdASoEAAQAAUAmJaACdLoB+AADsAD+8ut//NgVzXPv9//S4P0uD9Lg/9KQAAA=";

const IMG_NULL: &str = "Cannot invoke \
\"org.apache.flex.forks.batik.dom.svg.SVGOMDocument.getCSSEngine()\" \
because \"imgDocument\" is null";

fn webp_svg(href: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10" height="10">
  <image xlink:href="{href}" x="0" y="0" width="4" height="4"/>
</svg>"#
    )
}

#[test]
fn webp_data_uri_fails_imgdocument_null() {
    let svg = webp_svg(WEBP_DATA_URI);
    let err = svg_to_swf(svg.as_bytes(), 1, 1).expect_err("webp must fail");
    assert_eq!(err, IMG_NULL);
    let err = svg_to_swf_with_fonts(svg.as_bytes(), 1, 1, &[], true)
        .expect_err("webp must fail with fonts too");
    assert_eq!(err, IMG_NULL);
}

#[test]
fn webp_classify_records_gate() {
    let svg = webp_svg(WEBP_DATA_URI);
    let sprite = transcode_svg(svg.as_bytes()).expect("classify parses");
    assert!(
        sprite
            .gates
            .iter()
            .any(|g| g.element == "image/webp" && g.reason.contains("imgDocument")),
        "gates: {:?}",
        sprite.gates
    );
}

#[test]
fn webp_embed_check_surfaces_imgdocument_fault() {
    let dir = TempDir::new("webp");
    std::fs::write(dir.0.join("red.webp"), RED_WEBP).expect("webp fixture");
    std::fs::write(dir.0.join("pic.svg"), webp_svg("red.webp")).expect("svg fixture");
    let meta = EmbedMeta {
        line: 3,
        col: 1,
        args: vec![("source".to_string(), "pic.svg".to_string())],
        positional: vec![],
    };
    let diags = check_embed(&dir.0, &meta, &|_| false);
    let messages: Vec<&str> = diags.iter().map(|d| d.message.as_str()).collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("exception during transcoding:")
                && m.contains("\"imgDocument\" is null")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|m| m.starts_with("Unable to transcode ")),
        "{messages:?}"
    );
}

/// Differential: `<image>`-looking text the old substring scan
/// counted (inside a comment, or as the prefix of `<imagefoo>`)
/// no longer surfaces a missing-image fault; the quick-xml
/// event scan only sees real `image` elements.
#[test]
fn commented_and_prefixed_image_tags_do_not_fault() {
    let dir = TempDir::new("commented-image");
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\">\
        <!-- <image href=\"missing.png\"/> -->\
        <imagefoo href=\"alsomissing.png\"/>\
        <rect x=\"0\" y=\"0\" width=\"4\" height=\"4\"/></svg>";
    std::fs::write(dir.0.join("pic.svg"), svg).expect("svg fixture");
    let meta = EmbedMeta {
        line: 3,
        col: 1,
        args: vec![("source".to_string(), "pic.svg".to_string())],
        positional: vec![],
    };
    let diags = check_embed(&dir.0, &meta, &|_| false);
    let messages: Vec<&str> = diags.iter().map(|d| d.message.as_str()).collect();
    assert!(
        !messages.iter().any(|m| m.contains("imgDocument")),
        "{messages:?}"
    );
}

struct TempDir(PathBuf);
impl TempDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("flex-media-svg-webp-{tag}-{}", std::process::id()));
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
