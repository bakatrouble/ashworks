//! Collect extension outputs into generate records (split from
//! `asc_lower` for the line cap and parallelism): the
//! delta-computing counterparts of the old record-on-unit passes.
//! Nothing here mutates a unit — `GenerateRecords::apply` replays
//! the deltas in serial recording order (audit).

use std::collections::HashSet;

use ash_ids::{DepKinds, QName, Symbol};

use crate::{CompilationUnit, DefKind, Dependency, UnitEmbed, UnitEmbedClass};

/// Prologue mutations captured by clone-diffing a unit before
/// and after an adapter's generate prologue (: MXML/CSS/
/// FXG/i18n prepare phases). Full-replacement fields plus a
/// context delta, so driver fills applied before record
/// application (extra-context keys) survive the replay.
#[derive(Debug, Default, Clone)]
pub struct PrologueDelta {
    pub deps: Vec<Dependency>,
    pub diags: crate::Diags,
    pub generated_text: Option<String>,
    pub extra_classes: Vec<QName>,
    pub resource_bundle_history: Vec<QName>,
    pub context_sets: Vec<(String, String)>,
    pub context_removes: Vec<String>,
}

/// Diff `clone` (post-prologue) against `snapshot` (pre-prologue).
#[must_use]
pub fn prologue_diff(snapshot: &CompilationUnit, clone: &CompilationUnit) -> PrologueDelta {
    let mut context_sets = Vec::new();
    for (key, value) in &clone.context.attributes {
        if snapshot.context.attributes.get(key) != Some(value) {
            context_sets.push((key.clone(), value.clone()));
        }
    }
    // Sorted: attribute-map iteration is per-process random; the
    // delta record itself must not depend on it (replay into the
    // map is order-insensitive, recorded order is not).
    context_sets.sort();
    let mut context_removes: Vec<String> = snapshot
        .context
        .attributes
        .keys()
        .filter(|key| !clone.context.attributes.contains_key(*key))
        .cloned()
        .collect();
    context_removes.sort();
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
    pub prologue: Option<PrologueDelta>,
    /// Dependency adds in serial call order.
    pub deps: Vec<Dependency>,
    pub embeds: Vec<UnitEmbed>,
    pub embed_classes: Vec<UnitEmbedClass>,
    pub defined_classes: Vec<QName>,
    pub referenced_names: HashSet<QName>,
    pub implements_interfaces: Vec<Symbol>,
    pub class_census: Vec<ash_abc_emit::emitter::ClassCensus>,
    pub extra_classes: Vec<QName>,
    pub frame_loader_class: Option<String>,
    pub generated_text: Option<String>,
}

impl GenerateRecords {
    pub fn dep(&mut self, qname: &str) {
        self.deps
            .push(Dependency::new(QName::parse_any(qname), DepKinds::NONE));
    }

    pub fn dep_kinded(&mut self, qname: &str, kind: &str) {
        self.deps.push(Dependency::new(
            QName::parse_any(qname),
            DepKinds::from_codes(kind),
        ));
    }

    /// Replay every delta onto `unit` in serial recording order
    /// (dependency adds first, exactly as the serial tail calls
    /// them; the remaining fields are independent).
    pub fn apply(&self, unit: &mut CompilationUnit) {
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

/// Drop synthetic `[Embed]` asset classes from the patched tree before
/// ABC emission: the rewrite merges them so later passes can see them,
/// but Java compiles each generated asset source as its own unit (the
/// prelink loop over `unit.embed_classes`), so the host unit's ABC must
/// not also define them. Classes the user wrote are never stripped.
/// `generated` is the snapshot+recorded embed-class qnames.
pub fn strip_embed_classes<S: std::hash::BuildHasher>(
    patched: &mut ash_asc_parser::ast::Program,
    original: &ash_asc_parser::ast::Program,
    generated: &HashSet<String, S>,
) {
    if generated.is_empty() {
        return;
    }
    let user: std::collections::HashSet<String> = class_qnames(original).into_iter().collect();
    let strip = |qname: &str| generated.contains(qname) && !user.contains(qname);
    for package in &mut patched.packages {
        let pkg = package.name.as_deref().unwrap_or("");
        package.items.retain(|item| match item {
            ash_asc_parser::ast::PackageItem::Stmt(stmt) => match &stmt.as_ref().kind {
                ash_asc_parser::ast::StmtKind::Class(c) => !strip(&qualified(pkg, &c.name)),
                _ => true,
            },
            ash_asc_parser::ast::PackageItem::Import(_) => true,
        });
    }
    patched.statements.retain(|stmt| match &stmt.kind {
        ash_asc_parser::ast::StmtKind::Class(c) => !strip(&c.name),
        _ => true,
    });
}

/// Dotted name for `name` in `package` (bare name for the root package).
#[must_use]
pub fn qualified(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.to_string()
    } else {
        format!("{package}.{name}")
    }
}

/// Dotted QNames of every class declared in `program`.
#[must_use]
pub fn class_qnames(program: &ash_asc_parser::ast::Program) -> Vec<String> {
    let mut out = Vec::new();
    for package in &program.packages {
        let pkg = package.name.as_deref().unwrap_or("");
        for item in &package.items {
            if let ash_asc_parser::ast::PackageItem::Stmt(stmt) = item
                && let ash_asc_parser::ast::StmtKind::Class(c) = &stmt.as_ref().kind
            {
                out.push(qualified(pkg, &c.name));
            }
        }
    }
    for stmt in &program.statements {
        if let ash_asc_parser::ast::StmtKind::Class(c) = &stmt.kind {
            out.push(c.name.to_string());
        }
    }
    out
}
