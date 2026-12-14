//! FXG generated-symbol bindings (split from `link::emit` for layout).
//!
//! Java `FXGSymbolClass.addAdditionalSymbolClass` records text wrappers
//! and advanced-graphics classes in generation order; each binds an
//! empty text sprite or a group sprite in the transcoded `DefineSprite`
//! display list (`FlexFXG2SWFTranscoder.java:368-452,555-652`).

use super::emit::EmitSinks;
use super::types::AssetKind;

/// Bind generated wrapper classes to their sprites: text wrappers to
/// the empty text sprites (in document order), advanced classes to
/// group sprites by group index. Text sprites also get a simple-name
/// `ExportAssets` entry (Java `createDefineSprite` className).
pub(super) fn bind_generated_symbols(
    sinks: &mut EmitSinks<'_, '_>,
    kind: &AssetKind,
    build: &flex_media::FxgSwf,
    text_ids: &[u16],
    group_ids: &[u16],
    asset_index: usize,
) {
    let AssetKind::Fxg {
        text_wrappers,
        advanced_classes,
        ..
    } = kind
    else {
        return;
    };
    for (name, text_id) in text_wrappers.iter().zip(text_ids.iter()) {
        sinks
            .extra_symbols
            .push((*text_id, name.clone(), asset_index));
        let simple = name.rsplit('.').next().unwrap_or(name.as_str());
        sinks.exports.push((*text_id, simple.to_string()));
    }
    for (name, class) in advanced_classes.iter().zip(build.advanced_classes.iter()) {
        if let Some(group_id) = group_ids.get(class.group_index) {
            sinks
                .extra_symbols
                .push((*group_id, name.clone(), asset_index));
        }
    }
}
