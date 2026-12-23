//! Collect the `[Embed]` extension's outputs into generate
//! records (split from `ash_resolve::records` in the
//! core split: this pass reads `ash_as3` embed state and the
//! adapters' `embed_source` helpers).

use ash_resolve::records::GenerateRecords;

use crate::adapters::embed_source::is_pbj_asset;
use crate::adapters::embed_source::is_unresolved_system_font;
use crate::adapters::embed_source::resolve_system_font;
use crate::adapters::embed_source::special_embed_source;
use crate::adapters::embed_source::system_font_embed_entries;
use crate::adapters::embed_source::system_font_family;
use ash_resolve::{CompilationUnit, GeneratedKind, UnitEmbed, UnitEmbedClass};

/// Collect the `[Embed]` extension's outputs (serial order:
/// skin deps, per-asset dep + row, generated-class deps) without
/// touching the unit; dedup reads the snapshot's embed classes.
pub fn collect_embed_records(
    unit: &CompilationUnit,
    embed: &crate::embed::EmbedExtension,
    records: &mut GenerateRecords,
) {
    // Sourceless skin embeds stage no asset, so record their link dep here.
    for skin in &embed.skin_classes {
        records.dep_kinded(skin, "i");
    }
    for asset in &embed.assets {
        // `systemFont` embeds stage only once the installed face
        // resolves to a file (see `embed_source::resolve_system_font`).
        if system_font_family(asset).is_some() {
            let Some(path) = resolve_system_font(asset) else {
                continue;
            };
            records.dep_kinded(&asset.asset_class, "e");
            records.embeds.push(UnitEmbed {
                class_name: ash_ids::QName::parse_any(&asset.asset_class),
                args: system_font_embed_entries(asset, &path),
            });
            continue;
        }
        records.dep_kinded(&asset.asset_class, "e");
        // PBJ additionalAssets sibling (ByteArray) dep.
        if is_pbj_asset(asset) {
            records.dep(&format!("{}ByteArray", asset.asset_class));
        }
        records.embeds.push(UnitEmbed {
            class_name: ash_ids::QName::parse_any(&asset.asset_class),
            args: asset
                .embed_map
                .iter()
                .map(|(k, v)| (ash_ids::Symbol::intern(k), v.clone()))
                .collect(),
        });
    }
    for (qname, code) in &embed.generated {
        if is_unresolved_system_font(embed, qname) {
            continue;
        }
        // Java links each generated subclass from the referencing unit
        // (SkinTranscoder.java:77 → `EmbedExtension` dep), so the host
        // depends on the synthetic class even without a staged asset.
        records.dep(qname);
        let parsed = ash_ids::QName::parse_any(qname);
        let known = unit.assets.embed_classes.iter().any(|c| c.qname == parsed)
            || records.embed_classes.iter().any(|c| c.qname == parsed);
        if !known {
            // Bare `{` default-package classes need the `package` keyword.
            let code = match code.strip_prefix('{') {
                Some(rest) => format!("package {{{rest}"),
                None => code.clone(),
            };
            // Whole-SWF/XML transcoders bake content into the carrier here.
            let code = special_embed_source(unit, embed, qname, &code).unwrap_or(code);
            // Creation-site role from the resolved asset (CSS/font
            // carriers vs plain assets); generated siblings without
            // an asset row (skin subclasses, PBJ ByteArray) are plain.
            let kind = embed
                .assets
                .iter()
                .find(|asset| &asset.asset_class == qname)
                .map_or(GeneratedKind::EmbedAsset, |asset| {
                    if asset.css_embed {
                        GeneratedKind::CssEmbedAsset
                    } else if asset.font_embed {
                        GeneratedKind::FontEmbedAsset
                    } else {
                        GeneratedKind::EmbedAsset
                    }
                });
            records.embed_classes.push(UnitEmbedClass {
                qname: ash_ids::QName::parse_any(qname),
                code,
                kind,
            });
        }
    }
}
