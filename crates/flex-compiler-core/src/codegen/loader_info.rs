//! `info()` emission helpers for the generated loader (`codegenInfo` port).

use super::super::{LoaderRsl, quoted_list};
use super::LoaderData;
use std::fmt::Write as _;

/// The `fonts:` entry of `info()` (`codegenFontList`): families
/// sorted by name, each with its regular/bold/italic/boldItalic flags
/// unioned over its faces.
pub(super) fn emit_loader_fonts(data: &LoaderData, out: &mut String) {
    use std::collections::BTreeMap;
    let mut grouped: BTreeMap<String, (bool, bool, bool, bool)> = BTreeMap::new();
    for font in &data.fonts {
        let e = grouped.entry(font.family.clone()).or_default();
        e.0 |= !font.bold && !font.italic;
        e.1 |= font.bold;
        e.2 |= font.italic;
        e.3 |= font.bold && font.italic;
    }
    let flag = |b: bool| if b { "true" } else { "false" };
    out.push_str("            fonts:       {\n");
    let n = grouped.len();
    for (i, (name, (plain, bold, italic, bolditalic))) in grouped.iter().enumerate() {
        let _ = writeln!(
            out,
            "\"{name}\" : {{regular:{}, bold:{}, italic:{}, boldItalic:{}}}",
            flag(*plain),
            flag(*bold),
            flag(*italic),
            flag(*bolditalic),
        );
        if i + 1 < n {
            out.push_str(",\n");
        }
    }
    out.push_str("}\n,\n");
}

/// One `cdRsls`/`placeholderRsls` list (`codegenCdRslList`): outer
/// `[\n`, one `[new RSLData(…), …]` group per SWC, `]\n`. Digest
/// verification defaults on. The application-domain argument is the
/// per-RSL configured domain (`PreLink.codegenRslInfoObject`,
/// `PreLink.java:1503` → `getApplicationDomain(swcPath)`,
/// `RuntimeSharedLibrarySettingsConfiguration.java:189-206`), which is
/// `"default"` when the SWC has no override.
fn emit_rsl_list(groups: &[Vec<LoaderRsl>], out: &mut String) {
    out.push_str("[\n");
    for (gi, group) in groups.iter().enumerate() {
        out.push('[');
        for (i, rsl) in group.iter().enumerate() {
            if i > 0 {
                out.push_str(",\n");
            }
            let _ = write!(
                out,
                "new RSLData(\"{}\",\n\"{}\",\n\"{}\",\n\"SHA-256\",{},true,\"{}\")",
                rsl.url, rsl.policy_file_url, rsl.digest, rsl.signed, rsl.application_domain
            );
        }
        out.push(']');
        if gi + 1 < groups.len() {
            out.push_str(",\n");
        }
    }
    out.push_str("]\n");
}

/// `applicationDPI`/`backgroundColor` info entries (alphabetical head,
/// before `cdRsls`).
fn emit_defaults_prefix(data: &LoaderData, out: &mut String) {
    if let Some(dpi) = &data.defaults.application_dpi {
        let _ = writeln!(out, "            applicationDPI: \"{dpi}\",");
    }
    if let Some(bg) = &data.defaults.background_color {
        let _ = writeln!(out, "            backgroundColor: \"{bg}\",");
    }
}

/// `frameRate`/`frames`/`height`/`layout` info entries (alphabetical
/// order, before `mainClassName`). The `frames` map is `-frames.frame`
/// config (root-frame labels are linker layout, owned by `flex-linker`).
fn emit_defaults_mid(data: &LoaderData, out: &mut String) {
    if let Some(rate) = &data.defaults.frame_rate {
        let _ = writeln!(out, "            frameRate: \"{rate}\",");
    }
    if !data.frames.is_empty() {
        let frames = data
            .frames
            .iter()
            .map(|frame| {
                let first = frame.classes.first().cloned().unwrap_or_default();
                format!("\"{}\":\"{}\"", frame.label, first)
            })
            .collect::<Vec<_>>()
            .join(", ");
        // `mainClassName` always follows, so a trailing comma is fixed.
        let _ = writeln!(out, "            frames: {{{frames}}},");
    }
    if let Some(height) = &data.defaults.height {
        let _ = writeln!(out, "            height: \"{height}\",");
    }
    if let Some(layout) = &data.defaults.layout {
        let _ = writeln!(out, "            layout: \"{layout}\",");
    }
}

/// `maxHeight`/`maxWidth`/`minHeight`/`minWidth` info entries
/// (after `mainClassName`, before `mixins`).
fn emit_defaults_post_main(data: &LoaderData, out: &mut String) {
    for (key, value) in [
        ("maxHeight", &data.defaults.max_height),
        ("maxWidth", &data.defaults.max_width),
        ("minHeight", &data.defaults.min_height),
        ("minWidth", &data.defaults.min_width),
    ] {
        if let Some(value) = value {
            let _ = writeln!(out, "            {key}: \"{value}\",");
        }
    }
}

/// Trailing `info()` entries: `placeholderRsls`, `preloader`, bare
/// `rsls`, `runtimeDPIProvider`, `splashScreenImage`, and the `width`
/// application default (alphabetical tail). `splashScreenImage` rides
/// as an unquoted class value (`PreLink.codegenInfo`,
/// `PreLink.java:2221-2222`).
fn emit_loader_info_tail(data: &LoaderData, out: &mut String) {
    let dpi = data.runtime_dpi_provider_import.as_deref();
    // `@Embed`-valued splash names win over the class arm
    // (`PreLink.java:2215-2222`); both ride unquoted.
    let splash_info = data
        .splash_screen_image_embed_name
        .as_deref()
        .or(data.splash_screen_image.as_deref());
    if !data.cd_rsls.is_empty() || !data.placeholder_rsls.is_empty() {
        out.push_str("            placeholderRsls: ");
        emit_rsl_list(&data.placeholder_rsls, out);
        if data.preloader.is_some()
            || !data.rsls.is_empty()
            || dpi.is_some()
            || splash_info.is_some()
            || data.defaults.style_name.is_some()
            || data.defaults.width.is_some()
        {
            out.push_str(",\n");
        }
    }
    if let Some(preloader) = &data.preloader {
        let comma = if data.rsls.is_empty()
            && dpi.is_none()
            && splash_info.is_none()
            && data.defaults.style_name.is_none()
            && data.defaults.width.is_none()
        {
            ""
        } else {
            ","
        };
        let _ = writeln!(out, "            preloader: {preloader}{comma}");
    }
    if !data.rsls.is_empty() {
        let entries = data
            .rsls
            .iter()
            .map(|url| format!("{{url: \"{url}\", size: -1}}"))
            .collect::<Vec<_>>()
            .join(", ");
        if dpi.is_some()
            || splash_info.is_some()
            || data.defaults.style_name.is_some()
            || data.defaults.width.is_some()
        {
            let _ = writeln!(out, "            rsls: [{entries}]\n,");
        } else {
            let _ = writeln!(out, "            rsls: [{entries}]\n");
        }
    }
    if let Some(dpi) = dpi {
        let comma = if splash_info.is_some()
            || data.defaults.style_name.is_some()
            || data.defaults.width.is_some()
        {
            ","
        } else {
            ""
        };
        let _ = writeln!(out, "            runtimeDPIProvider: {dpi}{comma}");
    }
    if let Some(splash) = splash_info {
        let comma = if data.defaults.style_name.is_some() || data.defaults.width.is_some() {
            ","
        } else {
            ""
        };
        let _ = writeln!(out, "            splashScreenImage: {splash}{comma}");
    }
    if let Some(style) = &data.defaults.style_name {
        let comma = if data.defaults.width.is_some() {
            ","
        } else {
            ""
        };
        let _ = writeln!(out, "            styleName: \"{style}\"{comma}");
    }
    if let Some(width) = &data.defaults.width {
        let _ = writeln!(out, "            width: \"{width}\"");
    }
}

/// The `info()` override: compiled locales and bundles, the main class
/// name, mixins, `-frames.frame` entries and the preloader key.
pub(super) fn emit_loader_info(data: &LoaderData, out: &mut String) {
    out.push_str("    /**\n     *  @private\n     */\n");
    out.push_str("    private var _info:Object;\n\n");
    out.push_str("    override    public function info():Object\n");
    out.push_str("    {\n");
    out.push_str("        if (!_info)\n");
    out.push_str("        {\n");
    out.push_str("            _info = {\n");
    emit_defaults_prefix(data, out);
    if !data.cd_rsls.is_empty() || !data.placeholder_rsls.is_empty() {
        out.push_str("            cdRsls: ");
        emit_rsl_list(&data.cd_rsls, out);
        out.push_str(",\n");
    }
    let _ = writeln!(
        out,
        "            compiledLocales: [ {} ],",
        quoted_list(&data.locales)
    );
    if !data.resource_bundles.is_empty() {
        let _ = writeln!(
            out,
            "            compiledResourceBundleNames: [ {} ],",
            quoted_list(&data.resource_bundles)
        );
    }
    out.push_str("            currentDomain: ApplicationDomain.currentDomain,\n");
    if let Some(state) = &data.defaults.current_state {
        let _ = writeln!(out, "            currentState: \"{state}\",");
    }
    if !data.fonts.is_empty() {
        emit_loader_fonts(data, out);
    }
    emit_defaults_mid(data, out);
    let _ = writeln!(out, "            mainClassName: \"{}\",", data.main_class);
    emit_defaults_post_main(data, out);
    if !data.mixins.is_empty() {
        let has_rsl_groups = !data.cd_rsls.is_empty() || !data.placeholder_rsls.is_empty();
        let comma = if !has_rsl_groups
            && data.preloader.is_none()
            && data.rsls.is_empty()
            && data.runtime_dpi_provider_import.is_none()
            && data.splash_screen_image.is_none()
            && data.splash_screen_image_embed_name.is_none()
            && data.defaults.style_name.is_none()
            && data.defaults.width.is_none()
        {
            ""
        } else {
            ","
        };
        let _ = writeln!(
            out,
            "            mixins: [ {} ]{comma}",
            quoted_list(&data.mixins)
        );
    }
    emit_loader_info_tail(data, out);
    out.push_str("            }\n");
    out.push_str("        }\n");
    out.push_str("        return _info;\n");
    out.push_str("    }\n\n");
}
