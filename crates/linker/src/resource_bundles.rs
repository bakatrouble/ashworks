//! `[ResourceBundle]` report edges (`flex2.compiler.as3.SyntaxTreeEvaluator`
//! + `CompilerAPI.checkResourceBundles` + `CULinkable`).
//!
//! Java map: a class carrying `[ResourceBundle("core")]` metadata records the
//! bundle name in `unit.resourceBundleHistory`; `checkResourceBundles`
//! resolves each name per locale to the compiled `en_US$core_properties`
//! class and stores it in `unit.resourceBundles`; `CULinkable` unions those
//! into the script's `<dep/>` set. The information lives in the ABC
//! metadata pool — not in `catalog.xml` (verified: the shipped
//! `framework.swc` catalog entry for `mx.core:UIComponent` carries zero
//! `en_US` deps while the reference report shows
//! `en_US$core_properties` + `en_US$skins_properties`, exactly the two
//! `[ResourceBundle]` metadata values on `UIComponent.as`).
//!
//! [`resource_bundle_names`] decodes a linked script's ABC through
//! the unified model and returns the `ResourceBundle` values.
//! The caller maps them per locale with [`resource_bundle_id`].
//!
//! Gap (open, not hidden): the compiled `<locale>$<bundle>_properties`
//! classes themselves are emitted by the `I18n` compiler slot from the
//! locale `.properties` files — driver work outside this crate — so the
//! scripts they would define are not linked yet. The edges are recorded
//! anyway (exactly like the reference, which always links both sides);
//! [`is_resource_bundle_id`] marks them so dep pruning keeps them instead
//! of dropping them as orphan edges.

/// Report dep id for one compiled resource-bundle class:
/// `<locale>$<bundle>_properties` (e.g. `en_US$core_properties`).
#[must_use]
pub fn resource_bundle_id(locale: &str, bundle: &str) -> String {
    format!("{locale}${bundle}_properties")
}

/// `true` for compiled resource-bundle class ids
/// (`<locale>$<bundle>_properties`: contains `$`, ends with `_properties`).
#[must_use]
pub fn is_resource_bundle_id(id: &str) -> bool {
    id.contains('$') && id.ends_with("_properties")
}

/// `ResourceBundle` metadata values carried by one ABC image.
///
/// Decodes the file with the unified [`ash_abc_core::model`] reader and
/// returns every `ResourceBundle` metadata value string (e.g.
/// `core`, `skins`). Sorted and deduped. Any decode failure yields
/// no names (conservative: fewer dep edges, never a crash on
/// third-party ABCs).
#[must_use]
pub fn resource_bundle_names(abc: &[u8]) -> Vec<String> {
    let Ok(file) = ash_abc_core::model::decode(abc) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in &file.metadata {
        let Some(name) = file.pool.string(entry.name).and_then(Result::ok) else {
            continue;
        };
        if name != "ResourceBundle" {
            continue;
        }
        for value in &entry.values {
            if let Some(Ok(bundle)) = file.pool.string(*value) {
                out.push(bundle.to_string());
            }
            if out.len() > 1024 {
                break;
            }
        }
        if out.len() > 1024 {
            break;
        }
    }
    out.sort();
    out.dedup();
    out
}
