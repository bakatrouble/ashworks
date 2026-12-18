// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AS3ScriptExporter.java`
//! (`flash/exporters/script/AS3ScriptExporter.java`,
//! 763 lines; split into `mxml` (flex MXML
//! generation, :127-383) and `embedded` (embedded
//! asset export, :604-762) submodules) plus the AS3
//! branch of `SWF.exportActionScript`
//! (SWF.java:3447-3458).
//!
//! Documented substitutions (crate exporter
//! pattern): the Java `AbortRetryIgnoreHandler` /
//! `EventListener` / parallel `ExecutorService` /
//! export-timeout machinery is application-level IO
//! and progress plumbing; pack rendering runs
//! on the parallel batch seam (sequential fallback
//! per pack) and returns [`ExportedFile`] pairs
//! (relative file name + bytes) so the caller owns
//! IO. `Configuration.overwriteExistingFiles`
//! (skip-existing check in `ScriptPack.export`) is
//! likewise caller-side. Configuration stand-ins
//! at verified shipped defaults:
//! `ignoreCLikePackages=false`
//! (Configuration.java:555),
//! `_enableFlexExport=false` (:643) — flex main
//! class detection (`SWF.getFlexMainClass`,
//! SWF.java:6299) lands with a Configuration port,
//! so the MXML branch is unreachable at shipped
//! defaults (the generator itself is ported and
//! tested directly in `mxml`). The AS2 branch of
//! `SWF.exportActionScript` (`AS2ScriptExporter`)
//! consumes the ASMSource machinery and is not
//! part of this slice.
//!
//! `ScriptPack.appendTo` tails that need the SWF
//! (document-class include-all function, generated
//! namespace declarations, replacements comment —
//! ScriptPack.java:486-510) are appended here
//! after the pack render; the pack renderer in
//! `trait_convert::script_pack` is unchanged.
//! The `FFDecIncludeClasses.as` file is written
//! to disk by Java before the tasks run but is
//! not in the returned list; the port surfaces it
//! as the first [`ExportedFile`] since the caller
//! owns IO. Its directory segment keeps the
//! dotted document package literally (Java
//! `Path.resolve(documentPkg)`, :521).

pub mod embedded;
pub mod jobs;
pub mod mxml;

use std::collections::HashSet;
use std::fmt::Write as _;

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::traits::trait_convert::{
    ScriptPack, embed_lines_by_class, swf_metadata_line_by_class,
};
use crate::flash::exporters::exported_file::ExportedFile;
use crate::flash::exporters::settings::script_export_settings::ScriptExportSettings;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::graph::dotted_chain::DottedChain;
use jobs::{ExportJob, collect_export_jobs, pack_threads};

/// `Configuration.ignoreCLikePackages` shipped
/// default (Configuration.java:555-557).
const IGNORE_CLIKE_PACKAGES: bool = false;

/// Whether a tag satisfies the Java `SoundTag`
/// interface check used by the include-classes
/// scan (`instanceof SoundTag`, :434).
pub(crate) fn is_sound_tag(tag: &ResolvedTag) -> bool {
    matches!(tag, ResolvedTag::DefineSound(_))
}

/// Whether a tag satisfies the Java `ImageTag`
/// interface check (`instanceof ImageTag`, :435).
pub(crate) fn is_image_tag(tag: &ResolvedTag) -> bool {
    matches!(
        tag,
        ResolvedTag::DefineBits(_)
            | ResolvedTag::DefineBitsJpeg2(_)
            | ResolvedTag::DefineBitsJpeg3(_)
            | ResolvedTag::DefineBitsJpeg4(_)
            | ResolvedTag::DefineBitsLossless(_)
            | ResolvedTag::DefineBitsLossless2(_)
    )
}

/// Whether a tag satisfies the Java `FontTag`
/// interface check (`instanceof FontTag`, :436;
/// `DefineFont4` is the separate `Font4Tag`).
pub(crate) fn is_font_tag(tag: &ResolvedTag) -> bool {
    matches!(
        tag,
        ResolvedTag::DefineFont(_) | ResolvedTag::DefineFont2(_) | ResolvedTag::DefineFont3(_)
    )
}

/// Export ActionScript (Java `SWF.exportActionScript`,
/// SWF.java:3447-3458, AS3 branch): AS3 SWFs go to
/// [`export_action_script3`]; other SWFs return an
/// empty list here (the AS2 branch is a separate
/// seam, see module doc).
#[must_use]
pub fn export_action_script(
    swf: &Swf,
    as3scripts: Option<&[ScriptPack]>,
    export_settings: &ScriptExportSettings,
) -> Vec<ExportedFile> {
    if swf.is_as3() {
        export_action_script3(swf, as3scripts, export_settings)
    } else {
        Vec::new()
    }
}

/// Export AS3 scripts (Java
/// `AS3ScriptExporter.exportActionScript3`,
/// AS3ScriptExporter.java:397-602): job assembly
/// sequential, pack rendering on the parallel
/// batch (see `jobs`), output assembly in order.
/// `as3scripts` mirrors the Java parameter: `None`
/// exports every pack of the SWF (`getAS3Packs`).
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "single Java method port (exportActionScript3)"
)]
pub fn export_action_script3(
    swf: &Swf,
    as3scripts: Option<&[ScriptPack]>,
    export_settings: &ScriptExportSettings,
) -> Vec<ExportedFile> {
    let packs: Vec<ScriptPack> = match as3scripts {
        Some(packs) => packs.to_vec(),
        None => swf.get_as3_packs(),
    };
    let indexing = swf.abc_index();

    // Configuration._enableFlexExport shipped
    // default false (Configuration.java:643-646):
    // flexClass stays None (see module doc).
    let flex_class: Option<String> = None;
    let ignored_classes: Vec<String> = Vec::new();

    let document_class = swf.get_document_class();
    let mut effective_settings = export_settings.clone();

    let mut include_classes = String::new();
    let mut imports = String::new();
    let document_pkg = document_class.as_ref().map(|class| {
        DottedChain::parse_no_suffix(Some(class))
            .get_without_last()
            .to_printable_string(&mut HashSet::new(), Some(swf), true)
    });

    if document_class.is_some() {
        let scanned =
            embedded::scan_include_classes(swf, &packs, flex_class.as_deref(), &ignored_classes);
        imports = scanned.0;
        include_classes = scanned.1;
    }

    // Java :459-462: no sound/image/font classes ->
    // includeAllClasses off for this export.
    if include_classes.is_empty() {
        effective_settings.include_all_classes = false;
    }

    // Synthesized [Embed] header lines (Java
    // InstanceInfo.java:173-296 via TraitClass.java:257):
    // precomputed once for the pack renders below.
    let embed_lines = embed_lines_by_class(
        swf,
        &indexing,
        effective_settings
            .assets_dir
            .as_deref()
            .unwrap_or("/_assets/"),
        effective_settings.export_embed_fla_mode,
    );

    let mut ret: Vec<ExportedFile> = Vec::new();
    let mut single_buffer = String::new();

    let (jobs, render_packs) = collect_export_jobs(
        &packs,
        flex_class.as_deref(),
        &ignored_classes,
        &effective_settings,
        &indexing,
        swf,
    );

    // Pass 2 (parallel): render pack texts on the
    // batch pool (Java ExportPackTask pool,
    // AS3ScriptExporter.java:536-586). Outcomes are
    // index-ordered; assembly below stays in job
    // order. A failed outcome falls back to the
    // sequential render (identical panic behavior).
    let batch_settings =
        crate::flash::abc::types::traits::trait_convert::script_pack::BatchPackSettings {
            ignore_frame_scripts: effective_settings.ignore_frame_scripts,
            ignore_accessibility: effective_settings.ignore_accessibility,
            export_embed: effective_settings.export_embed,
            export_embed_fla_mode: effective_settings.export_embed_fla_mode,
            assets_dir: effective_settings.assets_dir.clone(),
            include_all_classes: effective_settings.include_all_classes,
            document_class: document_class.clone(),
            embed_lines: embed_lines.clone(),
            heuristic_local_names: effective_settings.heuristic_local_names,
            deobfuscation_level: effective_settings.deobfuscation_level,
        };
    // Indexed entry: SWF-wide index (same
    // construction as `indexing` above).
    let index_abcs = swf.abc_list();
    let outcomes =
        crate::flash::abc::types::traits::trait_convert::script_pack::to_source_packs_parallel_indexed(
            &render_packs,
            swf.version,
            pack_threads(&effective_settings),
            &batch_settings,
            &index_abcs,
        );

    // Pass 3: assemble outputs in job order.
    for job in jobs {
        match job {
            ExportJob::Mxml(file) => ret.push(file),
            ExportJob::Render {
                render_pos,
                pack_pos,
                file_name,
            } => {
                let text = match outcomes.get(render_pos) {
                    Some(outcome) if outcome.is_ok() => outcome.text.clone(),
                    _ => render_pack(
                        swf,
                        &indexing,
                        &packs[pack_pos],
                        &effective_settings,
                        document_class.as_deref(),
                        &embed_lines,
                    ),
                };
                match file_name {
                    Some(file_name) => ret.push(ExportedFile {
                        file_name,
                        data: text.into_bytes(),
                    }),
                    None => single_buffer.push_str(&text),
                }
            }
        }
    }

    if effective_settings.single_file {
        // Java streams every pack through the
        // caller-owned singleFileWriter and returns
        // null files; the port returns the joined
        // payload as one nameless file.
        ret.push(ExportedFile {
            file_name: String::new(),
            data: single_buffer.into_bytes(),
        });
    }

    if document_class.is_some()
        && !include_classes.is_empty()
        && effective_settings.include_all_classes
    {
        include_classes.push_str("   }\r\n}\r\n");
        let pkg = document_pkg.as_deref().unwrap_or("");
        let prepend = format!("package {pkg}\r\n{{\r\n{imports}\r\n");
        include_classes.insert_str(0, &prepend);
        let file_name = if pkg.is_empty() {
            "FFDecIncludeClasses.as".to_string()
        } else {
            format!("{pkg}/FFDecIncludeClasses.as")
        };
        ret.insert(
            0,
            ExportedFile {
                file_name,
                data: include_classes.into_bytes(),
            },
        );
    }

    if effective_settings.export_embed || effective_settings.export_embed_fla_mode {
        ret.extend(embedded::export_embedded_assets(
            swf,
            &packs,
            &effective_settings,
            &indexing,
        ));
    }

    ret
}

/// Render one pack to source text (Java
/// `ScriptPack.export` -> `toSource`:
/// ScriptPack.java:575-602, :512-560) plus the
/// SWF-bound appendTo tails (see module doc).
fn render_pack(
    swf: &Swf,
    indexing: &AbcIndexing,
    pack: &ScriptPack,
    settings: &ScriptExportSettings,
    document_class: Option<&str>,
    embed_lines: &std::collections::HashMap<String, Vec<String>>,
) -> String {
    let mut convert_data = ConvertData::new();
    convert_data.ignore_frame_scripts = settings.ignore_frame_scripts;
    convert_data.ignore_accessibility = settings.ignore_accessibility;
    convert_data.export_embed = settings.export_embed;
    convert_data.export_embed_fla_mode = settings.export_embed_fla_mode;
    convert_data.embed_lines.clone_from(embed_lines);
    convert_data.heuristic_local_names = settings.heuristic_local_names;
    convert_data.deobfuscation_mode = settings
        .deobfuscation_level
        .map_or(0, |level| level.level());
    // Synthesized [SWF(...)] document-class line
    // (TraitClass.java:220, :711-744; see convert_data.rs).
    convert_data
        .swf_metadata_lines
        .clone_from(&swf_metadata_line_by_class(swf));
    if let Some(assets_dir) = &settings.assets_dir {
        convert_data.assets_dir.clone_from(assets_dir);
    }
    let used: HashSet<String> = HashSet::new();
    let sinit_empty = pack.convert_pack(indexing, &mut convert_data, swf.version, &used);
    let mut writer = GraphTextWriter::new();
    pack.to_source_pack(
        &mut writer,
        indexing,
        &mut convert_data,
        swf.version,
        sinit_empty,
        &used,
    );

    let mut text = writer.to_string();

    // exportAllClasses tail (ScriptPack.java:486-493).
    if settings.include_all_classes
        && document_class.is_some_and(|doc| doc == pack.class_path_raw())
    {
        text.push_str("//Include all classes in the build\r\n");
        text.push_str("function __ffdec_include_classes():void { FFDecIncludeClasses; }");
    }

    // Generated namespaces tail (ScriptPack.java:494-501).
    let generated: Vec<(String, DottedChain)> = writer
        .generated_namespaces()
        .iter()
        .map(|(uri, chain)| (uri.clone(), chain.clone()))
        .collect();
    for (uri, chain) in generated {
        let _ = write!(
            text,
            "namespace {} = \"{}\";",
            chain.get_last(),
            crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string(&uri)
        );
        text.push('\n');
    }

    // Replacements comment (ScriptPack.java:502):
    // no-op at shipped defaults (empty used set /
    // autoDeobfuscateIdentifiers=false); kept as
    // the faithful seam.
    let mut replacements_writer = GraphTextWriter::new();
    crate::flash::identifiers_deobfuscation::print::write_current_script_replacements(
        &mut replacements_writer,
        &used,
        swf,
    );
    text.push_str(replacements_writer.as_str());

    text
}
