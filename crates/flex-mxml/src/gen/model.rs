//! Component model for MXML validation: the per-class member/style/effect
//! tables the reference builder reads from its type table, plus the
//! validation-error sink the lowering fills.
//!
//! The data is harvested from SWC ABC traits by `flex-compiler-core` (which
//! owns the SWC context) and handed in through [`GenOptions`]; this crate
//! only defines the shape and the checks' view of it.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// One `@font-face` declaration's loader-relevant face: CSS family
/// plus weight/style descriptors (`PreLink` `fonts` list grouping).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFaceInfo {
    pub family: String,
    pub bold: bool,
    pub italic: bool,
}

/// One settable (or readable) component property.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per harvested trait bit (writable/PercentProxy/Bindable/const/static)"
)]
pub struct PropertyInfo {
    /// Declared type, dotted (`String`, `mx.core.IUIComponent`, …).
    pub type_name: Option<String>,
    /// Slots, constants with setters, and setter/getter pairs accept MXML
    /// initializers; getter-only members are read-only.
    pub writable: bool,
    /// The declaring trait carries `[PercentProxy]` (numeric properties
    /// that accept `N%` initializers, e.g. `width`).
    pub percent_proxy: bool,
    /// `[PercentProxy("...")]`'s positional value: the property Java swaps
    /// to when a percentage was parsed (`TypeTable.PropertyHelper.getPercentProxy`,
    /// `AbstractBuilder.getPercentProxy`).
    pub percent_proxy_name: Option<String>,
    /// `[Inspectable(format=...)]`'s `format` item. Java's
    /// `AbstractBuilder.getIsColor(Property)` tests it for `"Color"`.
    pub format: Option<String>,
    /// `[InstanceType("...")]` positional value, dotted. Java
    /// `PropertyHelper.getInstanceType` (`TypeTable.java:1073-1092`)
    /// defaults it to `Object`; `Property.getLValueType` (ibid.:1015)
    /// substitutes it for `IDeferredInstance`-typed properties.
    pub instance_type: Option<String>,
    /// `[ArrayElementType("...")]` positional value, dotted
    /// (`TypeTable.PropertyHelper.getArrayElementType`, e.g.
    /// `mx.core.IVisualElement` on `mxmlContent`): drives the
    /// text-rvalue diagnostics naming the element type.
    pub array_element_type: Option<String>,
    /// The declaring trait carries `[Bindable]` (change events exist,
    /// so data binding can watch assignments to it).
    pub bindable: bool,
    /// `[Bindable]` change events as `(event name, committing)` —
    /// empty when the trait carries no `[Bindable]` entry (bare
    /// `[Bindable]` reports the `propertyChange` default).
    pub bindable_events: Vec<(String, bool)>,
    /// The trait is a `const` (Java `findEvents` suppresses const
    /// segments, `DataBindingFirstPassEvaluator.java:921-933`).
    pub is_const: bool,
    /// The trait is a class-static trait (Java `checkForStaticProperty`,
    /// `DataBindingFirstPassEvaluator.java:166-173,939,958,974`).
    pub is_static: bool,
    /// An instance (or static) getter trait exists for the name
    /// (Java `getGetter`, `DataBindingFirstPassEvaluator.java:945-961`).
    /// Harvest merges same-name instance/static traits, so a builtin
    /// getter (`String.length`) can carry merged const/static flags
    /// from its class-trait twin; instance segment resolution uses
    /// the getter/setter pairing to apply the getter bypass
    /// (`:978-984`) instead of the const suppress.
    pub is_getter: bool,
    /// A setter trait exists for the name (pairs with `is_getter`).
    pub is_setter: bool,
}

/// Class-level `[Deprecated(...)]` metadata (`AbstractBuilder`
/// deprecation selection): at most one of the message shapes fires.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeprecatedInfo {
    /// `since="4.0"` item, if any.
    pub since: Option<String>,
    /// `replacement="SolidColorStroke"` item, if any.
    pub replacement: Option<String>,
    /// `message="…"` or positional item, if any.
    pub message: Option<String>,
}

impl DeprecatedInfo {
    /// Reference warning text for `name` (`checkLogDeprecationWarning`
    /// selection; all-empty metadata still logs the default shape).
    #[must_use]
    pub fn warning_text(&self, name: &str) -> String {
        let filled = |value: &Option<String>| {
            value
                .as_deref()
                .filter(|value| !value.is_empty())
                .map(str::to_string)
        };
        let since = filled(&self.since);
        let replacement = filled(&self.replacement);
        if let Some(message) = filled(&self.message) {
            return message;
        }
        match (since, replacement) {
            (Some(since), Some(replacement)) => {
                format!("'{name}' has been deprecated since {since}.  Please use '{replacement}'.")
            }
            (None, Some(replacement)) => {
                format!("'{name}' has been deprecated.  Please use '{replacement}'.")
            }
            (Some(since), None) => format!("'{name}' has been deprecated since {since}."),
            (None, None) => format!("'{name}' has been deprecated."),
        }
    }
}

/// Merged component view for one class: subclass entries win, styles and
/// excludes accumulate down the chain, effects union.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ComponentInfo {
    /// Settable/readable properties by name (methods excluded).
    pub properties: HashMap<String, PropertyInfo>,
    /// Method names (known but never settable; suppress unknown-attribute
    /// errors without further validation).
    pub methods: HashSet<String>,
    /// `[Bindable]` change events declared on methods by name (Java
    /// `findEvents` method branch,
    /// `DataBindingFirstPassEvaluator.java:990-1011`; drives written
    /// `FunctionReturnWatcher`s).
    pub method_bindable_events: HashMap<String, Vec<(String, bool)>>,
    /// Methods carrying `[Bindable(style="true")]` (Java `addBindables`
    /// style branch sets `FunctionReturnWatcher.isStyleWatcher`,
    /// `DataBindingFirstPassEvaluator.java:137-144`).
    pub style_methods: HashSet<String>,
    /// Declared return types of methods by name (Java `pushSrcType` for
    /// a member access on a call result reads the call ref's type,
    /// `DataBindingFirstPassEvaluator.java:1214-1242,1058-1062`).
    pub method_return_types: HashMap<String, String>,
    /// Class-level `[Bindable]` change events merged across the chain
    /// (Java `watchedClass.getMetaData(BINDABLE, true)` added before any
    /// member events, `DataBindingFirstPassEvaluator.java:903-904`;
    /// `style="true"` entries contribute none to a property watcher).
    pub class_bindable_events: Vec<(String, bool)>,
    /// Style name to declared type.
    pub styles: HashMap<String, Option<String>>,
    /// Style name to `[Style(format=...)]`'s `format` item. Java's
    /// `AbstractBuilder.getIsColor(Style)` tests it for `"Color"`.
    pub style_formats: HashMap<String, Option<String>>,
    /// Effect names.
    pub effects: HashSet<String>,
    /// `(name, kind)` pairs from `[Exclude]` entries.
    pub excludes: Vec<(String, String)>,
    /// `[DefaultProperty]` value, if any.
    pub default_property: Option<String>,
    /// Base-chain plus interface closure (dotted QNames, excluding self),
    /// for child-to-target assignability checks.
    pub ancestors: HashSet<String>,
    /// Event names from `[Event]` class metadata (empty-handler and
    /// event-resolution checks).
    pub events: HashSet<String>,
    /// `[Event(name,type)]`'s `type` (dotted), keyed by event name. Java
    /// defaults to `flash.events.Event` when the item is absent
    /// (`TypeTable.EventListHelper`; `SymbolTable.EVENT`).
    pub event_types: HashMap<String, String>,
    /// Any chain level carries `[IMXMLObject]` class metadata (Java
    /// `ValueInitializer`: `hasMetadata(StandardDefs.MD_IMXMLOBJECT, true)`).
    pub imxmlobject: bool,
    /// Class-level `[Deprecated]` metadata, nearest in the chain.
    pub deprecated: Option<DeprecatedInfo>,
    /// Any chain level carries class-level `[Bindable]`.
    pub class_bindable: bool,
    /// Nearest `[Frame(factoryClass="…")]` value in the chain, if any.
    /// Java `TypeTable.getLoaderClass` (`TypeTable.java:654-664`) reads
    /// it (inherited) to decide loader generation
    /// (`DocumentBuilder.generateLoaderInfo`, `DocumentBuilder.java:
    /// 1253-1273`); `mx.core.Application`/`spark.components.Application`
    /// name `mx.managers.SystemManager`, modules name
    /// `mx.core.FlexModuleFactory`.
    pub frame_factory_class: Option<String>,
}

impl ComponentInfo {
    /// `true` when the attribute names something the class accepts: a
    /// property, method, style, or effect.
    #[must_use]
    pub fn accepts(&self, name: &str) -> bool {
        self.properties.contains_key(name)
            || self.methods.contains(name)
            || self.styles.contains_key(name)
            || self.effects.contains(name)
    }

    /// `true` when the name is excluded with a matching (or empty) kind.
    #[must_use]
    pub fn is_excluded(&self, name: &str, kind: &str) -> bool {
        self.excludes.iter().any(|(excluded, excluded_kind)| {
            excluded == name && (excluded_kind == kind || excluded_kind.is_empty())
        })
    }
}

/// Type-table view the MXML lowering validates against. Implemented by the
/// driver side (which owns the SWC context); `None` answers mean "no
/// information", and the lowering stays silent.
pub trait ComponentModel: std::fmt::Debug + Send + Sync {
    /// Whether the class is a known component (definition exists).
    fn class_exists(&self, qname: &str) -> bool;
    /// Merged component view, or `None` when unknown.
    fn component_info(&self, qname: &str) -> Option<ComponentInfo>;
}

/// Whether `class_name` (the generated class's superclass, i.e. the
/// Java root type) already carries a property named `name`:
/// `MxmlDocument.getDeclarationIterator` suppresses id declarations
/// for such names (`MxmlDocument.java:343-359`), so assignments ride
/// the inherited property instead of redeclaring it. `None` model or
/// unknown class keeps the declaration (no information).
#[must_use]
pub(crate) fn component_has_property(
    model: Option<&std::sync::Arc<dyn ComponentModel>>,
    class_name: &str,
    name: &str,
) -> bool {
    model
        .and_then(|m| m.component_info(class_name))
        .is_some_and(|info| info.properties.contains_key(name))
}

/// One positioned MXML validation diagnostic, rendered by the driver as
/// `{path}(line): Error: {message}` plus the source-line excerpt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub line: u32,
    pub message: String,
}

/// `ComponentBuilder.unknownAttributeError` text: a prefixed name whose
/// namespace URI resolves uses the qualified message with the local
/// part; everything else uses the plain message.
#[must_use]
pub fn unknown_attribute_message(
    name: &str,
    prefix_ns: &[(String, String)],
    class: &str,
) -> String {
    if let Some((prefix, local)) = name.split_once(':')
        && !prefix.is_empty()
    {
        let local = local.split('.').next().unwrap_or(local);
        let uri = prefix_ns
            .iter()
            .find(|(p, _)| p == prefix)
            .map_or("", |(_, uri)| uri.as_str());
        if !uri.is_empty() {
            return format!(
                "Cannot resolve attribute '{local}' in namespace '{uri}' for component type {class}."
            );
        }
        return format!("Cannot resolve attribute '{local}' for component type {class}.");
    }
    format!("Cannot resolve attribute '{name}' for component type {class}.")
}
