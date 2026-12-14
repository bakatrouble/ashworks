//! Record extension outputs on the compilation unit (split from
//! `asc_lower` for the line cap).

use crate::{CompilationUnit, GeneratedKind, UnitEmbedClass};

use super::{class_qnames, qualified};

/// Record the `[Embed]` extension's outputs on the unit: each embed's
/// synthetic class is an expression dependency (`EmbedEvaluator.java:175`
/// adds it to `unit.expressions`), and the generated asset sources are
/// kept for the prelink to compile.
pub(super) fn record_embeds(unit: &mut CompilationUnit, embed: &flex_as3::embed::EmbedExtension) {
    // Sourceless skin embeds stage no asset, so record their link dep here.
    super::super::embed_skin::record_skin_deps(unit, &embed.skin_classes);
    for asset in &embed.assets {
        // `systemFont` embeds stage only once the installed face
        // resolves to a file (see `embed_source::resolve_system_font`).
        if super::super::embed_source::system_font_family(asset).is_some() {
            let Some(path) = super::super::embed_source::resolve_system_font(asset) else {
                continue;
            };
            unit.add_dependency_kinded(asset.asset_class.clone(), "e");
            unit.embeds.push(crate::UnitEmbed {
                class_name: asset.asset_class.clone(),
                args: super::super::embed_source::system_font_args(asset, &path),
            });
            continue;
        }
        unit.add_dependency_kinded(asset.asset_class.clone(), "e");
        // PBJ additionalAssets sibling (ByteArray) dep.
        if super::super::embed_source::is_pbj_asset(asset) {
            unit.add_dependency(format!("{}ByteArray", asset.asset_class));
        }
        unit.embeds.push(crate::UnitEmbed {
            class_name: asset.asset_class.clone(),
            args: asset.embed_map.clone(),
        });
    }
    for (qname, code) in &embed.generated {
        if super::super::embed_source::is_unresolved_system_font(embed, qname) {
            continue;
        }
        // Java links each generated subclass from the referencing unit
        // (SkinTranscoder.java:77 → `EmbedExtension` dep), so the host
        // depends on the synthetic class even without a staged asset.
        unit.add_dependency(qname.clone());
        if !unit.embed_classes.iter().any(|c| &c.qname == qname) {
            // Bare `{` default-package classes need the `package` keyword.
            let code = match code.strip_prefix('{') {
                Some(rest) => format!("package {{{rest}"),
                None => code.clone(),
            };
            // Whole-SWF/XML transcoders bake content into the carrier here.
            let code = super::super::embed_source::special_embed_source(unit, embed, qname, &code)
                .unwrap_or(code);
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
            unit.embed_classes.push(UnitEmbedClass {
                qname: qname.clone(),
                code,
                kind,
            });
        }
    }
}

/// Record the `[Bindable]` machinery's link dependency
/// (`mx.events.PropertyChangeEvent`, mirrors `record_embeds`).
pub(super) fn record_bindable_dependency(
    unit: &mut CompilationUnit,
    bindable: &flex_as3::binding::BindableExtension,
) {
    // Only generated setters reference PCE; a class-level-only
    // class with zero accessors generates no such reference.
    let active = bindable
        .plan
        .values()
        .any(|info| info.accessors.iter().any(|a| !a.user_managed));
    if active {
        unit.add_dependency("mx.events.PropertyChangeEvent".into());
    }
}

/// Record the `[Managed]` machinery's link dependencies: generated
/// wrappers reference `mx.data.utils.Managed`, `mx.utils.UIDUtil`,
/// `mx.events.PropertyChangeEvent`, and the class implements
/// `mx.data.IManaged` (mirrors `record_bindable_dependency`).
pub(super) fn record_managed_dependency(
    unit: &mut CompilationUnit,
    managed: &flex_as3::managed::ManagedExtension,
) {
    if managed.plan.is_empty() {
        return;
    }
    for dep in [
        "mx.data.IManaged",
        "mx.data.utils.Managed",
        "mx.events.PropertyChangeEvent",
        "mx.utils.UIDUtil",
    ] {
        unit.add_dependency(dep.into());
    }
}

/// Drop synthetic `[Embed]` asset classes from the patched tree before
/// ABC emission: the rewrite merges them so later passes can see them,
/// but Java compiles each generated asset source as its own unit (the
/// prelink loop over `unit.embed_classes`), so the host unit's ABC must
/// not also define them. Classes the user wrote are never stripped.
pub(super) fn strip_embed_classes(
    patched: &mut asc_frontend::ast::Program,
    original: &asc_frontend::ast::Program,
    unit: &CompilationUnit,
) {
    if unit.embed_classes.is_empty() {
        return;
    }
    let generated: std::collections::HashSet<&str> = unit
        .embed_classes
        .iter()
        .map(|c| c.qname.as_str())
        .collect();
    let user: std::collections::HashSet<String> = class_qnames(original).into_iter().collect();
    let strip = |qname: &str| generated.contains(qname) && !user.contains(qname);
    for package in &mut patched.packages {
        let pkg = package.name.as_deref().unwrap_or("");
        package.items.retain(|item| match item {
            asc_frontend::ast::PackageItem::Stmt(stmt) => match stmt.as_ref() {
                asc_frontend::ast::Stmt::Class(c) => !strip(&qualified(pkg, &c.name)),
                _ => true,
            },
            asc_frontend::ast::PackageItem::Import(_) => true,
        });
    }
    patched.statements.retain(|stmt| match stmt {
        asc_frontend::ast::Stmt::Class(c) => !strip(&c.name),
        _ => true,
    });
}
