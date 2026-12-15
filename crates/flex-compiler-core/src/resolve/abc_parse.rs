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

use super::abc_meta::{harvest_class_meta, member_info, merge_member};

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
    /// `[PercentProxy("...")]` positional value: the property Java swaps
    /// to after a percentage (`TypeTable.getPercentProxy`).
    pub percent_proxy_name: Option<String>,
    /// `[Inspectable(format=...)]` `format` item (`AbstractBuilder.getIsColor`).
    pub format: Option<String>,
    /// `[InstanceType("...")]` positional value, dotted
    /// (`TypeTable.PropertyHelper.getInstanceType`, TypeTable.java:1079-1095).
    pub instance_type: Option<String>,
    /// `[ArrayElementType("...")]` positional value, dotted
    /// (`TypeTable.PropertyHelper.getArrayElementType`; e.g.
    /// `mx.core.IVisualElement` on `mxmlContent`).
    pub array_element_type: Option<String>,
    /// The declaring trait carries `[Bindable]`.
    pub bindable: bool,
    /// `[Bindable]` change events as `(event name, committing)` in
    /// metadata encounter order (Java `DataBindingFirstPassEvaluator`
    /// `addBindables`/`getEventName`: `event=` attr or single positional
    /// param, else the `propertyChange` default; `style=true` entries
    /// contribute none).
    pub bindable_events: Vec<(String, bool)>,
    /// The trait is a `const` trait (Java `findEvents` const suppress,
    /// `DataBindingFirstPassEvaluator.java:921-933`).
    pub is_const: bool,
    /// The trait comes from the paired class (statics) trait list
    /// (Java `checkForStaticProperty`,
    /// `DataBindingFirstPassEvaluator.java:166-173`).
    pub is_static: bool,
    /// The trait carries `[Bindable(style="true")]` (Java `addBindables`
    /// style branch, `DataBindingFirstPassEvaluator.java:137-144`).
    pub bindable_style: bool,
    /// The trait is a getter (Java `getGetter` lookup,
    /// `DataBindingFirstPassEvaluator.java:786-800,947`).
    pub is_getter: bool,
    /// The trait is a setter (Java `getSetter` lookup, `:802-815,963`).
    pub is_setter: bool,
}

/// Class-level MXML metadata harvested from trait metadata entries.
#[derive(Debug, Clone, Default)]
pub(crate) struct ClassMeta {
    pub default_property: Option<String>,
    /// `(style name, declared type, format)` in pool order. The format
    /// is `[Style(format=...)]`'s item (`AbstractBuilder.getIsColor(Style)`).
    pub styles: Vec<(String, Option<String>, Option<String>)>,
    /// `(excluded name, kind)` from `[Exclude]` entries.
    pub excludes: Vec<(String, String)>,
    /// Effect names from `[Effect]` entries.
    pub effects: Vec<String>,
    /// Event names from `[Event]` entries.
    pub events: Vec<String>,
    /// `(event name, type)` from `[Event(name,type)]` entries; the type
    /// defaults to `flash.events.Event` when the item is absent (Java
    /// `TypeTable.EventListHelper`, `SymbolTable.EVENT`).
    pub event_types: Vec<(String, String)>,
    /// Carries `[IMXMLObject]` class metadata (`ValueInitializer`).
    pub imxmlobject: bool,
    /// Class-level `[Deprecated]` (since, replacement, message).
    pub deprecated: Option<(Option<String>, Option<String>, Option<String>)>,
    /// Class-level `[Bindable]`.
    pub bindable: bool,
    /// Class-level `[Bindable]` change events in encounter order
    /// (Java `addBindables` on class metadata,
    /// `DataBindingFirstPassEvaluator.java:903-904`).
    pub bindable_events: Vec<(String, bool)>,
    /// `[Frame(factoryClass="…")]` value (Java
    /// `TypeTable.getLoaderClass`).
    pub frame_factory_class: Option<String>,
}

/// One ABC class: typed members plus direct base/interfaces (dotted) and
/// class-level metadata.
#[derive(Debug, Clone, Default)]
pub(crate) struct StoredClass {
    pub members: Vec<MemberInfo>,
    pub base: Option<String>,
    pub interfaces: Vec<String>,
    pub meta: ClassMeta,
    /// Per-trait namespace/access detail for inherited-slot matching
    /// (`FlowAnalyzer` variable-definition check), merged by
    /// (name, static) with namespace union across accessors.
    pub member_details: Vec<asc_frontend::typed::MemberDetail>,
    pub is_interface: bool,
    pub is_final: bool,
}

/// Namespaces of one trait's multiname (QName single, Multiname set),
/// mapped to ASC namespace identities (`ObjectValue` namespace kinds
/// the reference builds when loading ABC traits).
fn trait_namespaces(pool: &Pool, index: Name) -> Vec<asc_frontend::typed::NamespaceView> {
    use asc_frontend::typed::{NamespaceView, NsKind};
    use swf::avm2::types::{Multiname, Namespace};
    let view = |namespace_index: u32| -> Option<NamespaceView> {
        let namespace = pool
            .namespaces
            .get(namespace_index.checked_sub(1)? as usize)?;
        let text = match namespace {
            Namespace::Namespace(name)
            | Namespace::Package(name)
            | Namespace::PackageInternal(name)
            | Namespace::Protected(name)
            | Namespace::Explicit(name)
            | Namespace::StaticProtected(name)
            | Namespace::Private(name) => pool_str(pool, *name)?,
        };
        Some(match namespace {
            Namespace::Private(_) => NamespaceView {
                kind: NsKind::Private,
                uri: text,
            },
            Namespace::Protected(_) => NamespaceView {
                kind: NsKind::Protected,
                uri: text,
            },
            Namespace::StaticProtected(_) => NamespaceView {
                kind: NsKind::StaticProtected,
                uri: text,
            },
            Namespace::PackageInternal(_) => NamespaceView::internal(&text),
            Namespace::Package(_) => NamespaceView {
                kind: NsKind::Public,
                uri: text,
            },
            Namespace::Namespace(_) | Namespace::Explicit(_) => NamespaceView {
                kind: NsKind::Custom,
                uri: text,
            },
        })
    };
    let multiname = index
        .0
        .checked_sub(1)
        .and_then(|i| pool.multinames.get(i as usize));
    match multiname {
        Some(Multiname::QName { namespace, .. } | Multiname::QNameA { namespace, .. }) => {
            view(namespace.0).into_iter().collect()
        }
        Some(Multiname::Multiname { namespace_set, .. }) => namespace_set
            .0
            .checked_sub(1)
            .and_then(|i| pool.namespace_sets.get(i as usize))
            .map_or_else(Vec::new, |set| {
                set.iter().filter_map(|ns| view(ns.0)).collect()
            }),
        _ => Vec::new(),
    }
}

/// Parameter/value types for one trait, from its ABC method or
/// slot type (`ConstantEvaluator` argument-coercion expected types,
/// `ArgumentListNode`): printed dotted forms, `*` for any/rest.
fn trait_sig_types(
    pool: &Pool,
    methods: &[swf::avm2::types::Method],
    kind: &swf::avm2::types::TraitKind,
) -> (Vec<String>, Option<String>, bool) {
    use swf::avm2::types::{MethodFlags, TraitKind};
    let type_name =
        |index: swf::avm2::types::Index<swf::avm2::types::Multiname>| multiname_qname(pool, index);
    let method_sig = |index: swf::avm2::types::Index<swf::avm2::types::Method>| {
        // `Index<Method>` is already a 0-based vec index in this
        // reader (same convention as `abc_meta::member_info`).
        let Some(method) = methods.get(index.0 as usize) else {
            return (Vec::new(), None);
        };
        let rest = method.flags.contains(MethodFlags::NEED_REST);
        let last = method.params.len().saturating_sub(1);
        // Native varargs methods (`Array.push`) carry the rest flag
        // with no declared parameter entries.
        if rest && method.params.is_empty() {
            return (vec!["...".to_string()], type_name(method.return_type));
        }
        let params = method
            .params
            .iter()
            .enumerate()
            .map(|(at, param)| {
                if rest && at == last {
                    "...".to_string()
                } else {
                    let ty = type_name(param.kind).unwrap_or_else(|| "*".to_string());
                    if param.default_value.is_some() {
                        format!("?{ty}")
                    } else {
                        ty
                    }
                }
            })
            .collect();
        (params, type_name(method.return_type))
    };
    match kind {
        TraitKind::Slot { type_name: at, .. } | TraitKind::Const { type_name: at, .. } => {
            (Vec::new(), type_name(*at), false)
        }
        TraitKind::Method { method, .. } => {
            let (params, value) = method_sig(*method);
            (params, value, true)
        }
        TraitKind::Function { function, .. } => {
            let (params, value) = method_sig(*function);
            (params, value, true)
        }
        TraitKind::Getter { method, .. } => {
            let (_, value) = method_sig(*method);
            (Vec::new(), value, false)
        }
        TraitKind::Setter { method, .. } => {
            let (params, _) = method_sig(*method);
            (params, None, false)
        }
        TraitKind::Class { .. } => (Vec::new(), None, false),
    }
}

/// Merge one trait into the detail list by (name, static).
#[allow(
    clippy::too_many_arguments,
    reason = "single call site merging ABC trait parts (kind/static/signature); bundling would obscure the merge"
)]
fn merge_trait_detail(
    details: &mut Vec<asc_frontend::typed::MemberDetail>,
    name: &str,
    namespaces: Vec<asc_frontend::typed::NamespaceView>,
    kind: &swf::avm2::types::TraitKind,
    is_static: bool,
    param_types: Vec<String>,
    value_type: Option<String>,
    is_method_trait: bool,
) {
    use asc_frontend::typed::MemberDetail;
    use swf::avm2::types::TraitKind;
    let (has_get, has_set, has_method, is_const) = match kind {
        TraitKind::Slot { .. } => (true, true, false, false),
        TraitKind::Const { .. } => (true, false, false, true),
        TraitKind::Getter { .. } => (true, false, false, false),
        TraitKind::Setter { .. } => (false, true, false, false),
        TraitKind::Method { .. } | TraitKind::Function { .. } => (false, false, true, false),
        TraitKind::Class { .. } => return,
    };
    if let Some(existing) = details
        .iter_mut()
        .find(|d| d.name == name && d.is_static == is_static)
    {
        for ns in namespaces {
            if !existing.namespaces.contains(&ns) {
                existing.namespaces.push(ns);
            }
        }
        existing.has_get |= has_get;
        existing.has_set |= has_set;
        existing.has_method |= has_method;
        existing.is_const |= is_const;
        if (is_method_trait || existing.param_types.is_empty()) && !param_types.is_empty() {
            existing.param_types.clone_from(&param_types);
        }
        if existing.value_type.is_none() {
            existing.value_type.clone_from(&value_type);
        }
    } else {
        details.push(MemberDetail {
            name: name.to_string(),
            namespaces,
            has_get,
            has_set,
            has_method,
            is_static,
            is_const,
            param_types,
            value_type,
        });
    }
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
        let mut member_details: Vec<asc_frontend::typed::MemberDetail> = Vec::new();
        let mut meta = ClassMeta::default();
        for (is_static, traits) in [
            (false, instance.traits.iter().collect::<Vec<_>>()),
            (true, class.traits.iter().collect::<Vec<_>>()),
        ] {
            for trait_ref in traits {
                harvest_class_meta(pool, &abc, trait_ref, &mut meta, false);
                let Some(name) = multiname_name(pool, trait_ref.name) else {
                    continue;
                };
                let (param_types, value_type, is_method_trait) =
                    trait_sig_types(pool, &abc.methods, &trait_ref.kind);
                merge_trait_detail(
                    &mut member_details,
                    &name,
                    trait_namespaces(pool, trait_ref.name),
                    &trait_ref.kind,
                    is_static,
                    param_types,
                    value_type,
                    is_method_trait,
                );
                let info = member_info(pool, &abc, name, trait_ref, is_static);
                if let Some(existing) = members.iter_mut().find(|m| m.name == info.name) {
                    merge_member(existing, &info);
                } else {
                    members.push(info);
                }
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
                member_details,
                is_interface: instance.is_interface,
                is_final: instance.is_final,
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
