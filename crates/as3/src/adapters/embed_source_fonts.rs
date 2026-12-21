//! Loader `fonts:` records + SWF stage size for embed carriers
//! (split from `embed_source` for the layout cap).

/// `family\tbold\titalic` records for the loader `fonts:` entry,
/// over `@font-face` embeds carrying a `source=` or `systemFont=`
/// attr (Java `processInitClass` collects every unit's DefineFonts,
/// url and system-font alike). Weight/style come from the generated
/// var-name suffix (`_bold_italic` / `_medium_normal` …).
pub(crate) fn loader_font_records(sheet: &ash_css::StyleSheet) -> Vec<String> {
    ash_css::r#gen::font_face_embeds(sheet)
        .iter()
        .filter(|embed| {
            embed
                .attrs
                .iter()
                .any(|(k, _)| k == "source" || k == "systemFont")
        })
        .filter_map(|embed| {
            let family = &embed.attrs.iter().find(|(k, _)| k == "fontFamily")?.1;
            let rest = embed.prop_name.strip_prefix("_embed__font_")?;
            let (rest, style) = rest.rsplit_once('_')?;
            let (_, weight) = rest.rsplit_once('_')?;
            Some(format!(
                "{family}\t{}\t{}",
                weight == "bold",
                style == "italic"
            ))
        })
        .collect()
}

/// Raw stage rectangle width/height in twips (`Rect.getWidth()` /
/// `Rect.getHeight()` in flash.swf.types.Rect), as used by
/// `MovieTranscoder.generateTopLevelLoaderSource`.
pub(crate) fn swf_stage_twips(bytes: &[u8]) -> Option<(i32, i32)> {
    let buf = swf::decompress_swf(bytes).ok()?;
    let movie = swf::parse_swf(&buf).ok()?;
    let size = movie.header.stage_size();
    Some((
        size.x_max.get() - size.x_min.get(),
        size.y_max.get() - size.y_min.get(),
    ))
}
