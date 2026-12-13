//! Per-unit embed asset ordering for `movie_emit::unit_embeds`.

/// Order one unit's resolved embeds into reference `Assets` iteration
/// order. CSS embeds (`_class_embed_css_*`) reach `Assets` through the
/// style `HashSet<AtEmbed>` + `class2params` maps first (see
/// `flex_linker::css_embed_asset_order`); other embeds keep the plain
/// class-name bucket walk. Each group's block takes the slot of its
/// first member (style units carry CSS embeds only).
pub(super) fn order_unit_embeds(
    resolved: &[flex_linker::EmbedAsset],
) -> Vec<flex_linker::EmbedAsset> {
    let is_css =
        |asset: &flex_linker::EmbedAsset| asset.class_name.starts_with("_class_embed_css_");
    let css_assets: Vec<flex_linker::EmbedAsset> = resolved
        .iter()
        .filter(|asset| is_css(asset))
        .cloned()
        .collect();
    let css_keys: Vec<String> = css_assets.iter().map(|a| a.class_name.clone()).collect();
    let css_ordered: Vec<flex_linker::EmbedAsset> = flex_linker::css_embed_asset_order(&css_keys)
        .into_iter()
        .map(|i| css_assets[i].clone())
        .collect();
    let other_assets: Vec<flex_linker::EmbedAsset> = resolved
        .iter()
        .filter(|asset| !is_css(asset))
        .cloned()
        .collect();
    let other_keys: Vec<String> = other_assets.iter().map(|a| a.class_name.clone()).collect();
    let other_ordered: Vec<flex_linker::EmbedAsset> = flex_linker::symbol_class_order(&other_keys)
        .into_iter()
        .map(|i| other_assets[i].clone())
        .collect();
    let mut ordered = Vec::with_capacity(resolved.len());
    let mut css_block = Some(css_ordered);
    let mut other_block = Some(other_ordered);
    for asset in resolved {
        if is_css(asset) {
            if let Some(block) = css_block.take() {
                ordered.extend(block);
            }
        } else if let Some(block) = other_block.take() {
            ordered.extend(block);
        }
    }
    ordered
}
