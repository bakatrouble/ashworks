//! Publish-settings wiring for document lowering: the active
//! profile's JPEG quality defaults bitmap registration, and
//! settings whose byte effect has no owner at tag level gate
//! the document loudly (see `publish_gate`).

use crate::xfl_sprite::Lowerer;

impl Lowerer<'_> {
    /// Supply parsed `PublishSettings.xml` (active profile):
    /// its JPEG `Quality` becomes the default for bitmaps
    /// without a per-item quality at `document_tags`
    /// registration. Header-owned settings (compression,
    /// target version) are not decided at tag level — the
    /// linker writes the SWF header — so they are preserved
    /// in the model and ignored here; authoring-only formats
    /// (HTML/projector/etc.) likewise. Settings whose byte
    /// effect has no owner here gate the document in
    /// `publish_gate` (see module docs there).
    #[must_use]
    pub fn with_publish_settings(mut self, settings: flex_xfl::PublishSettings) -> Self {
        self.publish_settings = Some(settings);
        self
    }

    /// Publish-profile gates: an authored SWF-disabled format,
    /// trace omission, sound override, or invalid Quality
    /// would change output bytes with no lowering owner here,
    /// so the document gates loudly instead of ignoring them.
    pub(crate) fn publish_gate(&self) -> Option<()> {
        let Some(active) = self.publish_settings.as_ref().and_then(|s| s.active()) else {
            return Some(());
        };
        if active
            .format
            .as_ref()
            .is_some_and(|f| f.flash_enabled == Some(false))
        {
            return None;
        }
        if let Some(flash) = &active.flash {
            if flash.omit_trace_actions || flash.override_sounds {
                return None;
            }
            if flash.quality.is_none() && flash.raw.contains_key("Quality") {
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
    package: &flex_xfl::XflPackage,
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
