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

/// A unit's movie assets as linker assets: the FXG view it registers
/// (transcoded in the linker) and its `[Embed]` declarations, routed by MIME
/// relative to the unit's own source directory (`EmbedUtil.transcode`).
pub(super) fn unit_embeds(
    unit: &flex_compiler_core::CompilationUnit,
    source_path_dirs: &[std::path::PathBuf],
) -> Result<Vec<flex_linker::EmbedAsset>, String> {
    let mut assets: Vec<flex_linker::EmbedAsset> = unit
        .assets
        .assets
        .iter()
        .filter(|asset| asset.mime == flex_compiler_core::mime::FXG)
        .map(|asset| {
            // RichText wrapper classes ride `embed_classes`; the linker
            // binds each to its text sprite.
            let embed_pairs: Vec<(String, String)> = unit
                .assets
                .embed_classes
                .iter()
                .map(|c| (c.qname.to_string(), c.code.clone()))
                .collect();
            let text_wrappers =
                flex_linker::fxg_text_wrapper_names(&embed_pairs, &asset.class_name.to_string());
            flex_linker::EmbedAsset::new(
                &asset.class_name.to_string(),
                flex_linker::AssetKind::Fxg {
                    images: asset
                        .images
                        .iter()
                        .map(|image| {
                            (
                                image.source.to_string_lossy().into_owned(),
                                image.bytes.clone(),
                            )
                        })
                        .collect(),
                    text_wrappers,
                },
                asset.bytes.clone(),
            )
        })
        .collect();
    if !unit.assets.embeds.is_empty() {
        let base = std::path::Path::new(&unit.source_name)
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."));
        let specs: Vec<flex_linker::EmbedSpec> = unit
            .assets
            .embeds
            .iter()
            .map(|embed| flex_linker::EmbedSpec {
                class_name: embed.class_name.to_string(),
                args: embed
                    .args
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.clone()))
                    .collect(),
                positional: Vec::new(),
            })
            .collect();
        // `AtEmbed.resolveSource` chain (`EmbedUtil.java:60-72`):
        // the unit source's path root, then SourcePath directories.
        let root =
            flex_media::path_root_for(std::path::Path::new(&unit.source_name), source_path_dirs);
        let ctx =
            flex_media::EmbedResolveContext::with_roots(base, root.as_deref(), source_path_dirs);
        let resolved = flex_linker::collect_embed_assets_with_context(base, &specs, &ctx)
            .map_err(|e| e.to_string())?;
        // Reference `Assets` walk order, not declaration order (see
        // `unit_embeds::order_unit_embeds`).
        assets.extend(order_unit_embeds(&resolved));
    }
    Ok(assets)
}
