//! Multi-entry class metadata for FlexInit harvests: every `[Effect]`
//! trigger and every inheriting `[Style]` name a compiled class carries.
//!
//! Java populates a unit's `effectTriggers` in
//! `SyntaxTreeEvaluator.processEffectTriggerMetaData`
//! (`flex2/compiler/as3/SyntaxTreeEvaluator.java:584-600`, dispatched for
//! class definitions at `:235-238`) and its `styles` map in
//! `StyleEvaluator.processStyle` (`flex2/compiler/as3/StyleEvaluator.java:63-90`,
//! run for ABC units by `StyleExtension.parse1`,
//! `flex2/compiler/as3/StyleExtension.java:35-45`, registered for the ABC
//! compiler in `flex2/tools/WebTierAPI.java:286-287`). A style counts as
//! inheriting only when its `inherit` item is `"yes"`
//! (`flex2/compiler/css/Styles.java:114-118`).

use std::path::Path;

use crate::chains::ChainsError;
use crate::harvest::class_catalog_from_library_swf;

/// One `[Effect]` entry's `(trigger, event)` pair (Java
/// `processEffectTriggerMetaData`: trigger from the `name` item else the
/// first positional item, event from the `event` item else `""`).
#[must_use]
pub fn effect_trigger_from_items(
    items: &[(Option<String>, Option<String>)],
) -> Option<(String, String)> {
    let named = |want: &str| {
        items
            .iter()
            .find(|(key, _)| key.as_deref() == Some(want))
            .and_then(|(_, value)| value.clone())
    };
    let trigger = named("name").or_else(|| items.first().and_then(|(_, value)| value.clone()))?;
    Some((trigger, named("event").unwrap_or_default()))
}

/// The inheriting style name of one `[Style]` entry (Java
/// `StyleEvaluator.processStyle` + `Styles.isInherit`): the `name` item
/// when `inherit="yes"`, else `None`.
#[must_use]
pub fn inheriting_style_from_items(items: &[(Option<String>, Option<String>)]) -> Option<String> {
    let named = |want: &str| {
        items
            .iter()
            .find(|(key, _)| key.as_deref() == Some(want))
            .and_then(|(_, value)| value.clone())
    };
    if named("inherit").as_deref() != Some("yes") {
        return None;
    }
    named("name")
}

/// `(class, trigger, event)` for every `[Effect]` entry in one
/// `library.swf` image, in ABC encounter order.
#[must_use]
pub fn class_effect_triggers_from_library_swf(swf_bytes: &[u8]) -> Vec<EffectTriggerEntry> {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    let mut out = Vec::new();
    for (class, name, items) in catalog.script_metadata() {
        if name == "Effect"
            && let Some((trigger, event)) = effect_trigger_from_items(items)
        {
            out.push((class.clone(), trigger, event));
        }
    }
    out
}

/// `(class, style name)` for every inheriting `[Style]` entry in one
/// `library.swf` image, in ABC encounter order.
#[must_use]
pub fn class_inheriting_styles_from_library_swf(swf_bytes: &[u8]) -> Vec<(String, String)> {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    let mut out = Vec::new();
    for (class, name, items) in catalog.script_metadata() {
        if name == "Style"
            && let Some(style) = inheriting_style_from_items(items)
        {
            out.push((class.clone(), style));
        }
    }
    out
}

/// `(class, trigger, event)` rows of [`class_effect_triggers_from_library_swf`].
pub type EffectTriggerEntry = (String, String, String);

/// The `(name, inheriting)` pair of one `[Style]` entry (Java
/// `StyleEvaluator.processStyle` + `Styles.isInherit`): the `name`
/// item when present, inheriting iff `inherit="yes"`. Entries
/// without a `name` item yield `None` (the evaluator errors and
/// registers nothing usable under a null key).
#[must_use]
pub fn style_from_items(items: &[(Option<String>, Option<String>)]) -> Option<(String, bool)> {
    let named = |want: &str| {
        items
            .iter()
            .find(|(key, _)| key.as_deref() == Some(want))
            .and_then(|(_, value)| value.clone())
    };
    let name = named("name")?;
    Some((name, named("inherit").as_deref() == Some("yes")))
}

/// `(class, style name, inheriting)` for every `[Style]` entry in one
/// `library.swf` image, in ABC encounter order — the full per-class
/// declaration sequence Java's `Styles.addStyle` consumes
/// (`StyleEvaluator.java:86-98`), inheriting and non-inheriting alike.
#[must_use]
pub fn class_styles_from_library_swf(swf_bytes: &[u8]) -> Vec<(String, String, bool)> {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    let mut out = Vec::new();
    for (class, name, items) in catalog.script_metadata() {
        if name == "Style"
            && let Some((style, inheriting)) = style_from_items(items)
        {
            out.push((class.clone(), style, inheriting));
        }
    }
    out
}

fn entries_from_swc(
    path: &Path,
    read: fn(&[u8]) -> Vec<EffectTriggerEntry>,
) -> Result<Vec<EffectTriggerEntry>, ChainsError> {
    let archive = crate::SwcArchive::open(path).map_err(|err| ChainsError::Io(err.to_string()))?;
    let bytes = archive
        .library_bytes(crate::LIBRARY_SWF)
        .ok_or_else(|| ChainsError::Archive(format!("{}: no library.swf", path.display())))?;
    Ok(read(bytes))
}

/// [`class_effect_triggers_from_library_swf`] over a `.swc` file path.
pub fn class_effect_triggers_from_swc(path: &Path) -> Result<Vec<EffectTriggerEntry>, ChainsError> {
    entries_from_swc(path, class_effect_triggers_from_library_swf)
}

/// [`class_styles_from_library_swf`] over a `.swc` path.
pub fn class_styles_from_swc(path: &Path) -> Result<Vec<(String, String, bool)>, ChainsError> {
    let archive = crate::SwcArchive::open(path).map_err(|err| ChainsError::Io(err.to_string()))?;
    let bytes = archive
        .library_bytes(crate::LIBRARY_SWF)
        .ok_or_else(|| ChainsError::Archive(format!("{}: no library.swf", path.display())))?;
    Ok(class_styles_from_library_swf(bytes))
}

/// [`class_inheriting_styles_from_library_swf`] over a `.swc` path.
pub fn class_inheriting_styles_from_swc(path: &Path) -> Result<Vec<(String, String)>, ChainsError> {
    let archive = crate::SwcArchive::open(path).map_err(|err| ChainsError::Io(err.to_string()))?;
    let bytes = archive
        .library_bytes(crate::LIBRARY_SWF)
        .ok_or_else(|| ChainsError::Archive(format!("{}: no library.swf", path.display())))?;
    Ok(class_inheriting_styles_from_library_swf(bytes))
}
