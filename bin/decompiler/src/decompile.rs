// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ffdec decompile` (SWF -> loose XFL project via
//! `flash::xfl::export::export_package_with`, default
//! settings; CS6 with the MX2004 fallback for AS1/2
//! SWFs, mirroring `export_package`) and `ffdec
//! export-as3` (whole-SWF `.as` export via
//! `flash::exporters::script::as3_script_exporter`,
//! files written under the output directory).
//!
//! Both the SWF load (tag resolution via
//! `Swf::from_bytes_with_threads`) and the
//! converter/exporter phases honor the shared
//! `--threads` flag through the settings seams
//! (`ScriptExportSettings.threads` /
//! `XflExportSettings.threads`: 0 = available parallelism
//! all available cores, 1 = sequential): exporter pack renders
//! and converter AS3 pack/frame-script renders run on
//! the parallel batch seams with sequential-identical
//! outputs. Exit codes: `0` success, `1` converter /
//! parse / panic failure, `2` I/O failure.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Component, Path};
use std::process::ExitCode;

use ffdec_lib::flash::abc::avm2::deobfuscation::DeobfuscationLevel;
use ffdec_lib::flash::exporters::modes::script_export_mode::ScriptExportMode;
use ffdec_lib::flash::exporters::script::as3_script_exporter::export_action_script;
use ffdec_lib::flash::exporters::settings::script_export_settings::{
    ScriptExportFlags, ScriptExportSettings,
};
use ffdec_lib::flash::identifiers_deobfuscation::swf_rename::{
    IdentifierRenameMode, RenameReport, rename_swf_identifiers,
};
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::xfl::converter::ConvertError;
use ffdec_lib::flash::xfl::export::{ExportError, export_package_with_progress};
use ffdec_lib::flash::xfl::progress::{XflPhase, XflProgressSink};
use ffdec_lib::flash::xfl::{FlaVersion, XflExportSettings};

use crate::panic_message;

/// Reads and parses the input SWF. Read failures are
/// exit 2, parse failures and panics exit 1.
fn load_swf(
    swf_path: &Path,
    threads: usize,
    stderr: &mut dyn std::fmt::Write,
) -> Result<Swf, ExitCode> {
    let data = match std::fs::read(swf_path) {
        Ok(data) => data,
        Err(error) => {
            let _ = writeln!(stderr, "error: cannot read {}: {error}", swf_path.display());
            return Err(ExitCode::from(2));
        }
    };
    match catch_unwind(AssertUnwindSafe(|| {
        Swf::from_bytes_with_threads(&data, threads)
    })) {
        Ok(Ok(swf)) => Ok(swf),
        Ok(Err(error)) => {
            let _ = writeln!(
                stderr,
                "error: cannot parse {}: {error}",
                swf_path.display()
            );
            Err(ExitCode::from(1))
        }
        Err(payload) => {
            let _ = writeln!(
                stderr,
                "error: cannot parse {}: panic: {}",
                swf_path.display(),
                panic_message(&payload)
            );
            Err(ExitCode::from(1))
        }
    }
}

/// Applies the opt-in identifier rename to a
/// freshly loaded SWF and writes the rename-map
/// report when requested. `--rename-map`
/// without `--rename-identifiers` is a usage
/// error (exit 2).
fn apply_rename(
    swf: &mut Swf,
    mode: Option<IdentifierRenameMode>,
    rename_map: Option<&Path>,
    stderr: &mut dyn std::fmt::Write,
) -> Result<(), ExitCode> {
    if rename_map.is_some() && mode.is_none() {
        let _ = writeln!(stderr, "error: --rename-map requires --rename-identifiers");
        return Err(ExitCode::from(2));
    }
    let Some(mode) = mode else {
        return Ok(());
    };
    let report: RenameReport = rename_swf_identifiers(swf, mode);
    if let Some(path) = rename_map {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
            && let Err(error) = std::fs::create_dir_all(parent)
        {
            let _ = writeln!(stderr, "error: cannot create {}: {error}", parent.display());
            return Err(ExitCode::from(2));
        }
        if let Err(error) = std::fs::write(path, report.to_json()) {
            let _ = writeln!(stderr, "error: cannot write {}: {error}", path.display());
            return Err(ExitCode::from(2));
        }
    }
    Ok(())
}

/// Runs `ffdec decompile`.
#[expect(
    clippy::too_many_arguments,
    reason = "mirrors the CLI flag set (threads/heuristic/deobfuscate/rename/verbose)"
)]
pub fn run_decompile(
    swf_path: &Path,
    output: &Path,
    threads: usize,
    heuristic_local_names: bool,
    deobfuscate: Option<DeobfuscationLevel>,
    rename_identifiers: Option<IdentifierRenameMode>,
    rename_map: Option<&Path>,
    verbose: bool,
    progress: bool,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let profile = crate::progress::profile_requested();
    let mode = crate::progress::resolve_mode(progress, profile);
    let state = std::sync::Arc::new(crate::progress::ProgressState::new());
    let sink: Option<std::sync::Arc<dyn XflProgressSink>> = if mode == crate::progress::Mode::Off {
        None
    } else {
        Some(state.clone())
    };
    let code = crate::progress::run_tracked(&state, mode, || {
        run_decompile_tracked(
            swf_path,
            output,
            threads,
            heuristic_local_names,
            deobfuscate,
            rename_identifiers,
            rename_map,
            verbose,
            &state,
            sink.clone(),
            stdout,
            stderr,
        )
    });
    if profile {
        for line in crate::progress::timing_lines(&state) {
            let _ = writeln!(stderr, "{line}");
        }
    }
    code
}

/// `run_decompile` body under the progress ticker
///: load phase, conversion with the
/// sink, package writing inside the export entry.
#[expect(
    clippy::too_many_arguments,
    reason = "mirrors the CLI flag set plus the progress sink"
)]
fn run_decompile_tracked(
    swf_path: &Path,
    output: &Path,
    threads: usize,
    heuristic_local_names: bool,
    deobfuscate: Option<DeobfuscationLevel>,
    rename_identifiers: Option<IdentifierRenameMode>,
    rename_map: Option<&Path>,
    verbose: bool,
    state: &std::sync::Arc<crate::progress::ProgressState>,
    sink: Option<std::sync::Arc<dyn XflProgressSink>>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    state.phase(XflPhase::Load);
    let mut swf = match load_swf(swf_path, threads, stderr) {
        Ok(swf) => swf,
        Err(code) => return code,
    };
    if let Err(code) = apply_rename(&mut swf, rename_identifiers, rename_map, stderr) {
        return code;
    }
    crate::warnings::emit_warnings(&crate::warnings::warnings_for_swf(&swf), verbose, stderr);
    let xfl_settings = XflExportSettings {
        threads,
        heuristic_local_names,
        deobfuscation_level: deobfuscate,
        ..Default::default()
    };
    let base_name = swf_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("Untitled")
        .to_string();
    let progress_arc = sink;
    let result = catch_unwind(AssertUnwindSafe(|| {
        export_package_with_progress(
            &swf,
            output,
            xfl_settings,
            FlaVersion::Cs6,
            &base_name,
            progress_arc.as_ref(),
        )
        .or_else(|error| match error {
            ExportError::Convert(ConvertError::FlaVersionNoAs12 { .. }) => {
                export_package_with_progress(
                    &swf,
                    output,
                    xfl_settings,
                    FlaVersion::Mx2004,
                    &base_name,
                    progress_arc.as_ref(),
                )
            }
            other => Err(other),
        })
    }));
    match result {
        Err(payload) => {
            let _ = writeln!(
                stderr,
                "error: decompile panicked: {}",
                panic_message(&payload)
            );
            ExitCode::from(1)
        }
        Ok(Err(ExportError::Convert(error))) => {
            let _ = writeln!(stderr, "error: {error}");
            ExitCode::from(1)
        }
        Ok(Err(ExportError::Package(error))) => {
            let _ = writeln!(stderr, "error: {error}");
            ExitCode::from(2)
        }
        Ok(Ok(export)) => {
            let _ = writeln!(
                stdout,
                "decompiled {} -> {} (timelines: {}, symbols: {})",
                swf_path.display(),
                output.display(),
                export.document.timelines.len(),
                export.symbols.len()
            );
            ExitCode::SUCCESS
        }
    }
}

/// Runs `ffdec export-as3`.
#[expect(
    clippy::too_many_arguments,
    reason = "mirrors the CLI flag set (threads/heuristic/deobfuscate/rename/export_embed/verbose)"
)]
pub fn run_export_as3(
    swf_path: &Path,
    output: &Path,
    threads: usize,
    heuristic_local_names: bool,
    export_embed: bool,
    deobfuscate: Option<DeobfuscationLevel>,
    rename_identifiers: Option<IdentifierRenameMode>,
    rename_map: Option<&Path>,
    verbose: bool,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let mut swf = match load_swf(swf_path, threads, stderr) {
        Ok(swf) => swf,
        Err(code) => return code,
    };
    if let Err(code) = apply_rename(&mut swf, rename_identifiers, rename_map, stderr) {
        return code;
    }
    crate::warnings::emit_warnings(&crate::warnings::warnings_for_swf(&swf), verbose, stderr);
    let mut script_settings = ScriptExportSettings::new(
        ScriptExportMode::As,
        ScriptExportFlags::INCLUDE_ALL_CLASSES,
        None,
    );
    script_settings.threads = threads;
    script_settings.set_heuristic_local_names(heuristic_local_names);
    script_settings.set_export_embed(export_embed);
    script_settings.deobfuscation_level = deobfuscate;
    let files = match catch_unwind(AssertUnwindSafe(|| {
        export_action_script(&swf, None, &script_settings)
    })) {
        Ok(files) => files,
        Err(payload) => {
            let _ = writeln!(
                stderr,
                "error: export panicked: {}",
                panic_message(&payload)
            );
            return ExitCode::from(1);
        }
    };
    if let Err(error) = std::fs::create_dir_all(output) {
        let _ = writeln!(stderr, "error: cannot create {}: {error}", output.display());
        return ExitCode::from(2);
    }
    let mut written = 0_usize;
    for file in &files {
        if file.file_name.is_empty() {
            continue;
        }
        let relative = Path::new(&file.file_name);
        if relative.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            let _ = writeln!(
                stderr,
                "error: refusing unsafe export path {}",
                file.file_name
            );
            return ExitCode::from(1);
        }
        let destination = output.join(relative);
        if let Some(parent) = destination.parent()
            && let Err(error) = std::fs::create_dir_all(parent)
        {
            let _ = writeln!(stderr, "error: cannot create {}: {error}", parent.display());
            return ExitCode::from(2);
        }
        match std::fs::write(&destination, &file.data) {
            Ok(()) => written += 1,
            Err(error) => {
                let _ = writeln!(
                    stderr,
                    "error: cannot write {}: {error}",
                    destination.display()
                );
                return ExitCode::from(2);
            }
        }
    }
    let _ = writeln!(
        stdout,
        "exported {written} AS3 file(s) to {}",
        output.display()
    );
    ExitCode::SUCCESS
}
