//! Font-file → font-SWF assembly on the `flex-media` transcoder
//! (`FontTranscoder.java:95-193` → `CachedFontManager.createDefineFont`
//! → `FontBuilder.build`), shaped for the two consumer lookups in
//! `docs/workflow/fontswf.md` §3.
//!
//! Tag order: font tag (id 1) → `DefineFontName` license (DF3
//! only, `FontBuilder.java:342-349`) → `ExportAssets[(1, alias)]`
//! → `ShowFrame`. Header follows the `flex-swf` test-header
//! convention (SWF 10, 550×400, 24fps, zlib) and emission goes
//! through `flex_swf::write::write_swf_java`.

use flex_media::font::{
    FontOptions, parse_unicode_ranges, to_swf_font, transcode_font, ttc_face_count,
};

use crate::fontswf::args::{Args, FontMode};

/// Character id the single embedded font always takes.
const FONT_ID: u16 = 1;

/// A built font SWF plus the gate warnings to surface on stderr
/// (see `docs/workflow/fontswf.md` §6).
#[derive(Debug)]
pub struct BuiltFontSwf {
    pub bytes: Vec<u8>,
    pub warnings: Vec<String>,
    pub alias: String,
}

/// DF3-vs-DF4 decision incl. the `fontswf-cff-synthesis` gate
/// (explicit `-4` on a glyf face errors; defaulted `-4` falls
/// back to DF3 with a warning) and the `fontswf-cff-subset`
/// warning. Returns true when a `DefineFont4` should be emitted.
fn df4_decision(
    mode: FontMode,
    has_cff: bool,
    alias: &str,
    range_given: bool,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let emit = match (mode, has_cff) {
        (FontMode::DefineFont4 { .. }, true) => true,
        (FontMode::DefineFont4 { explicit: true }, false) => {
            return Err(format!(
                "DefineFont4 (CFF) requires a CFF-outlined face; '{alias}' has TrueType outlines \
                 (gate: fontswf-cff-synthesis); re-run with -3 to embed as DefineFont3"
            ));
        }
        (FontMode::DefineFont4 { explicit: false }, false) => {
            warnings.push(format!(
                "-4 is the default but '{alias}' has no CFF table; embedding as DefineFont3 instead \
                 (gate: fontswf-cff-synthesis)"
            ));
            false
        }
        (FontMode::DefineFont3, _) => false,
    };
    if emit && range_given {
        warnings.push(
            "unicode-range subsetting is not applied to the verbatim CFF payload; embedding the \
             full CFF font (gate: fontswf-cff-subset)"
                .to_string(),
        );
    }
    Ok(emit)
}

fn header() -> swf::Header {
    swf::Header {
        compression: swf::Compression::Zlib,
        version: 10,
        stage_size: swf::Rectangle {
            x_min: swf::Twips::ZERO,
            x_max: swf::Twips::from_pixels(550.0),
            y_min: swf::Twips::ZERO,
            y_max: swf::Twips::from_pixels(400.0),
        },
        frame_rate: swf::Fixed8::from_f32(24.0),
        num_frames: 1,
    }
}

/// Whether the `-u` spec requests the full face (`*` or absent).
fn full_face(args: &Args) -> bool {
    matches!(args.unicode_range.as_deref(), None | Some("*"))
}

/// Transcode `bytes` per `args` and pack the standalone font SWF.
///
/// Errors are CLI-facing strings (invalid unicode range surfaces
/// the Java `FontManager.getUnicodeRanges` message shape via
/// `flex-media`; the `fontswf-cff-synthesis` gate fires for an
/// explicit `-4` on a glyf-outlined face).
pub fn build_font_swf(bytes: &[u8], args: &Args) -> Result<BuiltFontSwf, String> {
    let range = if full_face(args) {
        None
    } else {
        let spec = args.unicode_range.as_deref().unwrap_or_default();
        // Validate up front (Java aborts the location loop on an
        // invalid range, FontTranscoder.java:272-277).
        parse_unicode_ranges(spec)?;
        Some(spec.to_string())
    };
    let declared_style = match (args.bold, args.italic) {
        (None, None) => None,
        (bold, italic) => Some((bold.unwrap_or(false), italic.unwrap_or(false))),
    };
    let opts = FontOptions {
        face_index: 0,
        unicode_range: range.clone(),
        full_charset: range.is_none(),
        // Tag emission below owns the DF3/DF4 choice; extraction
        // runs the DF3 (twips) metrics path either way.
        define_font3: true,
        declared_style,
    };
    let transcode = transcode_font(bytes, &opts, &[])?;
    let set = &transcode.set;
    let alias = args.alias.clone().unwrap_or_else(|| set.family.clone());
    let mut warnings = Vec::new();
    if ttc_face_count(bytes) > 1 {
        warnings.push(
            "font collection holds more than one face; embedding face 0 only (gate: fontswf-face-index)"
                .to_string(),
        );
    }

    let want_cff = matches!(args.mode, FontMode::DefineFont4 { .. });
    let df4_cff = if want_cff {
        transcode.cff.as_deref()
    } else {
        None
    };
    let emit_df4 = df4_decision(
        args.mode,
        df4_cff.is_some(),
        &alias,
        range.is_some(),
        &mut warnings,
    )?;

    let alias_str = swf::SwfStr::from_utf8_str(&alias);
    // DF3 name buffer (see the DF3 arm for the encoding rationale);
    // hoisted so the tag borrow outlives emission below.
    let mut df3_name_bytes = alias.as_bytes().to_vec();
    df3_name_bytes.push(0);
    let mut tags: Vec<swf::Tag<'_>> = Vec::new();
    if emit_df4 {
        let cff = df4_cff.unwrap_or_default();
        tags.push(swf::Tag::DefineFont4(swf::Font4 {
            id: FONT_ID,
            is_italic: set.is_italic,
            is_bold: set.is_bold,
            name: alias_str,
            data: Some(cff),
        }));
    } else {
        // Java-canonical DF2/3 name encoding: `writeLengthString`
        // (`SwfEncoder.java:278-290`) writes length+1 and a trailing
        // NUL, and `readLengthString` (`SwfDecoder.java:273-290`)
        // drops the last byte — without the NUL a Java consumer's
        // dictionary key loses the name's last character. The `swf`
        // reader strips the terminator, so both sides read `alias`.
        let mut font = to_swf_font(set, swf::SwfStr::from_bytes(&df3_name_bytes), 3);
        font.id = FONT_ID;
        tags.push(swf::Tag::DefineFont2(Box::new(font)));
        // License tag condition (FontBuilder.java:342-349): emitted
        // when fsType is non-installable or copyright/name info
        // exists; name = face family (getName, :485-488).
        let family_known = set.family != "unknown";
        if transcode.copyright.is_some() || !transcode.license.installable || family_known {
            let copyright = transcode
                .copyright
                .as_deref()
                .unwrap_or(transcode.license.description);
            tags.push(swf::Tag::DefineFontName {
                id: FONT_ID,
                name: swf::SwfStr::from_utf8_str(&set.family),
                copyright_info: swf::SwfStr::from_utf8_str(copyright),
            });
        }
    }
    tags.push(swf::Tag::ExportAssets(vec![swf::ExportedAsset {
        id: FONT_ID,
        name: alias_str,
    }]));
    tags.push(swf::Tag::ShowFrame);

    let mut out = Vec::new();
    flex_swf::write::write_swf_java(&header(), &tags, &mut out)
        .map_err(|e| format!("writing SWF: {e}"))?;
    Ok(BuiltFontSwf {
        bytes: out,
        warnings,
        alias,
    })
}
