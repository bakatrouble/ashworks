//! Apply mini-program rewrites to the real `asc-frontend` tree.
//!
//! Passes plan and rewrite on the mini AST (testable fixtures); this
//! module mirrors the outcome onto a cloned `asc-frontend` program so
//! the ABC emitter sees real declarations with real method bodies:
//!
//! * Bindable/Managed wraps: rename the asc backing binding to
//!   `_<name>` (forced `private`, like the mini rewrite), drop the
//!   wrapped user setter, and insert the parsed generated declarations.
//! * Embed: set the asc initializer from the mini one and merge the
//!   synthetic asset class.
//! * SkinPart/HostComponent: insert the parsed generated declarations.
//! * DataBinding: merge the parsed `<Class>_watcherSetupUtil` class.
//!
//! Insertions parse declaration text through the real parser, so only
//! compilable AS3 ever reaches the tree (a parse failure is a
//! [`RewriteError`], never silent corruption). Untouched members keep
//! their original nodes byte-for-byte, so classes no pass fires on
//! emit exactly what the parser saw.

use ash_asc_parser::ast as A;

use crate::ast::{Member, Program};

mod managed;
mod tree;
mod zero_lines;

/// A rewrite failure: declaration text that does not parse, or a
/// class the mini program names but the real tree lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewriteError(pub String);

impl std::fmt::Display for RewriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "rewrite failed: {}", self.0)
    }
}

/// Plans the driver hands to [`apply`]: the extension states after
/// `parse1` + `parse2` + `generate` ran over the lowered mini program.
#[derive(Default)]
pub struct Plans<'a> {
    pub bindable: Option<&'a crate::binding::BindableExtension>,
    pub managed: Option<&'a crate::managed::ManagedExtension>,
    pub embed: Option<&'a crate::embed::EmbedExtension>,
    pub host: Option<&'a crate::host_component::HostComponentExtension>,
    pub databinding: Option<&'a crate::databinding::DataBindingExtension>,
}

/// Mirror mini-program rewrites onto `program`. `mini` is the
/// post-pass mini program (generated members carry `decl` source).
///
/// Order: generated declarations insert first (HostComponent's injected
/// var lands here), then accessor renames/drops (the injected var is
/// present by then), then embed initializers, then synthetic-class
/// merges. Untouched members keep their exact nodes throughout.
pub fn apply(
    program: &mut A::Program,
    mini: &Program,
    plans: &Plans<'_>,
) -> Result<(), RewriteError> {
    insert_generated(program, mini, plans)?;
    apply_bindable(program, plans.bindable)?;
    managed::apply_managed(program, plans.managed)?;
    apply_embed_initializers(program, mini, plans.embed)?;
    // Synthetic classes: parse full sources and merge.
    if let Some(embed) = plans.embed {
        for (_, code) in &embed.generated {
            merge_program(program, code)?;
        }
    }
    apply_databinding(program, mini, plans.databinding)?;
    Ok(())
}

/// Bindable accessor renames onto the real tree: generated
/// getter/setter decls are already inserted, so wrapped vars rename
/// to their backings and user setters rename to theirs (kept, body
/// intact). Bare user-written `[Bindable]` is consumed (only the
/// synthesized form on generated accessors reaches ABC), while
/// user-managed `[Bindable(event="…")]` — member or class level —
/// is retained verbatim on the original traits: the reference keeps
/// it at unit level and strips it only at PostLink. A class gaining
/// the dispatcher implementation also gains the interface + imports
/// Java adds.
fn apply_bindable(
    program: &mut A::Program,
    bindable: Option<&crate::binding::BindableExtension>,
) -> Result<(), RewriteError> {
    let Some(bindable) = bindable else {
        return Ok(());
    };
    for (class_name, info) in &bindable.plan {
        if info.needs_iedispatcher {
            ensure_package_imports(program, class_name, &BINDABLE_IMPORTS);
        }
        let target = find_class_mut(program, class_name).ok_or_else(|| {
            RewriteError(format!("class {class_name} not found for Bindable rewrite"))
        })?;
        // Class-level [Bindable(event="…")] is retained (whole class
        // user-managed, no codegen); only bare class-level is consumed.
        target.metadata.retain(|m| {
            m.id != "Bindable"
                || m.items
                    .iter()
                    .any(|item| item.key.as_deref() == Some("event"))
        });
        if info.needs_iedispatcher
            && !target
                .interfaces
                .iter()
                .any(|i| i.qualified() == "flash.events.IEventDispatcher")
        {
            let span = target.span;
            target
                .interfaces
                .push(A::TypeRef::simple("flash.events.IEventDispatcher", span));
        }
        for acc in &info.accessors {
            if acc.user_managed {
                // [Bindable(event="…")] on the member itself: retained
                // verbatim at unit level (one deduped metadata info
                // shared by every such trait); PostLink strips it.
                continue;
            }
            if acc.is_getter_setter {
                tree::rename_setter(target, &acc.name, &acc.backing_name)?;
                if acc.definition_is_getter {
                    tree::strip_bindable(
                        target,
                        &tree::MemberKey::Getter(acc.name.clone()),
                        &acc.name,
                    );
                } else {
                    tree::strip_bindable(
                        target,
                        &tree::MemberKey::Setter(acc.backing_name.clone()),
                        &acc.backing_name,
                    );
                }
            } else {
                tree::rename_binding(target, &acc.name, &acc.backing_name)?;
                tree::move_var_metadata_to_getter(target, &acc.backing_name, &acc.name)?;
            }
        }
    }
    Ok(())
}

const BINDABLE_IMPORTS: [&str; 4] = [
    "flash.events.Event",
    "flash.events.EventDispatcher",
    "flash.events.IEventDispatcher",
    "mx.events.PropertyChangeEvent",
];

const MANAGED_IMPORTS: [&str; 8] = [
    "flash.events.Event",
    "flash.events.EventDispatcher",
    "flash.events.IEventDispatcher",
    "mx.events.PropertyChangeEvent",
    "mx.data.IManaged",
    "mx.data.utils.Managed",
    "mx.utils.UIDUtil",
    "mx.core.mx_internal",
];

/// Add imports a generative pass adds for a class gaining generated
/// machinery to its package (Bindable/Managed first passes).
fn ensure_package_imports(program: &mut A::Program, class_name: &str, paths: &[&str]) {
    for pkg in &mut program.packages {
        let has_class = pkg.items.iter().any(|item| {
            matches!(item, A::PackageItem::Stmt(stmt) if matches!(&stmt.kind, A::StmtKind::Class(c) if c.name == class_name))
        });
        if !has_class {
            continue;
        }
        for path in paths {
            let present = pkg
                .items
                .iter()
                .any(|item| matches!(item, A::PackageItem::Import(i) if i.path == A::ImportPath::parse(path)));
            if !present {
                pkg.items.push(A::PackageItem::Import(A::Import {
                    id: A::UNNUMBERED_NODE,
                    path: A::ImportPath::parse(path),
                    span: pkg.span,
                    last_dot: None,
                }));
            }
        }
    }
}

/// Embed initializers: mirror the mini rewrite onto asc bindings.
fn apply_embed_initializers(
    program: &mut A::Program,
    mini: &Program,
    embed: Option<&crate::embed::EmbedExtension>,
) -> Result<(), RewriteError> {
    if embed.is_none() {
        return Ok(());
    }
    for class in &mini.classes {
        let Some(target) = find_class_mut(program, &class.name) else {
            continue;
        };
        for member in &class.members {
            let Member::Var(v) = member else {
                continue;
            };
            let Some(init) = v.initializer.as_deref() else {
                continue;
            };
            if !v.metadata.iter().any(|m| m.id == "Embed") {
                continue;
            }
            tree::set_initializer(target, &v.name, init)?;
        }
    }
    Ok(())
}

/// DataBinding setup classes: materialize one `<Class>_watcherSetupUtil`
/// per document class carrying bindings, then merge it.
fn apply_databinding(
    program: &mut A::Program,
    mini: &Program,
    databinding: Option<&crate::databinding::DataBindingExtension>,
) -> Result<(), RewriteError> {
    if databinding.is_none() {
        return Ok(());
    }
    for class in &mini.classes {
        let Some(doc_name) = class.name.strip_suffix("_watcherSetupUtil") else {
            continue;
        };
        // Plans come from the document class (the materialized
        // setup class itself carries no bindings).
        let Some(doc) = mini.classes.iter().find(|c| c.name == doc_name) else {
            continue;
        };
        let (plans_for, _) = crate::databinding::first_pass_for_class(doc);
        if plans_for.is_empty() {
            continue;
        }
        let source = crate::codegen::setup_util_source(&class.package, &class.name, &plans_for);
        merge_program(program, &source)?;
    }
    Ok(())
}

/// Member keys whose generated declaration replaces a renamed
/// original, so insertion is unconditional: Bindable pair setters
/// (generated setter invokes the renamed original) and Managed
/// pair accessors on both sides (uid pair included when the
/// IManaged section emits it — needs_imanaged).
fn forced_generated_keys(plans: &Plans<'_>) -> Vec<tree::MemberKey> {
    let mut force: Vec<tree::MemberKey> = Vec::new();
    if let Some(b) = plans.bindable {
        for info in b.plan.values() {
            for acc in &info.accessors {
                if acc.is_getter_setter && !acc.user_managed {
                    force.push(tree::MemberKey::Setter(acc.name.clone()));
                }
            }
        }
    }
    if let Some(m) = plans.managed {
        for info in m.plan.values() {
            for acc in &info.accessors {
                if acc.is_getter_setter {
                    force.push(tree::MemberKey::Getter(acc.name.clone()));
                    force.push(tree::MemberKey::Setter(acc.name.clone()));
                }
            }
        }
    }
    force
}

/// Insert generated declarations wherever the real class lacks the
/// same member — except Bindable getter/setter wrappers, whose
/// generated setter *replaces* the user setter (renamed to its
/// backing by [`apply_bindable`]): those insert unconditionally.
/// Decls batch per class so one wrapper parse covers them all. Runs
/// before renames: injected vars (HostComponent) land first so the
/// accessor rename finds them; renamed backings carry no decl so
/// they never double-insert.
fn insert_generated(
    program: &mut A::Program,
    mini: &Program,
    plans: &Plans<'_>,
) -> Result<(), RewriteError> {
    let force = forced_generated_keys(plans);
    for class in &mini.classes {
        let mut pending: Vec<(tree::MemberKey, String)> = Vec::new();
        for member in &class.members {
            match member {
                Member::Var(v) if !v.decl.is_empty() => {
                    pending.push((tree::MemberKey::Var(v.name.clone()), v.decl.clone()));
                }
                Member::Getter(g) if !g.decl.is_empty() => {
                    pending.push((tree::MemberKey::Getter(g.name.clone()), g.decl.clone()));
                }
                Member::Setter(s) if !s.decl.is_empty() => {
                    pending.push((tree::MemberKey::Setter(s.name.clone()), s.decl.clone()));
                }
                Member::Method(m) if m.generated && !m.decl.is_empty() => {
                    let (key, _) = tree::member_key_for_method(m);
                    pending.push((key, m.decl.clone()));
                }
                _ => {}
            }
        }
        if pending.is_empty() {
            continue;
        }
        let Some(target) = find_class_mut(program, &class.name) else {
            continue; // synthetic classes merge below
        };
        let missing: Vec<String> = pending
            .iter()
            .filter(|(key, _)| !tree::has_member(target, key) || force.contains(key))
            .map(|(_, decl)| decl.clone())
            .collect();
        if missing.is_empty() {
            continue;
        }
        for stmt in parse_member_decls(&missing)? {
            target.members.push(stmt);
        }
    }
    Ok(())
}

fn find_class_mut<'a>(program: &'a mut A::Program, name: &str) -> Option<&'a mut A::ClassDef> {
    for pkg in &mut program.packages {
        for item in &mut pkg.items {
            if let A::PackageItem::Stmt(stmt) = item
                && let A::StmtKind::Class(class) = &mut stmt.as_mut().kind
                && class.name == *name
            {
                return Some(class);
            }
        }
    }
    None
}

/// Parse member declarations through the real parser, returning the
/// extracted class members.
fn parse_member_decls(decls: &[String]) -> Result<Vec<A::Stmt>, RewriteError> {
    let body = decls.join("\n");
    let src = format!("package __Rewrite {{ class __C {{ {body} }} }}");
    let parsed =
        ash_asc_parser::parser::parse(&src).map_err(|e| RewriteError(format!("bad decls: {e}")))?;
    let Some(pkg) = parsed.packages.into_iter().next() else {
        return Err(RewriteError("empty decls".into()));
    };
    let mut out = Vec::new();
    for item in pkg.items {
        match item {
            A::PackageItem::Stmt(stmt) => {
                if let A::StmtKind::Class(class) = stmt.kind {
                    out.extend(class.members);
                } else {
                    out.push(*stmt);
                }
            }
            A::PackageItem::Import(_) => {}
        }
    }
    tree::zero_synthetic_lines(&mut out);
    if out.is_empty() {
        return Err(RewriteError("empty decls".into()));
    }
    Ok(out)
}

/// Merge a full class source (asset / watcher-setup-util) into the
/// program: same-named packages extend, others append.
fn merge_program(program: &mut A::Program, source: &str) -> Result<(), RewriteError> {
    let parsed = ash_asc_parser::parser::parse(source)
        .map_err(|e| RewriteError(format!("bad class source: {e}")))?;
    for pkg in parsed.packages {
        match program.packages.iter_mut().find(|p| p.name == pkg.name) {
            Some(existing) => existing.items.extend(pkg.items),
            None => program.packages.push(pkg),
        }
    }
    program.statements.extend(parsed.statements);
    Ok(())
}
