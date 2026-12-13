//! ABC class-table parsing: `Instance`/`Class` traits plus class-level
//! metadata from SWC `library.swf` images (read through the `swf` crate's
//! AVM2 reader, not `crates/abc`).
//!
//! Each class records typed members (slot types, getter/setter pairing for
//! read-only detection), its direct base/interfaces, and the class-level
//! metadata the MXML builder reads (`DefaultProperty`, `Style`, `Exclude`,
//! `Effect`, plus per-trait `PercentProxy` for percent-accepting numeric
//! properties). Anything unparseable or nameless is skipped (callers fall
//! back to conservative silence).

use std::collections::{HashMap, HashSet};

pub(crate) type Pool = swf::avm2::types::ConstantPool;
pub(crate) type Name = swf::avm2::types::Index<swf::avm2::types::Multiname>;
pub(crate) type Text = swf::avm2::types::Index<String>;

/// 1-based pool string (index 0 is absent in ABC), lossy like the reader.
pub(crate) fn pool_str(pool: &Pool, index: Text) -> Option<String> {
    let raw = pool.strings.get(index.0.checked_sub(1)? as usize)?;
    Some(String::from_utf8_lossy(raw).into_owned())
}

/// Package string of a namespace index (any non-private flavor), or `None`.
pub(crate) fn namespace_package(pool: &Pool, index: u32) -> Option<String> {
    use swf::avm2::types::Namespace;
    let namespace = pool.namespaces.get(index.checked_sub(1)? as usize)?;
    let text = match namespace {
        Namespace::Namespace(name)
        | Namespace::Package(name)
        | Namespace::PackageInternal(name)
        | Namespace::Protected(name)
        | Namespace::Explicit(name)
        | Namespace::StaticProtected(name) => pool_str(pool, *name)?,
        Namespace::Private(_) => return None,
    };
    Some(text)
}

/// Dotted QName of a multiname index (`flash.events.EventDispatcher`,
/// top-level `Error` for an empty package). Index 0 and computed shapes
/// yield `None`. `Multiname` (namespace set, e.g. an `implements`
/// reference) resolves through the first packaged namespace in the set.
pub(crate) fn multiname_qname(pool: &Pool, index: Name) -> Option<String> {
    use swf::avm2::types::Multiname;
    match pool.multinames.get(index.0.checked_sub(1)? as usize)? {
        Multiname::QName { namespace, name } | Multiname::QNameA { namespace, name } => {
            let package = namespace_package(pool, namespace.0)?;
            let name = pool_str(pool, *name)?;
            Some(if package.is_empty() {
                name
            } else {
                format!("{package}.{name}")
            })
        }
        Multiname::Multiname {
            namespace_set,
            name,
        } => {
            let set = pool
                .namespace_sets
                .get(namespace_set.0.checked_sub(1)? as usize)?;
            let name = pool_str(pool, *name)?;
            for namespace in set {
                if let Some(package) = namespace_package(pool, namespace.0)
                    && !package.is_empty()
                {
                    return Some(format!("{package}.{name}"));
                }
            }
            None
        }
        _ => None,
    }
}

/// Bare member name of a multiname index (qualifier ignored).
pub(crate) fn multiname_name(pool: &Pool, index: Name) -> Option<String> {
    use swf::avm2::types::Multiname;
    match pool.multinames.get(index.0.checked_sub(1)? as usize)? {
        Multiname::QName { name, .. } | Multiname::QNameA { name, .. } => pool_str(pool, *name),
        _ => None,
    }
}

/// One ABC member: name, declared type, writability, and whether it is a
/// plain method (methods are known names but never settable properties).
#[allow(
    clippy::struct_excessive_bools,
    reason = "one flag per harvested trait-metadata bit (writable/method/PercentProxy/Bindable)"
)]
#[derive(Debug, Clone, Default)]
pub(crate) struct MemberInfo {
    pub name: String,
    pub type_name: Option<String>,
    pub writable: bool,
    pub is_method: bool,
    /// The declaring trait carries `[PercentProxy]` (numeric properties
    /// that accept `N%` initializers, e.g. `width`).
    pub percent_proxy: bool,
    /// The declaring trait carries `[Bindable]`.
    pub bindable: bool,
    /// `[Bindable]` change events as `(event name, committing)` in
    /// metadata encounter order (Java `DataBindingFirstPassEvaluator`
    /// `addBindables`/`getEventName`: `event=` attr or single positional
    /// param, else the `propertyChange` default; `style=true` entries
    /// contribute none).
    pub bindable_events: Vec<(String, bool)>,
}

/// Class-level MXML metadata harvested from trait metadata entries.
#[derive(Debug, Clone, Default)]
pub(crate) struct ClassMeta {
    pub default_property: Option<String>,
    /// `(style name, declared type)` in pool order.
    pub styles: Vec<(String, Option<String>)>,
    /// `(excluded name, kind)` from `[Exclude]` entries.
    pub excludes: Vec<(String, String)>,
    /// Effect names from `[Effect]` entries.
    pub effects: Vec<String>,
    /// Event names from `[Event]` entries.
    pub events: Vec<String>,
    /// Class-level `[Deprecated]` (since, replacement, message).
    pub deprecated: Option<(Option<String>, Option<String>, Option<String>)>,
    /// Class-level `[Bindable]`.
    pub bindable: bool,
}

/// One ABC class: typed members plus direct base/interfaces (dotted) and
/// class-level metadata.
#[derive(Debug, Clone, Default)]
pub(crate) struct StoredClass {
    pub members: Vec<MemberInfo>,
    pub base: Option<String>,
    pub interfaces: Vec<String>,
    pub meta: ClassMeta,
}

/// Record every class in one ABC image: instance traits plus the paired
/// class-statics traits (members, base, interfaces), with class-level
/// metadata folded in from the script traits.
pub(crate) fn parse_abc_into(bytes: &[u8], out: &mut HashMap<String, StoredClass>) {
    use swf::avm2::read::Reader;
    let Ok(abc) = Reader::new(bytes).read() else {
        return;
    };
    let pool = &abc.constant_pool;
    for (instance, class) in abc.instances.iter().zip(abc.classes.iter()) {
        let Some(qname) = multiname_qname(pool, instance.name) else {
            continue;
        };
        let mut members: Vec<MemberInfo> = Vec::new();
        let mut meta = ClassMeta::default();
        for trait_ref in instance.traits.iter().chain(class.traits.iter()) {
            harvest_class_meta(pool, &abc, trait_ref, &mut meta, false);
            let Some(name) = multiname_name(pool, trait_ref.name) else {
                continue;
            };
            let info = member_info(pool, &abc, name, trait_ref);
            if let Some(existing) = members.iter_mut().find(|m| m.name == info.name) {
                merge_member(existing, &info);
            } else {
                members.push(info);
            }
        }
        let base = multiname_qname(pool, instance.super_name);
        let interfaces = instance
            .interfaces
            .iter()
            .filter_map(|name| multiname_qname(pool, *name))
            .collect();
        out.insert(
            qname,
            StoredClass {
                members,
                base,
                interfaces,
                meta,
            },
        );
    }
    // Class-level MXML metadata (`DefaultProperty`, `Style`, `Exclude`,
    // `Effect`) hangs off the script traits, not the instance/class
    // traits (verified against framework ABCs): fold each script trait's
    // metadata into the class of the same name.
    for script in &abc.scripts {
        for trait_ref in &script.traits {
            let Some(name) = multiname_qname(pool, trait_ref.name) else {
                continue;
            };
            let Some(stored) = out.get_mut(&name) else {
                continue;
            };
            harvest_class_meta(pool, &abc, trait_ref, &mut stored.meta, true);
        }
    }
}

/// Collect package-level function QNames (dotted) from one ABC image:
/// script-init traits of kind `Method`/`Function` (top-level functions
/// such as `flash.utils.getTimer` — playerglobal emits them as method
/// traits, verified against the `flash/utils/describeType` script).
/// Class traits live on instances, not scripts, so they never appear
/// here. Java records no dependency for resolved free-function calls
/// (`transferDependencies` moves only runtime-unresolved refs into
/// `unit.expressions`), so the harvest filters expression deps that
/// resolve to these names.
pub(crate) fn package_functions_into(bytes: &[u8], out: &mut HashSet<String>) {
    use swf::avm2::read::Reader;
    use swf::avm2::types::TraitKind;
    let Ok(abc) = Reader::new(bytes).read() else {
        return;
    };
    let pool = &abc.constant_pool;
    for script in &abc.scripts {
        for trait_ref in &script.traits {
            if matches!(
                trait_ref.kind,
                TraitKind::Method { .. } | TraitKind::Function { .. }
            ) && let Some(qname) = multiname_qname(pool, trait_ref.name)
            {
                out.insert(qname);
            }
        }
    }
}

/// Fold one trait into a [`MemberInfo`]: slot/const types, getter return
/// and setter parameter types, method tagging, and `PercentProxy`.
fn member_info(
    pool: &Pool,
    abc: &swf::avm2::types::AbcFile,
    name: String,
    trait_ref: &swf::avm2::types::Trait,
) -> MemberInfo {
    use swf::avm2::types::TraitKind;
    let mut info = MemberInfo {
        name,
        ..MemberInfo::default()
    };
    match &trait_ref.kind {
        TraitKind::Slot { type_name, .. } | TraitKind::Const { type_name, .. } => {
            info.type_name = multiname_qname(pool, *type_name);
            info.writable = matches!(trait_ref.kind, TraitKind::Slot { .. });
        }
        TraitKind::Getter { method, .. } => {
            info.type_name = method_return(pool, abc, *method);
        }
        TraitKind::Setter { method, .. } => {
            info.type_name = method_param(pool, abc, *method);
            info.writable = true;
        }
        TraitKind::Method { .. } | TraitKind::Function { .. } | TraitKind::Class { .. } => {
            info.is_method = true;
        }
    }
    info.percent_proxy = trait_ref.metadata.iter().any(|index| {
        abc.metadata
            .get(index.0 as usize)
            .and_then(|md| pool_str(pool, md.name))
            .is_some_and(|name| name == "PercentProxy")
    });
    info.bindable = trait_ref.metadata.iter().any(|index| {
        abc.metadata
            .get(index.0 as usize)
            .and_then(|md| pool_str(pool, md.name))
            .is_some_and(|name| name == "Bindable")
    });
    info.bindable_events = super::component_info::bindable_events_of(pool, abc, trait_ref);
    info
}

/// Merge a same-name trait into the accumulated entry (getter/setter
/// pairs): the pair is writable, preferring the getter's type.
fn merge_member(into: &mut MemberInfo, other: &MemberInfo) {
    if other.writable {
        into.writable = true;
    }
    if into.type_name.is_none() {
        into.type_name.clone_from(&other.type_name);
    }
    if other.percent_proxy {
        into.percent_proxy = true;
    }
    if other.bindable {
        into.bindable = true;
    }
    for event in &other.bindable_events {
        if !into.bindable_events.contains(event) {
            into.bindable_events.push(event.clone());
        }
    }
}

/// Declared return type of a method table entry.
fn method_return(
    pool: &Pool,
    abc: &swf::avm2::types::AbcFile,
    method: swf::avm2::types::Index<swf::avm2::types::Method>,
) -> Option<String> {
    let entry = abc.methods.get(method.0 as usize)?;
    multiname_qname(pool, entry.return_type)
}

/// Declared type of a method's first parameter (setter value type).
fn method_param(
    pool: &Pool,
    abc: &swf::avm2::types::AbcFile,
    method: swf::avm2::types::Index<swf::avm2::types::Method>,
) -> Option<String> {
    let entry = abc.methods.get(method.0 as usize)?;
    let first = entry.params.first()?;
    multiname_qname(pool, first.kind)
}

/// Harvest class-level MXML metadata (`DefaultProperty`, `Style`,
/// `Exclude`, `Effect`) from one trait's metadata entries. Property-level
/// entries (`Inspectable`, `Bindable`, …) are ignored here.
fn harvest_class_meta(
    pool: &Pool,
    abc: &swf::avm2::types::AbcFile,
    trait_ref: &swf::avm2::types::Trait,
    meta: &mut ClassMeta,
    class_level: bool,
) {
    for index in &trait_ref.metadata {
        let Some(entry) = abc.metadata.get(index.0 as usize) else {
            continue;
        };
        let name = pool_str(pool, entry.name).unwrap_or_default();
        let item = |key: &str| {
            entry
                .items
                .iter()
                .find(|item| pool_str(pool, item.key).as_deref() == Some(key))
                .and_then(|item| pool_str(pool, item.value))
        };
        // Unnamed (positional) items carry `key` index 0, which the
        // reader surfaces as an empty name.
        let positional: Vec<String> = entry
            .items
            .iter()
            .filter(|item| pool_str(pool, item.key).is_none_or(|key| key.is_empty()))
            .filter_map(|item| pool_str(pool, item.value))
            .collect();
        match name.as_str() {
            "DefaultProperty" => {
                if meta.default_property.is_none() {
                    meta.default_property = item("").or_else(|| positional.first().cloned());
                }
            }
            "Style" => {
                if let Some(style) = item("name")
                    && !meta.styles.iter().any(|(known, _)| *known == style)
                {
                    meta.styles.push((style, item("type")));
                }
            }
            "Exclude" => {
                if let (Some(excluded), Some(kind)) = (item("name"), item("kind"))
                    && !meta
                        .excludes
                        .iter()
                        .any(|(n, k)| n == &excluded && k == &kind)
                {
                    meta.excludes.push((excluded, kind));
                }
            }
            "Effect" => {
                if let Some(effect) = item("name")
                    && !meta.effects.contains(&effect)
                {
                    meta.effects.push(effect);
                }
            }
            "Event" => {
                if let Some(event) = item("name")
                    && !meta.events.contains(&event)
                {
                    meta.events.push(event);
                }
            }
            "Deprecated" if class_level => {
                if meta.deprecated.is_none() {
                    meta.deprecated = Some((
                        item("since"),
                        item("replacement"),
                        item("message").or_else(|| positional.first().cloned()),
                    ));
                }
            }
            "Bindable" if class_level => {
                meta.bindable = true;
            }
            _ => {}
        }
    }
}
