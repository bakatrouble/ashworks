//! Collect extension outputs into generate records (split from
//! `asc_lower` for the line cap and slice-6 parallelism): the
//! delta-computing counterparts of the old record-on-unit passes.
//! Nothing here mutates a unit — `GenerateRecords::apply` replays
//! the deltas in serial recording order (slice 6 audit).

use std::collections::HashSet;

use flex_ids::{DepKinds, QName, Symbol};

use crate::{CompilationUnit, DefKind, Dependency, GeneratedKind, UnitEmbed, UnitEmbedClass};

use super::{class_qnames, qualified};

/// Prologue mutations captured by clone-diffing a unit before
/// and after an adapter's generate prologue (slice 8: MXML/CSS/
/// FXG/i18n prepare phases). Full-replacement fields plus a
/// context delta, so driver fills applied before record
/// application (extra-context keys) survive the replay.
#[derive(Debug, Default, Clone)]
pub(super) struct PrologueDelta {
    pub(super) deps: Vec<Dependency>,
    pub(super) diags: crate::Diags,
    pub(super) generated_text: Option<String>,
    pub(super) extra_classes: Vec<QName>,
    pub(super) resource_bundle_history: Vec<QName>,
    pub(super) context_sets: Vec<(String, String)>,
    pub(super) context_removes: Vec<String>,
}

/// Diff `clone` (post-prologue) against `snapshot` (pre-prologue).
#[must_use]
pub(super) fn prologue_diff(snapshot: &CompilationUnit, clone: &CompilationUnit) -> PrologueDelta {
    let mut context_sets = Vec::new();
    for (key, value) in &clone.context.attributes {
        if snapshot.context.attributes.get(key) != Some(value) {
            context_sets.push((key.clone(), value.clone()));
        }
    }
    let context_removes = snapshot
        .context
        .attributes
        .keys()
        .filter(|key| !clone.context.attributes.contains_key(*key))
        .cloned()
        .collect();
    PrologueDelta {
        deps: clone.deps.list.clone(),
        diags: clone.diags.clone(),
        generated_text: clone.generated.text().map(str::to_string),
        extra_classes: clone.defs.extra_classes().collect(),
        resource_bundle_history: clone.assets.resource_bundle_history.clone(),
        context_sets,
        context_removes,
    }
}

/// Record-phase deltas for one unit's `Generate` (the unit-local
/// mutations the serial tail performs, in serial order).
#[derive(Debug, Default)]
pub struct GenerateRecords {
    /// Adapter prologue mutations (clone-diff), when the prepare
    /// phase ran a prologue on a snapshot clone.
    pub(super) prologue: Option<PrologueDelta>,
    /// Dependency adds in serial call order.
    pub(crate) deps: Vec<Dependency>,
    pub(super) embeds: Vec<UnitEmbed>,
    pub(crate) embed_classes: Vec<UnitEmbedClass>,
    pub(super) defined_classes: Vec<QName>,
    pub(super) referenced_names: HashSet<QName>,
    pub(super) implements_interfaces: Vec<Symbol>,
    pub(super) class_census: Vec<abc::emitter::ClassCensus>,
    pub(super) extra_classes: Vec<QName>,
    pub(super) frame_loader_class: Option<String>,
    pub(super) generated_text: Option<String>,
}

impl GenerateRecords {
    pub(crate) fn dep(&mut self, qname: &str) {
        self.deps
            .push(Dependency::new(QName::parse_any(qname), DepKinds::NONE));
    }

    pub(crate) fn dep_kinded(&mut self, qname: &str, kind: &str) {
        self.deps.push(Dependency::new(
            QName::parse_any(qname),
            DepKinds::from_codes(kind),
        ));
    }

    /// Replay every delta onto `unit` in serial recording order
    /// (dependency adds first, exactly as the serial tail calls
    /// them; the remaining fields are independent).
    pub(super) fn apply(&self, unit: &mut CompilationUnit) {
        if let Some(prologue) = &self.prologue {
            unit.deps.list.clone_from(&prologue.deps);
            unit.diags.clone_from(&prologue.diags);
            match &prologue.generated_text {
                Some(text) => unit.generated.set_text(text.clone()),
                None => unit.generated.clear_text(),
            }
            unit.defs
                .replace_kind(DefKind::ExtraClass, prologue.extra_classes.clone());
            unit.assets
                .resource_bundle_history
                .clone_from(&prologue.resource_bundle_history);
            for key in &prologue.context_removes {
                unit.context.attributes.remove(key);
            }
            for (key, value) in &prologue.context_sets {
                unit.context.set(key.clone(), value.clone());
            }
        }
        for dep in &self.deps {
            unit.deps.add_kinded(dep.name, dep.kind);
        }
        unit.assets.embeds.extend(self.embeds.iter().cloned());
        unit.assets
            .embed_classes
            .extend(self.embed_classes.iter().cloned());
        unit.defs
            .replace_defined_classes(self.defined_classes.clone());
        unit.deps.referenced.clone_from(&self.referenced_names);
        unit.deps.implements.clone_from(&self.implements_interfaces);
        unit.class_census.clone_from(&self.class_census);
        for class in &self.extra_classes {
            unit.defs.add_extra_class(*class);
        }
        if let Some(loader) = &self.frame_loader_class {
            unit.context.set("frame.loader_class", loader.clone());
        }
        if let Some(text) = &self.generated_text {
            unit.generated.set_text(text.clone());
        }
    }
}

/// Collect the `[Embed]` extension's outputs (serial order:
/// skin deps, per-asset dep + row, generated-class deps) without
/// touching the unit; dedup reads the snapshot's embed classes.
pub(super) fn collect_embed_records(
    unit: &CompilationUnit,
    embed: &flex_as3::embed::EmbedExtension,
    records: &mut GenerateRecords,
) {
    // Sourceless skin embeds stage no asset, so record their link dep here.
    for skin in &embed.skin_classes {
        records.dep_kinded(skin, "i");
    }
    for asset in &embed.assets {
        // `systemFont` embeds stage only once the installed face
        // resolves to a file (see `embed_source::resolve_system_font`).
        if super::super::embed_source::system_font_family(asset).is_some() {
            let Some(path) = super::super::embed_source::resolve_system_font(asset) else {
                continue;
            };
            records.dep_kinded(&asset.asset_class, "e");
            records.embeds.push(UnitEmbed {
                class_name: flex_ids::QName::parse_any(&asset.asset_class),
                args: super::super::embed_source::system_font_args(asset, &path),
            });
            continue;
        }
        records.dep_kinded(&asset.asset_class, "e");
        // PBJ additionalAssets sibling (ByteArray) dep.
        if super::super::embed_source::is_pbj_asset(asset) {
            records.dep(&format!("{}ByteArray", asset.asset_class));
        }
        records.embeds.push(UnitEmbed {
            class_name: flex_ids::QName::parse_any(&asset.asset_class),
            args: asset
                .embed_map
                .iter()
                .map(|(k, v)| (flex_ids::Symbol::intern(k), v.clone()))
                .collect(),
        });
    }
    for (qname, code) in &embed.generated {
        if super::super::embed_source::is_unresolved_system_font(embed, qname) {
            continue;
        }
        // Java links each generated subclass from the referencing unit
        // (SkinTranscoder.java:77 → `EmbedExtension` dep), so the host
        // depends on the synthetic class even without a staged asset.
        records.dep(qname);
        let parsed = flex_ids::QName::parse_any(qname);
        let known = unit.assets.embed_classes.iter().any(|c| c.qname == parsed)
            || records.embed_classes.iter().any(|c| c.qname == parsed);
        if !known {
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
            records.embed_classes.push(UnitEmbedClass {
                qname: flex_ids::QName::parse_any(qname),
                code,
                kind,
            });
        }
    }
}

/// Drop synthetic `[Embed]` asset classes from the patched tree before
/// ABC emission: the rewrite merges them so later passes can see them,
/// but Java compiles each generated asset source as its own unit (the
/// prelink loop over `unit.embed_classes`), so the host unit's ABC must
/// not also define them. Classes the user wrote are never stripped.
/// `generated` is the snapshot+recorded embed-class qnames.
pub(super) fn strip_embed_classes(
    patched: &mut asc_frontend::ast::Program,
    original: &asc_frontend::ast::Program,
    generated: &HashSet<String>,
) {
    if generated.is_empty() {
        return;
    }
    let user: std::collections::HashSet<String> = class_qnames(original).into_iter().collect();
    let strip = |qname: &str| generated.contains(qname) && !user.contains(qname);
    for package in &mut patched.packages {
        let pkg = package.name.as_deref().unwrap_or("");
        package.items.retain(|item| match item {
            asc_frontend::ast::PackageItem::Stmt(stmt) => match &stmt.as_ref().kind {
                asc_frontend::ast::StmtKind::Class(c) => !strip(&qualified(pkg, &c.name)),
                _ => true,
            },
            asc_frontend::ast::PackageItem::Import(_) => true,
        });
    }
    patched.statements.retain(|stmt| match &stmt.kind {
        asc_frontend::ast::StmtKind::Class(c) => !strip(&c.name),
        _ => true,
    });
}
