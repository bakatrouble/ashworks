use super::meta::{parse_color, parse_dim, parse_positive, probe_mxml_root};
use super::{MovieOverrides, MovieSettings, SwfMeta};

use crate::staging::{ExtraConfig, FrameEntry};

/// Resolve the full movie settings: `[SWF(...)]` > CLI > config file >
/// baked defaults (mirrors `PreLink.swfmetadata` running after CLI + config
/// resolution and setting unconditionally).
#[must_use]
pub fn resolve_movie_settings(
    meta: &SwfMeta,
    root_background: Option<&str>,
    cli: &MovieOverrides,
    extra: &ExtraConfig,
) -> MovieSettings {
    let mut settings = MovieSettings::default();
    apply_config_layer(&mut settings, extra);
    apply_cli_layer(&mut settings, cli);
    apply_meta_layer(&mut settings, meta, root_background);
    settings
}

/// Config-file layer (lowest precedence): raw texts parsed through the
/// same value parsers, invalid entries ignored (the reference logs a
/// cosmetic warning and keeps going — see module docs).
fn apply_config_layer(settings: &mut MovieSettings, extra: &ExtraConfig) {
    if let Some(width) = extra.default_size.as_ref().and_then(|(w, _)| parse_dim(w)) {
        settings.width = width;
    }
    if let Some(height) = extra.default_size.as_ref().and_then(|(_, h)| parse_dim(h)) {
        settings.height = height;
    }
    if let Some(color) = extra
        .default_background_color
        .as_deref()
        .and_then(parse_color)
    {
        settings.background = color;
    }
    if let Some(rate) = extra.default_frame_rate.as_deref().and_then(parse_positive) {
        settings.frame_rate = rate;
    }
    if let Some((depth, time)) = extra.default_script_limits.as_ref()
        && let (Some(depth), Some(time)) = (parse_positive(depth), parse_positive(time))
        && let (Ok(depth), Ok(time)) = (u16::try_from(depth), u16::try_from(time))
    {
        settings.script_limits = (depth, time);
    }
    if let Some(network) = extra.use_network {
        settings.use_network = network;
    }
}

/// CLI layer: validated overrides win over the config file.
fn apply_cli_layer(settings: &mut MovieSettings, cli: &MovieOverrides) {
    if let Some((width, height)) = cli.size {
        settings.width = width;
        settings.height = height;
    }
    if let Some(color) = cli.background {
        settings.background = color;
    }
    if let Some(rate) = cli.frame_rate {
        settings.frame_rate = rate;
    }
    if let Some(limits) = cli.script_limits {
        settings.script_limits = limits;
    }
    if let Some(network) = cli.use_network {
        settings.use_network = network;
    }
}

/// `[SWF(...)]` layer (highest precedence: Java sets unconditionally),
/// plus the MXML root `backgroundColor` below it but above config (it
/// feeds `lookupBackgroundColor` before config defaults apply).
fn apply_meta_layer(settings: &mut MovieSettings, meta: &SwfMeta, root_background: Option<&str>) {
    if let Some(width) = meta.width.as_deref().and_then(parse_dim) {
        settings.width = width;
    }
    if let Some(height) = meta.height.as_deref().and_then(parse_dim) {
        settings.height = height;
    }
    if let Some(color) = meta.background_color.as_deref().and_then(parse_color) {
        settings.background = color;
    }
    if let Some(rate) = meta.frame_rate.as_deref().and_then(parse_positive) {
        settings.frame_rate = rate;
    }
    let recursion = meta
        .script_recursion_limit
        .as_deref()
        .and_then(parse_positive)
        .and_then(|v| u16::try_from(v).ok());
    let time = meta
        .script_time_limit
        .as_deref()
        .and_then(parse_positive)
        .and_then(|v| u16::try_from(v).ok());
    match (recursion, time) {
        (Some(recursion), Some(time)) => settings.script_limits = (recursion, time),
        (Some(recursion), None) => settings.script_limits.0 = recursion,
        (None, Some(time)) => settings.script_limits.1 = time,
        (None, None) => {}
    }
    if meta.background_color.is_none()
        && let Some(color) = root_background.and_then(parse_color)
    {
        settings.background = color;
    }
    settings.page_title.clone_from(&meta.page_title);
}

/// `true` when `def` names a generated loader subclass (`PreLink`
/// `codegenModuleFactory`): `_<App>_mx_managers_SystemManager` for
/// Application roots, `<Stem>_mx_core_FlexModuleFactory` for CSS/module
/// roots. Both reference-generated classes implement
/// `flashx.textLayout.compose.ISWFContext`, an edge our generated source
/// omits (the analyzer cannot resolve `flashx.*` imports), so the report
/// and closure synthesize it from this test.
#[must_use]
pub fn is_generated_loader(def: &str) -> bool {
    let bare = def.rsplit(':').next().unwrap_or(def);
    bare.ends_with("_mx_managers_SystemManager") || bare.ends_with("_mx_core_FlexModuleFactory")
}

/// Whether the AS source's class directly extends
/// `mx.modules.ModuleBase` (Java `As3Compiler.getParentLoader`: the
/// direct superclass's `[Frame(factoryClass=…)]` metadata sets
/// `loaderClassBase`). Text probe: a qualified `extends
/// mx.modules.ModuleBase`, or a bare `extends ModuleBase` behind an
/// `mx.modules.ModuleBase` / `mx.modules.*` import.
fn extends_module_base(text: &str) -> bool {
    let tokens: Vec<&str> = text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
        .filter(|token| !token.is_empty())
        .collect();
    // `mx.modules.*` tokenizes to `mx.modules.` (the `*` is a separator).
    let imports_base = tokens.windows(2).any(|pair| {
        pair[0] == "import" && (pair[1] == "mx.modules.ModuleBase" || pair[1] == "mx.modules.")
    });
    tokens.windows(2).any(|pair| {
        pair[0] == "extends"
            && (pair[1] == "mx.modules.ModuleBase" || (pair[1] == "ModuleBase" && imports_base))
    })
}

/// Sanitize like `FlexMovie` frame labels (`[^A-Za-z0-9]` → `_`).
fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// Infer the FlexMovie bootstrap from the target kind (mirrors the
/// `FlexMovie.prelink` loader-chain discovery + `PreLink` loader naming;
/// generated loader *bytes* are still a gap — see the module docs).
///
/// - CSS → style-module factory frame (`<Base>_mx_core_FlexModuleFactory`
///   over `<Base>`, file stem as base — blessed `BasicTests`,
///   `spark_cobalt` shapes).
/// - MXML with an `Application` root → SystemManager frame
///   (`_<App>_mx_managers_SystemManager` over `<App>` — blessed `Test`,
///   `HelloWorld` shapes). The app class is the root unit's first
///   definition (the driver's `mainDefinition`), falling back to the file
///   stem.
/// - AS root directly extending `mx.modules.ModuleBase` → factory
///   frame (`<App>_mx_core_FlexModuleFactory`, Java `loaderClassBase`
///   path — targetless resource modules take this branch).
/// - Everything else (AS3, MXML components) → single frame.
#[must_use]
pub fn infer_bootstrap(
    mime: &str,
    text: &str,
    app_class: &str,
    target: &str,
) -> flex_linker::FlexBootstrap {
    let stem = std::path::Path::new(target)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Main");
    if mime == flex_compiler_core::mime::CSS {
        let base = sanitize(stem);
        return flex_linker::FlexBootstrap::preloaded(
            &base,
            &format!("{base}_mx_core_FlexModuleFactory"),
        );
    }
    if mime == flex_compiler_core::mime::AS && extends_module_base(text) {
        let app = if app_class.is_empty() {
            stem.to_string()
        } else {
            app_class.to_string()
        };
        let loader = format!("{}_mx_core_FlexModuleFactory", sanitize(&app));
        return flex_linker::FlexBootstrap::preloaded(&app, &loader);
    }
    if mime == flex_compiler_core::mime::MXML {
        let is_application = probe_mxml_root(text).is_some_and(|(local, _)| local == "Application");
        if is_application {
            let app = if app_class.is_empty() {
                stem.to_string()
            } else {
                app_class.to_string()
            };
            let loader = format!("_{}_mx_managers_SystemManager", sanitize(&app));
            return flex_linker::FlexBootstrap::preloaded(&app, &loader);
        }
    }
    flex_linker::FlexBootstrap::single_frame(if app_class.is_empty() {
        stem
    } else {
        app_class
    })
}

/// Split one `-frames.frame` value (`label,Class1,Class2…`, commas and/or
/// whitespace separated — the single-string CLI form of Java's
/// `-frames.frame [label] [classname] [...]` list) into a [`FrameEntry`].
/// Empty labels drop the entry (reference requires label + class).
pub fn parse_frame_flag(value: &str) -> Option<FrameEntry> {
    let mut parts = value
        .split([',', ' ', '\t', '\n'])
        .map(str::trim)
        .filter(|piece| !piece.is_empty());
    let label = parts.next()?.to_string();
    let classes: Vec<String> = parts.map(str::to_string).collect();
    Some(FrameEntry { label, classes })
}
