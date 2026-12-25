//! Publish-settings wiring for document lowering: the active
//! profile's JPEG quality defaults bitmap registration,
//! header-owned compression/version derive for the linker
//! (`publish_header_options`), and settings whose byte
//! effect has no owner gate the document loudly (see
//! `publish_gate`).

use crate::xfl_sprite::Lowerer;

/// Header-owned publish choices derived from the active
/// profile for the linker's SWF header: `compress` stays
/// `None` when unauthored (linker config default applies),
/// `lzma` is the authored `CompressionType` (effective only
/// when compression is on), `version` is the exact target
/// SWF version byte when authored.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PublishHeaderOptions {
    pub compress: Option<bool>,
    pub lzma: bool,
    pub version: Option<u8>,
}

/// First malformed or unusable authored publish property of
/// the active flash profile (`None` = all usable). Names the
/// `PublishSettings.xml` key and why it gates.
#[must_use]
pub fn publish_flash_problem(flash: &ash_xfl::PublishFlashProps) -> Option<String> {
    let malformed = |key: &str, parsed: bool| {
        (!parsed && flash.raw.contains_key(key)).then(|| {
            format!(
                "PublishSettings.xml: {key}='{}' is not a valid value",
                flash.raw.get(key).map_or("", String::as_str)
            )
        })
    };
    malformed("CompressMovie", flash.compress_movie.is_some())
        .or_else(|| malformed("CompressionType", flash.compression_type.is_some()))
        .or_else(|| malformed("OmitTraceActions", flash.omit_trace_actions.is_some()))
        .or_else(|| malformed("Quality", flash.quality.is_some()))
        .or_else(
            || match (flash.version, flash.raw.contains_key("Version")) {
                (Some(v @ (0 | 256..)), _) => Some(format!(
                    "PublishSettings.xml: Version={v} is outside the SWF version range 1..=255"
                )),
                (None, true) => Some(format!(
                    "PublishSettings.xml: Version='{}' is not a number",
                    flash.raw.get("Version").map_or("", String::as_str)
                )),
                _ => None,
            },
        )
        .or_else(|| malformed("AS3Strict", flash.as3_strict.is_some()))
        .or_else(|| malformed("AS3Optimize", flash.as3_optimize.is_some()))
}

/// Derive header options from one flash section; `None`
/// gates present-but-unusable authored values (malformed
/// CompressMovie/CompressionType/Version text, version 0
/// or >255) instead of silently dropping them.
fn flash_header_options(flash: &ash_xfl::PublishFlashProps) -> Option<PublishHeaderOptions> {
    if flash.compress_movie.is_none() && flash.raw.contains_key("CompressMovie") {
        return None;
    }
    if flash.compression_type.is_none() && flash.raw.contains_key("CompressionType") {
        return None;
    }
    let version = match (flash.version, flash.raw.contains_key("Version")) {
        (Some(0 | 256..), _) | (None, true) => return None,
        (Some(v), _) => Some(v.clamp(0, 255) as u8),
        (None, false) => None,
    };
    Some(PublishHeaderOptions {
        compress: flash.compress_movie,
        lzma: flash.compression_type == Some(true),
        version,
    })
}

/// AS3 strict derivation (outer `None` gates a malformed
/// authored value; inner `None` = unauthored, caller keeps
/// its current strict setting).
#[expect(
    clippy::option_option,
    reason = "outer None gates malformed; inner None = unauthored"
)]
fn as3_strict_of(flash: &ash_xfl::PublishFlashProps) -> Option<Option<bool>> {
    if flash.as3_strict.is_none() && flash.raw.contains_key("AS3Strict") {
        return None;
    }
    Some(flash.as3_strict)
}

/// Derive the authored AS3 strict flag from the active
/// profile. `None` gates (malformed authored text).
#[must_use]
pub fn publish_as3_strict(settings: &ash_xfl::PublishSettings) -> Option<Option<bool>> {
    match settings.active().and_then(|p| p.flash.as_ref()) {
        Some(flash) => as3_strict_of(flash),
        None => Some(None),
    }
}

/// Optimize derivation (outer `None` gates a malformed
/// authored value; inner `None` = unauthored, caller keeps
/// its current optimizer selection).
#[expect(
    clippy::option_option,
    reason = "outer None gates malformed; inner None = unauthored"
)]
fn as3_optimize_of(flash: &ash_xfl::PublishFlashProps) -> Option<Option<bool>> {
    if flash.as3_optimize.is_none() && flash.raw.contains_key("AS3Optimize") {
        return None;
    }
    Some(flash.as3_optimize)
}

/// Derive the authored AS3 optimize flag from the active
/// profile. `None` gates (malformed authored text).
#[must_use]
pub fn publish_as3_optimize(settings: &ash_xfl::PublishSettings) -> Option<Option<bool>> {
    match settings.active().and_then(|p| p.flash.as_ref()) {
        Some(flash) => as3_optimize_of(flash),
        None => Some(None),
    }
}

/// Omit-trace derivation (outer `None` gates a malformed
/// authored value; inner `None` = unauthored, caller keeps
/// its current omission behavior).
#[expect(
    clippy::option_option,
    reason = "outer None gates malformed; inner None = unauthored"
)]
fn omit_trace_of(flash: &ash_xfl::PublishFlashProps) -> Option<Option<bool>> {
    if flash.omit_trace_actions.is_none() && flash.raw.contains_key("OmitTraceActions") {
        return None;
    }
    Some(flash.omit_trace_actions)
}

/// Derive the authored omit-trace flag from the active
/// profile. `None` gates (malformed authored text). The
/// downstream timeline generator owns stripping proven-
/// global statement `trace(...)` calls; this derivation
/// only forwards the authored choice.
#[must_use]
pub fn publish_omit_trace(settings: &ash_xfl::PublishSettings) -> Option<Option<bool>> {
    match settings.active().and_then(|p| p.flash.as_ref()) {
        Some(flash) => omit_trace_of(flash),
        None => Some(None),
    }
}

/// Derive header options from the active publish profile;
/// `None` gates (see `flash_header_options`). No active
/// profile or flash section yields untouched defaults.
#[must_use]
pub fn publish_header_options(settings: &ash_xfl::PublishSettings) -> Option<PublishHeaderOptions> {
    match settings.active().and_then(|p| p.flash.as_ref()) {
        Some(flash) => flash_header_options(flash),
        None => Some(PublishHeaderOptions::default()),
    }
}

impl<'a> Lowerer<'a> {
    /// Supply parsed `PublishSettings.xml` (active profile):
    /// its JPEG `Quality` becomes the default for bitmaps
    /// without a per-item quality at `document_tags`
    /// registration. Header-owned settings (compression,
    /// target version) are derived for the linker via
    /// `publish_header_options` and not decided at tag
    /// level; authoring-only formats (HTML/projector/etc.)
    /// likewise. Settings whose byte effect has no owner
    /// here gate the document in `publish_gate`.
    #[must_use]
    pub fn with_publish_settings(mut self, settings: ash_xfl::PublishSettings) -> Self {
        self.publish_settings = Some(settings);
        self
    }

    /// Declare the authored `DocumentClass` adapter-owned: the
    /// driver compiles it from `scripts/*.as` as the root unit,
    /// so lowering generates no `MainTimeline` twin and the
    /// publish gate accepts the override (any other authored
    /// class still gates).
    #[must_use]
    pub fn with_authored_document_class(mut self, class_name: String) -> Self {
        self.authored_document_class = Some(class_name);
        self
    }

    /// Publish-profile gates: an authored SWF-disabled format,
    /// sound override, or invalid Quality would change output
    /// bytes with no lowering owner here, so the document
    /// gates loudly instead of ignoring them. Trace omission
    /// has a downstream owner (timeline ABC generation strips
    /// proven-global statement `trace(...)` calls), so authored
    /// `OmitTraceActions=1` does not gate here; malformed
    /// authored text still gates.
    pub(crate) fn publish_gate(&mut self, document: &'a ash_xfl::DomDocument) -> Option<()> {
        // Register document library fonts by item name:
        // dynamic faces matching one publish embedded.
        self.library_fonts = document
            .fonts
            .iter()
            .filter_map(|font| font.name.clone().map(|name| (name, font)))
            .collect();
        // Stage/document-level scale grids have no character
        // to bind to (see xfl_scale_grid).
        if crate::xfl_scale_grid::document_scale_grid_gated(document) {
            self.note_gate(
                "DOMDocument/stage carries a scale-grid attribute with no character to bind it to"
                    .to_string(),
            );
            return None;
        }
        let Some(active) = self.publish_settings.as_ref().and_then(|s| s.active()) else {
            return Some(());
        };
        if active
            .format
            .as_ref()
            .is_some_and(|f| f.flash_enabled == Some(false))
        {
            self.note_gate(
                "PublishSettings.xml: PublishFormatProperties/flash is 0 (SWF publishing disabled)"
                    .to_string(),
            );
            return None;
        }
        let Some(flash) = active.flash.clone() else {
            return Some(());
        };
        if flash.override_sounds {
            self.note_gate(
                "PublishSettings.xml: OverrideSounds=1 has no lowering owner".to_string(),
            );
            return None;
        }
        if let Some(problem) = publish_flash_problem(&flash) {
            self.note_gate(problem);
            return None;
        }
        // DocumentClass: the derived document class is
        // `<package>.MainTimeline`; an authored class
        // equal to it is a no-op, any other authored
        // class is a root override this lowering cannot
        // honor -> gate, unless the driver declared it
        // adapter-owned (`with_authored_document_class`:
        // the driver compiles that class from
        // `scripts/*.as` as the root unit). Unknown
        // package cannot verify a match -> gate.
        if let Some(authored) = &flash.document_class {
            let derived = match &self.authored_document_class {
                Some(override_qname) => Some(override_qname.clone()),
                None => self
                    .document_package
                    .as_deref()
                    .map(|pkg| format!("{pkg}.MainTimeline")),
            };
            if derived.as_deref() != Some(authored.as_str()) {
                self.note_gate(format!(
                    "PublishSettings.xml: DocumentClass '{authored}' differs from the derived '{}' and is not adapter-owned",
                    derived.as_deref().unwrap_or("<unknown package>.MainTimeline")
                ));
                return None;
            }
        }
        Some(())
    }

    /// JPEG default quality from the active publish profile
    /// (80 when absent/invalid — invalid authored text gated
    /// in `publish_gate` before registration).
    pub(crate) fn publish_default_quality(&self) -> u8 {
        self.publish_settings
            .as_ref()
            .and_then(|s| s.active())
            .and_then(|p| p.flash.as_ref())
            .and_then(|f| f.quality)
            .unwrap_or(80)
    }
}

/// Load `PublishSettings.xml` from `package` onto `lowerer`
/// (absent file leaves it unset; malformed XML gates).
pub(crate) fn apply_package_publish_settings<'a>(
    mut lowerer: Lowerer<'a>,
    package: &ash_xfl::XflPackage,
) -> Option<Lowerer<'a>> {
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            lowerer = lowerer.with_publish_settings(settings);
            Some(lowerer)
        }
        Ok(None) => Some(lowerer),
        Err(_) => None,
    }
}

/// Human-readable reason the active publish profile gates
/// (first malformed flash property); falls back to a generic
/// description when only a downstream derivation declined.
#[must_use]
pub fn publish_settings_problem(settings: &ash_xfl::PublishSettings) -> String {
    settings
        .active()
        .and_then(|profile| profile.flash.as_ref())
        .and_then(publish_flash_problem)
        .unwrap_or_else(|| "PublishSettings.xml: unusable publish header settings".to_string())
}
