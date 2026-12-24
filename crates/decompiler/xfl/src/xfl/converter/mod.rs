// SPDX-License-Identifier: LGPL-3.0-or-later
//! SWF -> XFL converter orchestration (Java
//! `XFLConverter.convertSWF`,
//! `XFLConverter.java:5982-6890` condensed to
//! the loose-XFL path; binary FLA output is
//! not a target).
//!
//! Documented deviations from the Java
//! driver: no abort hooks or export log
//! (progress hooks landed via
//! `super::progress`); file-modification
//! timestamp is 0
//! (the port `Swf` carries no mtime);
//! `TlfTextConverter.unwrap` and morph-shape
//! ending restoration are deferred residuals;
//! accuracy/accessibility bags from script
//! packs are deferred with the script converter.

pub mod bin_data;
pub mod bin_data_movie;
pub mod button;
pub mod character;
pub mod component_payload;
pub mod context;
pub mod context_morph_usages;
pub mod context_place;
pub mod context_usages;
mod context_worker;
pub mod filter_convert;
pub mod font;
pub mod graphic_timeline;
pub mod image_data;
pub mod library;
pub mod media;
pub mod media_smoothing;
pub mod media_sound;
pub mod morph_wrapper;
pub mod publish_sections;
pub mod publish_settings;
pub mod script;
pub mod script_as3;
pub mod script_as3_par;
pub mod script_instance;
pub mod shape;
pub mod shape_styles;
mod shape_walk;
pub mod symbols_par;
pub mod text;
pub mod text_edit;
pub mod text_html;
mod text_html_emit;
mod text_html_entities;

pub mod text_layout;
pub mod timeline;

use ash_xfl::{DomDocument, RawAttrs, Stage, SymbolItem, publish_settings_to_xml};

use crate::xfl::character_library_names::{CharacterLibraryNames, GroupKindTags};
use crate::xfl::export_settings::XflExportSettings;
use crate::xfl::fla_version::FlaVersion;
use ffdec_swf::swf::Swf;
use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_swf::timeline::build_timeline;

use crate::xfl::morph_shape_endings::restore;
use crate::xfl::progress::XflProgressSink;
pub use context::{ConvertError, Converter};

/// Full loose-XFL export result.
#[derive(Debug)]
pub struct XflExport {
    /// DOMDocument model.
    pub document: DomDocument,
    /// Library symbols in conversion order.
    pub symbols: Vec<(String, SymbolItem)>,
    /// Extra package files as
    /// `(package-relative path, bytes)`
    /// (`LIBRARY/...` media payloads and
    /// `bin/...` dat files).
    pub extra_files: Vec<(String, Vec<u8>)>,
    /// `PublishSettings.xml` text.
    pub publish_settings_xml: String,
    /// `META-INF/metadata.xml` payload when
    /// the SWF carries metadata.
    pub metadata_xml: Option<Vec<u8>>,
}

fn background_color(swf: &Swf) -> String {
    // Java swf.getBackgroundColor() (6366-6370:
    // SetBackgroundColorTag else "#ffffff").
    for tag in &swf.tags {
        if let ResolvedTag::SetBackgroundColor(bg) = tag {
            let c = &bg.background_color;
            return format!("#{:02X}{:02X}{:02X}", c.red, c.green, c.blue);
        }
    }
    "#ffffff".to_string()
}

fn document_class(swf: &Swf) -> Option<String> {
    swf.tags.iter().find_map(|tag| match tag {
        ResolvedTag::SymbolClass(sc) => sc
            .tags
            .iter()
            .zip(&sc.names)
            .find(|(id, _)| **id == 0)
            .map(|(_, name)| name.clone()),
        _ => None,
    })
}

/// Convert a SWF to a loose XFL export
/// (Java `convertSWF` loose path).
///
/// # Errors
/// [`ConvertError`] for invalid settings or
/// the FLA-version AS1/2 guard.
pub fn convert_swf(
    swf: &Swf,
    settings: XflExportSettings,
    fla_version: FlaVersion,
    base_name: &str,
) -> Result<XflExport, ConvertError> {
    convert_swf_with_progress(swf, settings, fla_version, base_name, None)
}

/// Convert a SWF to a loose XFL export with a
/// progress sink (`None` = silent, the
/// [`convert_swf`] behavior).
///
/// # Errors
/// [`ConvertError`] for invalid settings or
/// the FLA-version AS1/2 guard.
pub fn convert_swf_with_progress(
    swf: &Swf,
    settings: XflExportSettings,
    fla_version: FlaVersion,
    base_name: &str,
    progress: Option<std::sync::Arc<dyn XflProgressSink>>,
) -> Result<XflExport, ConvertError> {
    use crate::xfl::progress::XflPhase;
    if let Some(sink) = &progress {
        sink.phase(XflPhase::Fonts);
    }
    let mut converter = Converter::new(swf, settings, fla_version)?;
    converter.progress = progress;
    component_payload::apply_component_names(&mut converter, swf);
    // Library grouping (Java convertSWF:
    // supportsLibraryFolders + config flag;
    // port treats the config as enabled,
    // documented deviation: no user config).
    if fla_version.supports_library_folders() {
        apply_library_grouping(&mut converter);
    }
    let timestamp: i64 = 0;
    let fonts = font::convert_fonts(&mut converter);
    converter.progress_phase(XflPhase::Media);
    let media_items = library::convert_media_all(&mut converter, timestamp);
    let mut symbols = library::convert_symbols(&mut converter, timestamp);

    converter.progress_phase(XflPhase::Timelines);
    // Java convertTimelines restores morph
    // endings over the timeline tags first
    // (XFLConverter.java:4866).
    let main_tags = restore(swf, &swf.tags, &converter.morph_symbols);
    let main_timeline = build_timeline(swf, &main_tags, 0);
    let mut timelines =
        timeline::convert_timeline_scenes(&mut converter, &main_timeline, true, 0, None);
    component_payload::apply_initializer_parameters(
        &converter,
        &mut timelines,
        &mut symbols,
        swf.get_document_class().as_deref(),
    );

    let width = f64::from(swf.display_rect.x_max - swf.display_rect.x_min) / 20.0;
    let height = f64::from(swf.display_rect.y_max - swf.display_rect.y_min) / 20.0;
    let doc_raw = document_raw_attrs(fla_version);
    // Accessibility from the document class
    // script pack needs AbcIndexing (indexing
    // integration point, documented).
    let _ = document_class(swf);
    let folders = library::build_folders(&converter.folders, converter.has_import);
    let document = DomDocument {
        stage: Stage {
            width,
            height,
            background_color: background_color(swf),
            frame_rate: f64::from(swf.frame_rate),
            raw_attrs: RawAttrs::new(),
        },
        raw_attrs: doc_raw,
        folders,
        media: media_items,
        fonts,
        symbol_includes: symbol_include_paths(&symbols),
        timelines,
    };
    let publish = publish_settings::build_publish_settings(swf, fla_version, base_name);
    let publish_settings_xml = publish_settings_to_xml(&publish);
    let metadata_xml = swf.tags.iter().find_map(|tag| match tag {
        ResolvedTag::Metadata(m) if !m.xml_metadata.is_empty() => {
            Some(m.xml_metadata.clone().into_bytes())
        }
        _ => None,
    });
    converter.progress_phase(XflPhase::Scripts);
    let extra_files = collect_extra_files(&converter, swf);
    Ok(XflExport {
        document,
        symbols,
        extra_files,
        publish_settings_xml,
        metadata_xml,
    })
}

/// Library grouping phase of
/// [`convert_swf_with_progress`] (Java `convertSWF`
/// folder grouping).
fn apply_library_grouping(converter: &mut Converter<'_>) {
    let mut grouping = CharacterLibraryNames::new(converter.folders.clone(), &converter.names);
    let morph_ids = converter.morph_multi_usage.clone();
    let chars: Vec<(i32, GroupKindTags)> = converter
        .character_ids()
        .iter()
        .map(|id| {
            let kind = converter
                .swf
                .get_character(*id)
                .map_or(GroupKindTags::Other, character::group_kind);
            (*id, kind)
        })
        .collect();
    let non_library: Vec<i32> = converter.non_library_shapes.iter().copied().collect();
    grouping.group_characters(&chars, &mut converter.names, &non_library, &morph_ids);
    converter.folders = grouping.folders().clone();
}

/// `DomDocument` root attributes of
/// [`convert_swf_with_progress`].
fn document_raw_attrs(fla_version: FlaVersion) -> RawAttrs {
    let xfl_version = if fla_version.cfb_fla_version().is_some() && fla_version != FlaVersion::Cc {
        "2.0"
    } else {
        fla_version.xfl_version().unwrap_or("2.0")
    };
    let mut doc_raw = RawAttrs::new();
    for (name, value) in [
        ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        ("xmlns", "http://ns.adobe.com/xfl/2008/"),
        ("currentTimeline", "1"),
        ("xflVersion", xfl_version),
        ("creatorInfo", "JPEXS Free Flash Decompiler"),
        ("platform", "Windows"),
        ("versionInfo", "Saved by JPEXS Free Flash Decompiler"),
        ("majorVersion", "1.0"),
        ("buildNumber", ""),
        ("nextSceneIdentifier", "2"),
        ("playOptionsPlayLoop", "false"),
        ("playOptionsPlayPages", "false"),
        ("playOptionsPlayFrameActions", "false"),
        ("autoSaveHasPrompted", "true"),
    ] {
        doc_raw.insert(name.to_string(), value.to_string());
    }
    doc_raw
}

/// Package extra files: library media, bin dat files,
/// AS1/2 class scripts (`scripts/<path>.as`, S4), and
/// whole-SWF AS3 class scripts (`scripts/`, below).
fn collect_extra_files(converter: &Converter<'_>, swf: &Swf) -> Vec<(String, Vec<u8>)> {
    let mut extra_files: Vec<(String, Vec<u8>)> = Vec::new();
    for (name, bytes) in &converter.files {
        extra_files.push((format!("LIBRARY/{name}"), bytes.clone()));
    }
    for (name, bytes) in &converter.dat_files {
        extra_files.push((format!("bin/{name}"), bytes.clone()));
    }
    if converter.settings.export_script {
        extra_files.extend(script_instance::as2_class_scripts(
            swf,
            &converter.as2_components.bundled,
            converter.settings.action_deobfuscation_mode(),
        ));
    }
    if converter.is_as3 && converter.settings.export_script {
        extra_files.extend(as3_class_scripts(swf, &converter.settings));
    }
    extra_files
}

/// Whole-SWF AS3 class export into `scripts/`
/// (Java `XFLConverter.java:6823-6843`: gated on
/// `useAS3 && settings.exportScript`; settings ctor
/// mapped with config defaults —
/// `exportFlaAs3DisableScriptLayer=false` gives
/// `ignoreFrameScripts=true` (frame scripts live in
/// timelines), `linkAllClasses=false`).
/// Delegates to the landed `exportActionScript`
/// AS3 branch (`flash::exporters::script`).
fn as3_class_scripts(swf: &Swf, settings: &XflExportSettings) -> Vec<(String, Vec<u8>)> {
    use ffdec_avm2::exporters::script::as3_script_exporter::export_action_script;
    use ffdec_avm2::exporters::settings::script_export_settings::{
        ScriptExportFlags, ScriptExportSettings,
    };
    use ffdec_swf::exporters::modes::script_export_mode::ScriptExportMode;
    let mut script_settings = ScriptExportSettings::new(
        ScriptExportMode::As,
        ScriptExportFlags::IGNORE_FRAME_SCRIPTS
            | ScriptExportFlags::IGNORE_ACCESSIBILITY
            | ScriptExportFlags::EXPORT_EMBED_FLA_MODE,
        Some("/_assets/".to_string()),
    );
    script_settings.threads = settings.threads;
    script_settings.set_heuristic_local_names(settings.heuristic_local_names);
    script_settings.deobfuscation_level = settings.deobfuscation_level;
    export_action_script(swf, None, &script_settings)
        .into_iter()
        .map(|f| (format!("scripts/{}", f.file_name), f.data))
        .collect()
}

/// Authored-include convention (Flash XFL): complete
/// entry paths `LIBRARY/<href>.xml` (the flex-xfl
/// writer writes files at exactly those paths; the
/// reader resolve expects them).
fn symbol_include_paths(symbols: &[(String, SymbolItem)]) -> Vec<String> {
    symbols
        .iter()
        .map(|(href, _)| format!("LIBRARY/{href}.xml"))
        .collect()
}
