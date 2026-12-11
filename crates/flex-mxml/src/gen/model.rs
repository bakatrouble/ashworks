//! Component model for MXML validation: the per-class member/style/effect
//! tables the reference builder reads from its type table, plus the
//! validation-error sink the lowering fills.
//!
//! The data is harvested from SWC ABC traits by `flex-compiler-core` (which
//! owns the SWC context) and handed in through [`GenOptions`]; this crate
//! only defines the shape and the checks' view of it.

use std::collections::{HashMap, HashSet};

/// One settable (or readable) component property.
#[derive(Debug, Clone, Default)]
pub struct PropertyInfo {
    /// Declared type, dotted (`String`, `mx.core.IUIComponent`, …).
    pub type_name: Option<String>,
    /// Slots, constants with setters, and setter/getter pairs accept MXML
    /// initializers; getter-only members are read-only.
    pub writable: bool,
    /// The declaring trait carries `[PercentProxy]` (numeric properties
    /// that accept `N%` initializers, e.g. `width`).
    pub percent_proxy: bool,
}

/// Merged component view for one class: subclass entries win, styles and
/// excludes accumulate down the chain, effects union.
#[derive(Debug, Clone, Default)]
pub struct ComponentInfo {
    /// Settable/readable properties by name (methods excluded).
    pub properties: HashMap<String, PropertyInfo>,
    /// Method names (known but never settable; suppress unknown-attribute
    /// errors without further validation).
    pub methods: HashSet<String>,
    /// Style name to declared type.
    pub styles: HashMap<String, Option<String>>,
    /// Effect names.
    pub effects: HashSet<String>,
    /// `(name, kind)` pairs from `[Exclude]` entries.
    pub excludes: Vec<(String, String)>,
    /// `[DefaultProperty]` value, if any.
    pub default_property: Option<String>,
    /// Base-chain plus interface closure (dotted QNames, excluding self),
    /// for child-to-target assignability checks.
    pub ancestors: HashSet<String>,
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

/// One positioned MXML validation diagnostic, rendered by the driver as
/// `{path}(line): Error: {message}` plus the source-line excerpt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub line: u32,
    pub message: String,
}
