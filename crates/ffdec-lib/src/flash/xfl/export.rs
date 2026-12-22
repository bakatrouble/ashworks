// SPDX-License-Identifier: LGPL-3.0-or-later
//! SWF -> XFL export entry points (Java
//! `XFLConverter.convertSWF` loose-XFL path;
//! see `super::converter`).

use std::path::Path;

use ash_xfl::XflError;
use ash_xfl::write::write_package_dir_with_files;
use ash_xfl::{DomDocument, RawAttrs, SymbolItem};

use crate::flash::swf::Swf;
use crate::flash::xfl::export_settings::XflExportSettings;
use crate::flash::xfl::fla_version::FlaVersion;

pub use super::converter::{ConvertError, XflExport, convert_swf, convert_swf_with_progress};
use crate::flash::xfl::progress::XflPhase;
use crate::flash::xfl::progress::XflProgressSink;

/// Export failure (conversion settings or
/// package I/O).
#[derive(Debug)]
pub enum ExportError {
    /// Converter rejection.
    Convert(ConvertError),
    /// Package write failure.
    Package(XflError),
}

impl core::fmt::Display for ExportError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Convert(e) => write!(f, "{e}"),
            Self::Package(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ExportError {}

impl From<ConvertError> for ExportError {
    fn from(error: ConvertError) -> Self {
        Self::Convert(error)
    }
}

impl From<XflError> for ExportError {
    fn from(error: XflError) -> Self {
        Self::Package(error)
    }
}

impl From<std::io::Error> for ExportError {
    fn from(error: std::io::Error) -> Self {
        Self::Package(XflError::Io(error))
    }
}

/// Exports a SWF to an XFL document model
/// plus library symbols (legacy infallible
/// entry: CS6 defaults, falling back to
/// MX2004 when the AS-version guard would
/// reject the default).
#[must_use]
pub fn export_document(swf: &Swf) -> (DomDocument, Vec<(String, SymbolItem)>) {
    let export = convert_swf(
        swf,
        XflExportSettings::default(),
        FlaVersion::Cs6,
        "Untitled",
    )
    .or_else(|_| {
        convert_swf(
            swf,
            XflExportSettings::default(),
            FlaVersion::Mx2004,
            "Untitled",
        )
    });
    match export {
        Ok(export) => (export.document, export.symbols),
        Err(_) => (
            DomDocument {
                stage: ash_xfl::Stage::default(),
                raw_attrs: RawAttrs::new(),
                folders: Vec::new(),
                media: Vec::new(),
                fonts: Vec::new(),
                symbol_includes: Vec::new(),
                timelines: Vec::new(),
            },
            Vec::new(),
        ),
    }
}

/// Exports a SWF to a loose XFL package
/// folder with explicit settings (Java
/// `convertSWF` loose path: `DOMDocument.xml`,
/// `PublishSettings.xml`, `LIBRARY/*`,
/// `bin/*`, `META-INF/metadata.xml`).
///
/// # Errors
/// [`ExportError`] on converter rejection or
/// I/O failure.
pub fn export_package_with(
    swf: &Swf,
    dir: &Path,
    settings: XflExportSettings,
    fla_version: FlaVersion,
    base_name: &str,
) -> Result<XflExport, ExportError> {
    export_package_with_progress(swf, dir, settings, fla_version, base_name, None)
}

/// Exports a SWF to a loose XFL package folder
/// with a progress sink (`None` =
/// silent, the [`export_package_with`]
/// behavior). The sink sees the `Writing`
/// phase for the package write.
///
/// # Errors
/// [`ExportError`] on converter rejection or
/// I/O failure.
pub fn export_package_with_progress(
    swf: &Swf,
    dir: &Path,
    settings: XflExportSettings,
    fla_version: FlaVersion,
    base_name: &str,
    progress: Option<&std::sync::Arc<dyn XflProgressSink>>,
) -> Result<XflExport, ExportError> {
    let export =
        convert_swf_with_progress(swf, settings, fla_version, base_name, progress.cloned())?;
    if let Some(sink) = progress {
        sink.phase(XflPhase::Writing);
    }
    write_package_dir_with_files(dir, &export.document, &export.symbols, &export.extra_files)?;
    std::fs::write(
        dir.join("PublishSettings.xml"),
        &export.publish_settings_xml,
    )?;
    if let Some(metadata) = &export.metadata_xml {
        let meta_dir = dir.join("META-INF");
        std::fs::create_dir_all(&meta_dir)?;
        std::fs::write(meta_dir.join("metadata.xml"), metadata)?;
    }
    Ok(export)
}

/// Exports a SWF to a loose XFL package
/// folder (legacy entry with CS6 defaults).
///
/// # Errors
/// [`ExportError`] on converter rejection or
/// I/O failure.
pub fn export_package(swf: &Swf, dir: &Path) -> Result<(), ExportError> {
    match export_package_with(
        swf,
        dir,
        XflExportSettings::default(),
        FlaVersion::Cs6,
        "Untitled",
    ) {
        Ok(_) => Ok(()),
        Err(ExportError::Convert(ConvertError::FlaVersionNoAs12 { .. })) => {
            // Legacy infallible-style entry: fall
            // back to MX2004 (min AS 2) as in
            // `export_document`.
            export_package_with(
                swf,
                dir,
                XflExportSettings::default(),
                FlaVersion::Mx2004,
                "Untitled",
            )
            .map(|_| ())
        }
        Err(error) => Err(error),
    }
}
