//! Merged component views for sibling `.as` source classes.
//!
//! Java's type table resolves source-path classes the same way it
//! resolves SWC classes (`DataBindingFirstPassEvaluator.findEvents`
//! on the watched class, `:873-1044`): a script var typed by a
//! sibling class, a static on it, or a cast to it all read its
//! traits. The SWC harvest (`component_info`) only folds ABC
//! traits, so source-defined classes contribute their analogue
//! here: the parsed class definition's variables, getters/setters
//! and methods with their `[Bindable]` metadata, types resolved
//! through the file's own imports and package.

use std::collections::HashMap;

use asc_frontend::ast::{
    ClassDef, FunctionDef, InterfaceDef, InterfaceMember, MetaData, PackageItem, Stmt,
    TypeExpression, VarDef,
};
use flex_mxml::r#gen::{ComponentInfo, PropertyInfo};

/// Type names that never resolve through the sibling file's package.
const GLOBAL_TYPES: &[&str] = &[
    "*", "Array", "Boolean", "Date", "Error", "Function", "int", "Number", "Object", "RegExp",
    "String", "uint", "void", "XML", "XMLList",
];

/// Change events of one metadata kind on a declaration (Java
/// `addBindables`/`addChangeEvents`/`addNonCommittingChangeEvents`,
/// `DataBindingFirstPassEvaluator.java:125-164`): `event=` or a sole
/// positional parameter names the event, bare defaults to
/// `propertyChange`; `[Bindable(style="true")]` contributes none.
fn meta_events(metas: &[MetaData], id: &str, committing: bool) -> Vec<(String, bool)> {
    let mut events: Vec<(String, bool)> = Vec::new();
    for meta in metas.iter().filter(|m| m.id == id) {
        let item = |key: &str| {
            meta.items
                .iter()
                .find(|item| item.key.as_deref() == Some(key))
                .map(|item| item.value.clone())
        };
        if id == "Bindable" && item("style").as_deref() == Some("true") {
            continue;
        }
        let keyless: Vec<&str> = meta
            .items
            .iter()
            .filter(|item| item.key.is_none())
            .map(|item| item.value.as_str())
            .collect();
        let event = item("event")
            .or_else(|| match keyless.as_slice() {
                [only] if *only != "Bindable" => Some((*only).to_string()),
                _ => None,
            })
            .unwrap_or_else(|| "propertyChange".to_string());
        let event = (event, committing);
        if !events.contains(&event) {
            events.push(event);
        }
    }
    events
}

/// All watcher-relevant metadata events of one declaration.
fn decl_events(metas: &[MetaData]) -> Vec<(String, bool)> {
    let mut events = meta_events(metas, "Bindable", true);
    for (extra, committing) in [("ChangeEvent", true), ("NonCommittingChangeEvent", false)] {
        for event in meta_events(metas, extra, committing) {
            if !events.contains(&event) {
                events.push(event);
            }
        }
    }
    events
}

fn meta_style(metas: &[MetaData]) -> bool {
    metas.iter().filter(|m| m.id == "Bindable").any(|meta| {
        meta.items
            .iter()
            .any(|item| item.key.as_deref() == Some("style") && item.value == "true")
    })
}

fn has_meta(metas: &[MetaData], id: &str) -> bool {
    metas.iter().any(|m| m.id == id)
}

/// Short-name resolution inside one source file: explicit imports,
/// then globals, then the file's package.
struct TypeResolver {
    package: String,
    imports: HashMap<String, String>,
}

impl TypeResolver {
    fn resolve(&self, ty: &TypeExpression) -> String {
        let base = ty.base.replace("::", ".");
        if base.contains('.') {
            return ty.qualified().replace("::", ".");
        }
        if let Some(qname) = self.imports.get(&base) {
            return qname.clone();
        }
        if GLOBAL_TYPES.contains(&base.as_str()) || self.package.is_empty() {
            return base;
        }
        format!("{}.{}", self.package, base)
    }
}

fn fqname(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.to_string()
    } else {
        format!("{package}.{name}")
    }
}

/// Union one property trait into the merged view (subclass entries
/// win on type, flags and events union — mirrors `merge_stored`).
fn upsert_property(info: &mut ComponentInfo, name: &str, prop: PropertyInfo) {
    match info.properties.entry(name.to_string()) {
        std::collections::hash_map::Entry::Vacant(slot) => {
            slot.insert(prop);
        }
        std::collections::hash_map::Entry::Occupied(mut slot) => {
            let existing = slot.get_mut();
            existing.writable |= prop.writable;
            existing.bindable |= prop.bindable;
            existing.is_const |= prop.is_const;
            existing.is_static |= prop.is_static;
            existing.is_getter |= prop.is_getter;
            existing.is_setter |= prop.is_setter;
            if existing.type_name.is_none() {
                existing.type_name.clone_from(&prop.type_name);
            }
            for event in &prop.bindable_events {
                if !existing.bindable_events.contains(event) {
                    existing.bindable_events.push(event.clone());
                }
            }
        }
    }
}

fn merge_var(info: &mut ComponentInfo, var: &VarDef, resolver: &TypeResolver) {
    let events = decl_events(&var.metadata);
    let bindable = has_meta(&var.metadata, "Bindable");
    let is_static = var.attrs.iter().any(|attr| attr == "static");
    for binding in &var.bindings {
        upsert_property(
            info,
            &binding.name,
            PropertyInfo {
                type_name: binding.ty.as_ref().map(|ty| resolver.resolve(ty)),
                writable: !var.is_const,
                bindable,
                bindable_events: events.clone(),
                is_const: var.is_const,
                is_static,
                ..Default::default()
            },
        );
    }
}

fn merge_function(info: &mut ComponentInfo, func: &FunctionDef, resolver: &TypeResolver) {
    let Some(name) = func.name.as_deref() else {
        return;
    };
    let is_static = func.attrs.iter().any(|attr| attr == "static");
    if func.is_getter || func.is_setter {
        upsert_property(
            info,
            name,
            PropertyInfo {
                type_name: func.sig.return_type.as_ref().map(|ty| resolver.resolve(ty)),
                writable: func.is_setter,
                bindable: has_meta(&func.metadata, "Bindable"),
                bindable_events: decl_events(&func.metadata),
                is_static,
                is_getter: func.is_getter,
                is_setter: func.is_setter,
                ..Default::default()
            },
        );
        return;
    }
    info.methods.insert(name.to_string());
    if let Some(ret) = &func.sig.return_type {
        info.method_return_types
            .entry(name.to_string())
            .or_insert_with(|| resolver.resolve(ret));
    }
    if meta_style(&func.metadata) {
        info.style_methods.insert(name.to_string());
    }
    let events = decl_events(&func.metadata);
    if !events.is_empty() {
        let slot = info
            .method_bindable_events
            .entry(name.to_string())
            .or_default();
        for event in &events {
            if !slot.contains(event) {
                slot.push(event.clone());
            }
        }
    }
}

fn merge_class_meta(info: &mut ComponentInfo, metas: &[MetaData]) {
    if has_meta(metas, "Bindable") {
        info.class_bindable = true;
    }
    for event in meta_events(metas, "Bindable", true) {
        if !info.class_bindable_events.contains(&event) {
            info.class_bindable_events.push(event);
        }
    }
    // `[Style(name=..., type=..., format=...)]` (mirrors the SWC
    // harvest in `abc_meta::harvest_class_meta`): validation reads
    // sibling classes through this source fold before their units
    // seed the census, so style attributes on source-defined
    // components resolve only when the fold carries them.
    for meta in metas.iter().filter(|m| m.id == "Style") {
        let item = |key: &str| {
            meta.items
                .iter()
                .find(|item| item.key.as_deref() == Some(key))
                .map(|item| item.value.clone())
        };
        if let Some(name) = item("name") {
            info.styles
                .entry(name.clone())
                .or_insert_with(|| item("type"));
            info.style_formats
                .entry(name)
                .or_insert_with(|| item("format"));
        }
    }
}

fn merge_class(info: &mut ComponentInfo, def: &ClassDef, resolver: &TypeResolver) {
    merge_class_meta(info, &def.metadata);
    for member in &def.members {
        match member {
            Stmt::Var(var) => merge_var(info, var, resolver),
            Stmt::Function(func) => merge_function(info, func, resolver),
            _ => {}
        }
    }
}

fn merge_interface(info: &mut ComponentInfo, def: &InterfaceDef, resolver: &TypeResolver) {
    merge_class_meta(info, &def.metadata);
    for member in &def.members {
        if let InterfaceMember::Method {
            metadata,
            name: Some(name),
            sig,
            ..
        } = member
        {
            info.methods.insert(name.clone());
            if let Some(ret) = &sig.return_type {
                info.method_return_types
                    .entry(name.clone())
                    .or_insert_with(|| resolver.resolve(ret));
            }
            if meta_style(metadata) {
                info.style_methods.insert(name.clone());
            }
        }
    }
}

/// Fold the class/interface `canonical` (dotted) defined in the
/// `.as` file at `location` into `info`; returns its direct base
/// and interfaces (resolved) for the chain walk. `None` when the
/// file cannot be read/parsed or defines no such class.
pub(super) fn merge_source_class(
    info: &mut ComponentInfo,
    location: &str,
    canonical: &str,
) -> Option<(Option<String>, Vec<String>)> {
    let text = std::fs::read_to_string(location).ok()?;
    let program = asc_frontend::parser::parse(&text).ok()?;
    let short = canonical.rsplit('.').next().unwrap_or(canonical);
    for package in &program.packages {
        let pkg = package.name.clone().unwrap_or_default();
        let mut imports: HashMap<String, String> = HashMap::new();
        for item in &package.items {
            if let PackageItem::Import(imp) = item
                && !imp.path.ends_with(".*")
                && let Some(last) = imp.path.rsplit('.').next()
            {
                imports.insert(last.to_string(), imp.path.clone());
            }
        }
        let resolver = TypeResolver {
            package: pkg.clone(),
            imports,
        };
        for item in &package.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            match stmt.as_ref() {
                Stmt::Class(def)
                    if fqname(&pkg, &def.name) == canonical
                        || (!canonical.contains('.') && def.name == short) =>
                {
                    merge_class(info, def, &resolver);
                    return Some((
                        def.base.as_ref().map(|base| resolver.resolve(base)),
                        def.interfaces
                            .iter()
                            .map(|iface| resolver.resolve(iface))
                            .collect(),
                    ));
                }
                Stmt::Interface(def)
                    if fqname(&pkg, &def.name) == canonical
                        || (!canonical.contains('.') && def.name == short) =>
                {
                    merge_interface(info, def, &resolver);
                    return Some((
                        None,
                        def.bases.iter().map(|b| resolver.resolve(b)).collect(),
                    ));
                }
                _ => {}
            }
        }
    }
    None
}

/// Fold the document class `canonical` defined by the sibling
/// `.mxml` file at `location`: parse the synthesized generated
/// class (`super::mxml_class`) and merge it like an `.as` level.
/// Returns the root tag's resolved base/interfaces for the walk.
pub(super) fn merge_mxml_class(
    info: &mut ComponentInfo,
    location: &str,
    canonical: &str,
) -> Option<(Option<String>, Vec<String>)> {
    let sup = super::mxml_class::mxml_superclass(location, canonical)?;
    let program = asc_frontend::parser::parse(&sup.text).ok()?;
    let short = canonical.rsplit('.').next().unwrap_or(canonical);
    for package in &program.packages {
        let pkg = package.name.clone().unwrap_or_default();
        let mut imports: HashMap<String, String> = HashMap::new();
        for item in &package.items {
            if let PackageItem::Import(imp) = item
                && !imp.path.ends_with(".*")
                && let Some(last) = imp.path.rsplit('.').next()
            {
                imports.insert(last.to_string(), imp.path.clone());
            }
        }
        let resolver = TypeResolver {
            package: pkg.clone(),
            imports,
        };
        for item in &package.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            if let Stmt::Class(def) = stmt.as_ref()
                && (fqname(&pkg, &def.name) == canonical
                    || (!canonical.contains('.') && def.name == short))
            {
                merge_class(info, def, &resolver);
                return Some((sup.base, sup.interfaces));
            }
        }
    }
    None
}

/// [`merge_source_class`] or [`merge_mxml_class`] by file kind:
/// sibling source levels fold identically whether the class is
/// defined in `.as` or by an `.mxml` document.
pub(super) fn merge_source_class_any(
    info: &mut ComponentInfo,
    location: &str,
    canonical: &str,
) -> Option<(Option<String>, Vec<String>)> {
    if location.to_ascii_lowercase().ends_with(".mxml") {
        merge_mxml_class(info, location, canonical)
    } else {
        merge_source_class(info, location, canonical)
    }
}
