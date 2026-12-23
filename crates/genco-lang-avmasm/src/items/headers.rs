//! AVM2 header items: method, body, and trait/class
//! headers. These render the directive lines that frame a
//! method body in an ABC listing; every value (multiname
//! texts, flag names, default-value texts) is
//! caller-rendered — the crate owns only the line shapes
//! and their nesting.
//!
//! Header items are indent-neutral: they emit their own
//! internal indent/unindent token pairs and leave the
//! stream's indentation as they found it, so callers
//! compose them freely inside [`crate::ListingItem`] or
//! [`crate::MethodListingItem`] blocks.

use serde::Serialize;

use crate::FormatOptions;
use crate::items::{ItemFormat, KeywordLine, quoted};
use genco::fmt;

/// Method header lines (`MethodInfo.toASMSource` shape):
/// `name`, `flag`×n, `param`×n, `paramname`×n,
/// `optional`×n, `returns`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct MethodHeaderItem {
    /// Method name (raw string, quoted by the item), or
    /// `None` for `name null`.
    pub name: Option<String>,
    /// Flag labels in emission order (`NATIVE`,
    /// `HAS_OPTIONAL`, …), each rendered `flag <label>`.
    pub flags: Vec<String>,
    /// Parameter type texts (multiname texts or `null`),
    /// each rendered `param <type>`.
    pub params: Vec<String>,
    /// Parameter names; empty when the method carries no
    /// parameter names. `None` renders `paramname null`,
    /// `Some` renders the quoted name.
    pub param_names: Vec<Option<String>>,
    /// Optional-default texts (value-kind renderings such
    /// as `Integer(3)`), each rendered `optional <text>`.
    pub optional: Vec<String>,
    /// Return type text (multiname text, `*`, `void`, or
    /// `null` as rendered by the caller).
    pub returns: String,
}

impl MethodHeaderItem {
    /// Wrap in a token stream.
    #[must_use]
    pub fn tokens(self) -> crate::Tokens {
        let mut result = crate::Tokens::new();
        result.append(self);
        result
    }
}

impl ItemFormat for MethodHeaderItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = crate::Tokens::new();
        let name = match &self.name {
            None => "null".to_owned(),
            Some(name) => quoted(name),
        };
        tokens.append(KeywordLine::new("name", &name));
        for flag in &self.flags {
            tokens.push();
            tokens.append(KeywordLine::new("flag", flag));
        }
        for param in &self.params {
            tokens.push();
            tokens.append(KeywordLine::new("param", param));
        }
        for param_name in &self.param_names {
            tokens.push();
            let text = match param_name {
                None => "null".to_owned(),
                Some(name) => quoted(name),
            };
            tokens.append(KeywordLine::new("paramname", &text));
        }
        for optional in &self.optional {
            tokens.push();
            tokens.append(KeywordLine::new("optional", optional));
        }
        tokens.push();
        tokens.append(KeywordLine::new("returns", &self.returns));
        tokens.format(out, config, format)
    }
}

/// Method-body numeric header lines: `maxstack`,
/// `localcount`, `initscopedepth`, `maxscopedepth`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct BodyHeaderItem {
    /// Maximum stack size.
    pub max_stack: u32,
    /// Local register count.
    pub local_count: u32,
    /// Initial scope depth.
    pub init_scope_depth: u32,
    /// Maximum scope depth.
    pub max_scope_depth: u32,
}

impl BodyHeaderItem {
    /// Wrap in a token stream.
    #[must_use]
    pub fn tokens(self) -> crate::Tokens {
        let mut result = crate::Tokens::new();
        result.append(self);
        result
    }
}

impl ItemFormat for BodyHeaderItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = crate::Tokens::new();
        for (keyword, value) in [
            ("maxstack", self.max_stack),
            ("localcount", self.local_count),
            ("initscopedepth", self.init_scope_depth),
            ("maxscopedepth", self.max_scope_depth),
        ] {
            if !tokens.is_empty() {
                tokens.push();
            }
            tokens.append(KeywordLine::new(keyword, &value.to_string()));
        }
        tokens.format(out, config, format)
    }
}

/// Trait kind keyword (`trait <kind> <name>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum TraitKind {
    /// `trait slot …` (then `slotid`, `type`, optional `value`).
    Slot,
    /// `trait const …` (same tail as slot).
    Const,
    /// `trait method …` (then `dispid`).
    Method,
    /// `trait getter …` (then `dispid`).
    Getter,
    /// `trait setter …` (then `dispid`).
    Setter,
    /// `trait function …` (then `slotid`).
    Function,
    /// `trait class …` (then `slotid` and a class block).
    Class,
}

impl TraitKind {
    /// The listing keyword for this kind.
    #[must_use]
    pub const fn keyword(self) -> &'static str {
        match self {
            TraitKind::Slot => "slot",
            TraitKind::Const => "const",
            TraitKind::Method => "method",
            TraitKind::Getter => "getter",
            TraitKind::Setter => "setter",
            TraitKind::Function => "function",
            TraitKind::Class => "class",
        }
    }
}

/// One trait metadata block: `metadata "<name>"`, then
/// `item <key> <value>` lines (`null` for `None`), then
/// `end ; metadata`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct TraitMetadata {
    /// Metadata name (raw string, quoted by the item).
    pub name: String,
    /// Key/value pairs in emission order; `None` renders
    /// `null`, `Some` renders the quoted string.
    pub items: Vec<(Option<String>, Option<String>)>,
}

/// The instance block nested in a class trait header.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct ClassInfo {
    /// Instance name text (multiname text).
    pub instance: String,
    /// Superclass name text (multiname text).
    pub super_name: String,
    /// Interface name texts (multiname texts).
    pub implements: Vec<String>,
    /// Class flag labels (`SEALED`, `FINAL`, …).
    pub flags: Vec<String>,
    /// Protected-namespace text, when present.
    pub protected_ns: Option<String>,
}

/// A trait header block (Java `Trait.convertTraitHeader`
/// shape): `trait <kind> <name>`, flag lines, metadata
/// blocks, then the kind-specific tail (`dispid` /
/// `slotid` / `type` / `value` / class block).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct TraitHeaderItem {
    /// Trait kind.
    pub kind: TraitKind,
    /// Trait name text (multiname text).
    pub name: String,
    /// Flag labels in emission order (`FINAL`,
    /// `OVERRIDE`, `METADATA`, `0x8`, …).
    pub flags: Vec<String>,
    /// Metadata blocks in order.
    pub metadata: Vec<TraitMetadata>,
    /// Slot id (slot/const/function/class) or disp id
    /// (method/getter/setter).
    pub slot_or_disp: u32,
    /// Type text for slot/const traits; `None` renders
    /// `type null`. Ignored for other kinds.
    pub ty: Option<String>,
    /// Value-kind text for slot/const traits; the `value`
    /// line is emitted only when `Some`. Ignored for other
    /// kinds.
    pub value: Option<String>,
    /// Instance block for class traits; required when
    /// `kind` is [`TraitKind::Class`], ignored otherwise.
    pub class: Option<ClassInfo>,
}

impl TraitHeaderItem {
    /// Wrap in a token stream.
    #[must_use]
    pub fn tokens(self) -> crate::Tokens {
        let mut result = crate::Tokens::new();
        result.append(self);
        result
    }
}

fn metadata_operand(value: Option<&String>) -> String {
    match value {
        None => "null".to_owned(),
        Some(text) => quoted(text),
    }
}

impl ItemFormat for TraitHeaderItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = crate::Tokens::new();
        tokens.append(KeywordLine::new(
            "trait",
            &format!("{} {}", self.kind.keyword(), self.name),
        ));
        tokens.indent();
        for flag in &self.flags {
            tokens.push();
            tokens.append(KeywordLine::new("flag", flag));
        }
        for metadata in &self.metadata {
            tokens.push();
            tokens.append(KeywordLine::new("metadata", &quoted(&metadata.name)));
            tokens.indent();
            for (key, value) in &metadata.items {
                tokens.push();
                tokens.append(KeywordLine::new(
                    "item",
                    &format!(
                        "{} {}",
                        metadata_operand(key.as_ref()),
                        metadata_operand(value.as_ref())
                    ),
                ));
            }
            tokens.unindent();
            tokens.push();
            tokens.append(KeywordLine::new("end", "; metadata"));
        }
        let id_keyword = match self.kind {
            TraitKind::Method | TraitKind::Getter | TraitKind::Setter => "dispid",
            TraitKind::Slot | TraitKind::Const | TraitKind::Function | TraitKind::Class => "slotid",
        };
        tokens.push();
        tokens.append(KeywordLine::new(id_keyword, &self.slot_or_disp.to_string()));
        match self.kind {
            TraitKind::Slot | TraitKind::Const => {
                tokens.push();
                tokens.append(KeywordLine::new(
                    "type",
                    self.ty.as_deref().unwrap_or("null"),
                ));
                if let Some(value) = &self.value {
                    tokens.push();
                    tokens.append(KeywordLine::new("value", value));
                }
            }
            TraitKind::Class => {
                if let Some(class) = &self.class {
                    tokens.push();
                    tokens.append(KeywordLine::new("class", ""));
                    tokens.indent();
                    tokens.push();
                    tokens.append(KeywordLine::new("instance", &class.instance));
                    tokens.indent();
                    tokens.push();
                    tokens.append(KeywordLine::new("extends", &class.super_name));
                    for iface in &class.implements {
                        tokens.push();
                        tokens.append(KeywordLine::new("implements", iface));
                    }
                    for flag in &class.flags {
                        tokens.push();
                        tokens.append(KeywordLine::new("flag", flag));
                    }
                    if let Some(ns) = &class.protected_ns {
                        tokens.push();
                        tokens.append(KeywordLine::new("protectedns", ns));
                    }
                    tokens.unindent();
                    tokens.push();
                    tokens.append(KeywordLine::new("end", "; instance"));
                    tokens.unindent();
                    tokens.push();
                    tokens.append(KeywordLine::new("end", "; class"));
                }
            }
            TraitKind::Method | TraitKind::Getter | TraitKind::Setter | TraitKind::Function => {}
        }
        tokens.unindent();
        tokens.format(out, config, format)
    }
}
