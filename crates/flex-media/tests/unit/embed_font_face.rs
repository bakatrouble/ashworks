//! Embedded font face lookup behind `MissingFontFace`, on synthetic SWFs.
//!
//! Reference rule: `MovieTranscoder.extractDefineFont` looks up
//! `dict.getFontFace(fontName, bold, italic)` and throws `MissingFontFace`
//! when it is null (`MovieTranscoder.java:230-242`). `Dictionary` keys faces
//! by `makeFontKey(name, bold, italic)` (`Dictionary.java:153-164`), so a font
//! tag defines a face only when its own name and flags produce that key.
use std::sync::atomic::{AtomicU32, Ordering};

use flex_media::{EmbedMeta, check_embed};

/// Temp dir with a unique name per test; removed on drop.
struct Dir(std::path::PathBuf);

impl Dir {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("flex-media-fontface-{}-{}", std::process::id(), n));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    /// Write a synthetic SWF carrying `tags`; return its absolute source path.
    fn swf(&self, name: &str, tags: &[swf::Tag<'_>]) -> String {
        let header = swf::Header {
            compression: swf::Compression::None,
            version: 10,
            stage_size: swf::Rectangle {
                x_min: swf::Twips::ZERO,
                x_max: swf::Twips::from_pixels(550.0),
                y_min: swf::Twips::ZERO,
                y_max: swf::Twips::from_pixels(400.0),
            },
            frame_rate: swf::Fixed8::from_f32(24.0),
            num_frames: 1,
        };
        let mut bytes = Vec::new();
        swf::write_swf(&header, tags, &mut bytes).expect("write swf");
        let path = self.0.join(name);
        std::fs::write(&path, &bytes).expect("write swf file");
        path.to_string_lossy().into_owned()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn font2(name: &'static str, bold: bool, italic: bool) -> swf::Tag<'static> {
    let mut flags = swf::FontFlag::HAS_WIDE_CODES;
    if bold {
        flags |= swf::FontFlag::IS_BOLD;
    }
    if italic {
        flags |= swf::FontFlag::IS_ITALIC;
    }
    swf::Tag::DefineFont2(Box::new(swf::Font {
        version: 3,
        id: 1,
        name: swf::SwfStr::from_utf8_str(name),
        language: swf::Language::Latin,
        layout: None,
        glyphs: Vec::new(),
        flags,
    }))
}

fn font4(name: &'static str, bold: bool, italic: bool) -> swf::Tag<'static> {
    swf::Tag::DefineFont4(swf::Font4 {
        id: 1,
        is_italic: italic,
        is_bold: bold,
        name: swf::SwfStr::from_utf8_str(name),
        data: None,
    })
}

/// Messages from `check_embed` for one `[Embed]` font request.
fn messages(
    dir: &Dir,
    source: &str,
    name: &str,
    weight: Option<&str>,
    style: Option<&str>,
) -> Vec<String> {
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
    if let Some(s) = style {
        args.push(("fontStyle".to_string(), s.to_string()));
    }
    let meta = EmbedMeta {
        line: 1,
        col: 1,
        args,
        positional: Vec::new(),
    };
    check_embed(&dir.0, &meta, &|_| false)
        .into_iter()
        .map(|d| d.message)
        .collect()
}

fn missing(name: &str, weight: &str, style: &str) -> String {
    format!("font '{name}' with {weight} weight and {style} style not found")
}

#[test]
fn define_font2_matching_name_is_defined() {
    let dir = Dir::new();
    let src = dir.swf(
        "plain.swf",
        &[font2("Arial", false, false), swf::Tag::ShowFrame],
    );
    assert!(messages(&dir, &src, "Arial", None, None).is_empty());
}

#[test]
fn define_font2_wrong_name_is_missing_face() {
    let dir = Dir::new();
    let src = dir.swf(
        "other.swf",
        &[font2("Courier", false, false), swf::Tag::ShowFrame],
    );
    assert!(
        messages(&dir, &src, "Arial", None, None)
            .iter()
            .any(|m| m == &missing("Arial", "normal", "regular"))
    );
}

#[test]
fn define_font2_wrong_bold_or_italic_is_missing_face() {
    let dir = Dir::new();
    let bold = dir.swf(
        "bold.swf",
        &[font2("Arial", true, false), swf::Tag::ShowFrame],
    );
    let italic = dir.swf(
        "italic.swf",
        &[font2("Arial", false, true), swf::Tag::ShowFrame],
    );
    assert!(
        messages(&dir, &bold, "Arial", None, None)
            .iter()
            .any(|m| m == &missing("Arial", "normal", "regular"))
    );
    assert!(
        messages(&dir, &italic, "Arial", None, None)
            .iter()
            .any(|m| m == &missing("Arial", "normal", "regular"))
    );
}

#[test]
fn define_font2_matching_bold_italic_is_defined() {
    let dir = Dir::new();
    let src = dir.swf(
        "both.swf",
        &[font2("Arial", true, true), swf::Tag::ShowFrame],
    );
    assert!(messages(&dir, &src, "Arial", Some("bold"), Some("italic")).is_empty());
}

#[test]
fn define_font4_name_and_flags_gate_the_face() {
    let dir = Dir::new();
    let hit = dir.swf(
        "cff-hit.swf",
        &[font4("CFF", true, false), swf::Tag::ShowFrame],
    );
    let miss = dir.swf(
        "cff-miss.swf",
        &[font4("CFF", false, false), swf::Tag::ShowFrame],
    );
    assert!(messages(&dir, &hit, "CFF", Some("bold"), None).is_empty());
    assert!(
        messages(&dir, &hit, "CFF", None, None)
            .iter()
            .any(|m| m == &missing("CFF", "normal", "regular"))
    );
    assert!(
        messages(&dir, &miss, "CFF", Some("bold"), None)
            .iter()
            .any(|m| m == &missing("CFF", "bold", "regular"))
    );
}

#[test]
fn numeric_weight_700_and_900_match_bold_face() {
    // `FontTranscoder.isBold` (FontTranscoder.java:425-451): a weight
    // parsing as an int >= 700 is bold; the `bold` prefix also counts
    // (`boldish` included), anything else falls through to parseInt.
    let dir = Dir::new();
    let bold = dir.swf(
        "num-bold.swf",
        &[font2("Arial", true, false), swf::Tag::ShowFrame],
    );
    for weight in ["700", "900", "+700", "boldish", "BOLD", " bold "] {
        assert!(
            messages(&dir, &bold, "Arial", Some(weight), None).is_empty(),
            "{weight:?} must match the bold face"
        );
    }
    // 699, overflow (Java parseInt throws) and -700 are not bold.
    let plain = dir.swf(
        "num-plain.swf",
        &[font2("Arial", false, false), swf::Tag::ShowFrame],
    );
    for weight in ["699", "-700", "999999999999999999999"] {
        assert!(
            messages(&dir, &plain, "Arial", Some(weight), None).is_empty(),
            "{weight:?} must match the plain face"
        );
        assert!(
            messages(&dir, &bold, "Arial", Some(weight), None)
                .iter()
                .any(|m| m == &missing("Arial", "normal", "regular")),
            "{weight:?} must not match the bold face"
        );
    }
}

#[test]
fn oblique_matches_italic_but_italic_prefix_does_not() {
    // `FontTranscoder.isItalic` (FontTranscoder.java:453-465): equals
    // "italic" or "oblique" after trim/lowercase — prefix is not enough.
    let dir = Dir::new();
    let italic = dir.swf(
        "oblique.swf",
        &[font2("Arial", false, true), swf::Tag::ShowFrame],
    );
    for style in ["oblique", "OBLIQUE", " oblique ", "italic"] {
        assert!(
            messages(&dir, &italic, "Arial", None, Some(style)).is_empty(),
            "{style:?} must match the italic face"
        );
    }
    for style in ["italic2", "italics", "oblique2", "oblique-10deg"] {
        assert!(
            messages(&dir, &italic, "Arial", None, Some(style))
                .iter()
                .any(|m| m == &missing("Arial", "normal", "regular")),
            "{style:?} must not match the italic face"
        );
    }
}

#[test]
fn quoted_values_do_not_match_on_transcoder_path() {
    // `FontTranscoder` predicates do not strip quotes (only the
    // `FontFaceRule` statics do): `"bold"`/`"italic"` are neither a
    // `bold` prefix nor parseable, nor equal to italic/oblique.
    let dir = Dir::new();
    let both = dir.swf(
        "quoted.swf",
        &[font2("Arial", true, true), swf::Tag::ShowFrame],
    );
    assert!(
        messages(&dir, &both, "Arial", Some("\"bold\""), Some("\"italic\""))
            .iter()
            .any(|m| m == &missing("Arial", "normal", "regular"))
    );
    assert!(
        messages(&dir, &both, "Arial", Some("\"700\""), Some("\"oblique\""))
            .iter()
            .any(|m| m == &missing("Arial", "normal", "regular"))
    );
}

#[test]
fn plain_define_font1_keys_as_the_null_face() {
    // DefineFont1 is registered with a null name before its DefineFontInfo
    // is read, so `makeFontKey` yields the literal "null_normal_regular"
    // (DefineFont1.java:73-100; TagDecoder.java:1958-1972, 2106-2128).
    let dir = Dir::new();
    let f1 = swf::Tag::DefineFont(swf::FontV1 {
        id: 1,
        glyphs: vec![Vec::new()],
    });
    let src = dir.swf("df1.swf", &[f1, swf::Tag::ShowFrame]);
    let msgs = messages(&dir, &src, "null", None, None);
    assert!(msgs.is_empty(), "unexpected messages: {msgs:?}");
    assert!(
        messages(&dir, &src, "Arial", None, None)
            .iter()
            .any(|m| m == &missing("Arial", "normal", "regular"))
    );
}
