//! Class-level `[Embed]` staging (Java `EmbedEvaluator.evaluate`
//! `ClassDefinitionNode` branch, `EmbedEvaluator.java:230-272`):
//! transcoding an asset bound to the class itself, with no
//! generated subclass. Variable-level embeds generate a carrier
//! class (`EmbedClass.vm`, see [`super::emit`]); that carrier
//! carries `[ExcludeClass]` and its host variable already staged
//! the asset — Java never re-evaluates generated sources
//! (`EmbedEvaluator.java:433` attaches the asset info directly),
//! so `[ExcludeClass]` classes are skipped here.

use crate::ast::ClassDef;
use crate::passes::Diag;

use super::{DefineKind, EmbedAsset, emit};

/// Stage the asset for one class-level `[Embed]` on `class`, if any.
pub(super) fn collect_class_embed(
    ext: &mut super::EmbedExtension,
    class: &ClassDef,
    diags: &mut Vec<Diag>,
) {
    if class.has_metadata("ExcludeClass") {
        return;
    }
    let Some(meta) = class.metadata.iter().find(|m| m.id == "Embed") else {
        return;
    };
    let pkg = class.package.clone();
    let qualified = if pkg.is_empty() {
        class.name.clone()
    } else {
        format!("{pkg}.{}", class.name)
    };
    let mut embed_map: Vec<(String, String)> = vec![];
    let mut source: Option<String> = None;
    let mut symbol: Option<String> = None;
    for (k, val) in &meta.args {
        if k == "source" || k == "_resolvedSource" {
            let (s, sym) = emit::split_symbol(val);
            source = Some(s);
            symbol = sym;
        } else {
            if k == "flashType" || k == "flash-type" {
                diags.push(Diag::warn(format!(
                    "{}: [Embed] `{k}` is deprecated, use advancedAntiAliasing",
                    class.name
                )));
            }
            embed_map.push((k.clone(), val.clone()));
        }
    }
    for val in &meta.positional {
        if source.is_none() {
            let (s, sym) = emit::split_symbol(val);
            source = Some(s);
            symbol = sym;
        }
    }
    let Some(src) = source else {
        // Sourceless class embeds stage no file asset: `skinClass`
        // deps ride the parse1 skin collection, and a `systemFont`
        // embed stages its resolved face like the variable branch.
        if embed_map.iter().any(|(k, _)| k == "systemFont") {
            ext.assets.push(EmbedAsset {
                asset_class: qualified,
                package: pkg,
                source: String::new(),
                symbol: None,
                kind: DefineKind::Font,
                embed_map,
                css_embed: false,
                font_embed: false,
            });
        }
        return;
    };
    let mime_arg = embed_map
        .iter()
        .find(|(k, _)| k == "mimeType")
        .map(|(_, v)| v.as_str());
    let kind = mime_arg
        .and_then(DefineKind::from_mime)
        .unwrap_or_else(|| DefineKind::from_source(&src));
    let mut ordered = vec![("source".to_string(), src.clone())];
    if let Some(sym) = &symbol {
        ordered.push(("symbol".to_string(), sym.clone()));
    }
    ordered.extend(embed_map);
    let is_pbj = ordered
        .iter()
        .find(|(k, _)| k == "mimeType")
        .is_some_and(|(_, v)| v.eq_ignore_ascii_case("application/x-pbj"))
        || (ordered.iter().all(|(k, _)| k != "mimeType")
            && src
                .rsplit('.')
                .next()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("pbj")));
    if is_pbj {
        // `PBJTranscoder` class branch (generateSource=false): only
        // the `<Class>ByteArray` carrier source is generated; the
        // hand-written class is the Shader subclass itself.
        let byte_short = format!("{}ByteArray", class.name);
        let byte_qualified = format!("{qualified}ByteArray");
        let base = kind.generated_base();
        ext.generated.push((
            byte_qualified.clone(),
            emit::emit_embed_class(&pkg, &byte_short, base, &ordered, &[]),
        ));
        ext.type_deps.push(
            ash_ids::QName::parse_any(&byte_qualified)
                .colon()
                .to_string(),
        );
    }
    ext.assets.push(EmbedAsset {
        asset_class: qualified,
        package: pkg,
        source: src,
        symbol,
        kind,
        embed_map: ordered,
        css_embed: false,
        font_embed: false,
    });
}
