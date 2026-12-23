//! `_Styles` unit batch entry (split from `harvest`).

use super::PreLinkConfig;
use super::batch::GeneratedBatch;
use crate::codegen::{self, StylesData};
use ash_resolve::GeneratedKind;

/// `_<Class>_Styles` unit: the generated body (linked SWCs' `defaults.css`
/// StyleDef port, with its embed classes) when available, else the
/// hermetic stub. Shared by MXML and stylesheet roots. MXML batches
/// (`mxml_root = true`) name the source inside the generated
/// directory when `-keep-generated-actionscript` set one
/// (`StylesContainer.java:753-775` over the canonical directory
/// `ToolsConfiguration.java:240-265` sets only under that flag);
/// stylesheet batches keep the bare name.
pub(super) fn push_styles_unit(
    config: &PreLinkConfig,
    styles_text: Option<codegen::StylesOutput>,
    class: &str,
    mxml_root: bool,
    batch: &mut GeneratedBatch,
) {
    let styles = codegen::styles_class(class);
    let styles_output = styles_text.map(|body| {
        for embed in body.embed_classes {
            let entry = (
                format!("{}.as", embed.name),
                embed.code,
                false,
                GeneratedKind::CssEmbedAsset,
            );
            batch.push(entry);
        }
        body.code
    });
    let styles_code = styles_output.unwrap_or_else(|| {
        codegen::emit_styles(&StylesData {
            class_name: styles.clone(),
            embeds: Vec::new(),
            inheriting_styles: config.inheriting_styles.clone(),
        })
    });
    let file_name = format!("{styles}.as");
    let link_name = match (mxml_root, &config.generated_dir) {
        (true, Some(dir)) if config.keep_generated => std::path::absolute(dir.join(&file_name))
            .unwrap_or_else(|_| dir.join(&file_name))
            .to_string_lossy()
            .into_owned(),
        _ => file_name,
    };
    batch.push((link_name, styles_code, false, GeneratedKind::Styles));
}
