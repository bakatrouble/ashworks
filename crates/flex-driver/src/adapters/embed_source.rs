//! Generated-source substitution for content-baking embed transcoders.

use crate::unit::CompilationUnit;

/// Generated-source substitution for content-baking transcoders,
/// mirroring `XMLTranscoder.generateSource` and
/// `MovieTranscoder.generateTopLevelLoaderSource`. `None` keeps the
/// generic `EmbedClass.vm` carrier (also when the file is unreadable —
/// the checker already diagnosed it).
/// The `systemFont` family an embed declares, if any.
/// Whether an embed asset is a PBJ (Shader) asset — mirrors the
/// `flex-as3` embed parse2 detection (`mimeType=application/x-pbj`,
/// or a `.pbj` source with no mimeType).
pub(super) fn is_pbj_asset(asset: &flex_as3::embed::EmbedAsset) -> bool {
    let mime = asset
        .embed_map
        .iter()
        .find(|(k, _)| k == "mimeType")
        .map(|(_, v)| v.as_str());
    match mime {
        Some(mime) => mime.eq_ignore_ascii_case("application/x-pbj"),
        None => asset
            .source
            .rsplit('.')
            .next()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pbj")),
    }
}

pub(super) fn system_font_family(asset: &flex_as3::embed::EmbedAsset) -> Option<&str> {
    asset
        .embed_map
        .iter()
        .find(|(k, _)| k == "systemFont")
        .map(|(_, v)| v.as_str())
}

/// Resolve a `systemFont` embed (`JREFontManager` lookup) to an
/// on-disk font file path. Bold/italic come from the `fontWeight` /
/// `fontStyle` args when present, else the generated var-name suffix
/// (`_bold_italic` / `_bold_normal` / `_medium_italic`).
pub(super) fn resolve_system_font(asset: &flex_as3::embed::EmbedAsset) -> Option<String> {
    let family = system_font_family(asset)?;
    let short = asset.asset_class.rsplit('.').next().unwrap_or("");
    // `FontTranscoder.getFontStyle` statics (`FontTranscoder.java:425-465`):
    // `bold` prefix or int weight >= 700; equals `italic`/`oblique`.
    let bold = asset
        .embed_map
        .iter()
        .find(|(k, _)| k == "fontWeight")
        .is_some_and(|(_, v)| flex_media::is_bold(Some(v.as_str())))
        || short.ends_with("_bold_italic")
        || short.ends_with("_bold_normal");
    let italic = asset
        .embed_map
        .iter()
        .find(|(k, _)| k == "fontStyle")
        .is_some_and(|(_, v)| flex_media::is_italic(Some(v.as_str())))
        || short.ends_with("_italic");
    flex_media::find_system_font(family, bold, italic)?.path
}

/// Embed args for a resolved `systemFont` asset: the `systemFont`
/// entry becomes the staging `source` (the resolved file path).
pub(super) fn system_font_args(
    asset: &flex_as3::embed::EmbedAsset,
    path: &str,
) -> Vec<(flex_ids::Symbol, String)> {
    asset
        .embed_map
        .iter()
        .map(|(k, v)| {
            if k == "systemFont" {
                (flex_ids::Symbol::intern("source"), path.to_string())
            } else {
                (flex_ids::Symbol::intern(k), v.clone())
            }
        })
        .collect()
}

/// Whether `qname` is a `systemFont` embed the system lookup cannot
/// resolve (the recorded asset and its carrier drop out entirely,
/// like the pre-resolution source-less path).
pub(super) fn is_unresolved_system_font(
    embed: &flex_as3::embed::EmbedExtension,
    qname: &str,
) -> bool {
    embed
        .assets
        .iter()
        .find(|a| a.asset_class == qname)
        .is_some_and(|a| system_font_family(a).is_some() && resolve_system_font(a).is_none())
}

pub(super) fn special_embed_source(
    unit: &CompilationUnit,
    embed: &flex_as3::embed::EmbedExtension,
    qname: &str,
    code: &str,
) -> Option<String> {
    let asset = embed.assets.iter().find(|a| a.asset_class == qname)?;
    let mime = asset
        .embed_map
        .iter()
        .find(|(k, _)| k == "mimeType")
        .map(|(_, v)| v.to_ascii_lowercase());
    let ext = asset
        .source
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let base = std::path::Path::new(&unit.source_name)
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."));
    let short = asset
        .asset_class
        .rsplit('.')
        .next()
        .unwrap_or(&asset.asset_class);
    if let Some(family) = system_font_family(asset) {
        // `FontTranscoder` system-font branch: the carrier's
        // `systemFont=` param becomes the resolved file `source=`.
        let path = resolve_system_font(asset)?;
        return Some(code.replace(
            &format!("systemFont=\"{family}\""),
            &format!("source=\"{path}\""),
        ));
    }
    if mime.as_deref() == Some("text/xml") || (mime.is_none() && ext == "xml") {
        let bytes = std::fs::read(base.join(&asset.source)).ok()?;
        let text = String::from_utf8_lossy(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes));
        return Some(format!(
            "package {} {{ public class {} {{ public static var data:XML = {}; }} }}",
            asset.package, short, text
        ));
    }
    let is_flash = mime.as_deref() == Some("application/x-shockwave-flash")
        || (mime.is_none() && ext == "swf");
    let has_font = asset
        .embed_map
        .iter()
        .any(|(k, _)| k == "fontName" || k == "fontFamily");
    // `symbol` may ride as a named arg instead of the `source#symbol`
    // split `asset.symbol` carries.
    let has_symbol = asset.symbol.is_some() || asset.embed_map.iter().any(|(k, _)| k == "symbol");
    if is_flash && !has_symbol && !has_font {
        let bytes = std::fs::read(base.join(&asset.source)).ok()?;
        let (width, height) = swf_stage_twips(&bytes)?;
        let resolved = asset.source.replace('\\', "/");
        return Some(top_level_swf_loader_source(
            &asset.package,
            short,
            width,
            height,
            &resolved,
        ));
    }
    None
}

/// `MovieTranscoder.generateTopLevelLoaderSource` (MovieTranscoder.java:292-330).
/// The raw stage rectangle width/height are twips; the `/20` division is
/// emitted *in the generated ActionScript*, not precomputed in Rust.
#[must_use]
pub fn top_level_swf_loader_source(
    package: &str,
    class: &str,
    width_twips: i32,
    height_twips: i32,
    resolved_source: &str,
) -> String {
    format!(
        "package {package}\n{{\nimport mx.core.MovieClipLoaderAsset;\n\
         import flash.utils.ByteArray;\n\n\
         public class {class} extends MovieClipLoaderAsset\n{{\n\
         \tpublic function {class}()\n\t{{\n\t\tsuper();\n\
         \t\tinitialWidth={width_twips}/20;\n\t\tinitialHeight={height_twips}/20;\n\t}}\n\
         \tprivate static var bytes:ByteArray = null;\n\n\
         \toverride public function get movieClipData():ByteArray\n\t{{\n\
         \t\tif (bytes == null)\n\t\t{{\n\
         \t\t\tbytes = ByteArray( new dataClass() );\n\t\t}}\n\
         \t\treturn bytes;\n\t}}\n\n\
         \t[Embed(_resolvedSource='{resolved_source}', mimeType='application/octet-stream')]\n\
         \tpublic var dataClass:Class;\n}}\n}}\n"
    )
}

/// `family\tbold\titalic` records for the loader `fonts:` entry,
/// over `@font-face` embeds carrying a `source=` or `systemFont=`
/// attr (Java `processInitClass` collects every unit's DefineFonts,
/// url and system-font alike). Weight/style come from the generated
/// var-name suffix (`_bold_italic` / `_medium_normal` …).
pub(super) fn loader_font_records(sheet: &flex_css::StyleSheet) -> Vec<String> {
    flex_css::r#gen::font_face_embeds(sheet)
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
fn swf_stage_twips(bytes: &[u8]) -> Option<(i32, i32)> {
    let buf = swf::decompress_swf(bytes).ok()?;
    let movie = swf::parse_swf(&buf).ok()?;
    let size = movie.header.stage_size();
    Some((
        size.x_max.get() - size.x_min.get(),
        size.y_max.get() - size.y_min.get(),
    ))
}
