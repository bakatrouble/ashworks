//! Mini AST standing in for the ASC `*Node` tree.
//!
//! Java counterpart: `macromedia.asc.parser.*Node` (`ProgramNode`,
//! `ClassDefinitionNode`, `VariableDefinitionNode`,
//! `FunctionDefinitionNode`, `MetaDataNode`). Only the shapes the
//! extension passes inspect or rewrite are modelled; generated members
//! carry real AS3 in [`MethodDef::body_summary`] (compilable statement
//! lists, not prose) plus a full [`MethodDef::decl`] declaration so the
//! rewrite step can materialize them into the real tree by parsing.

use std::fmt::Write;

/// `[Bindable(event="x")]` / `[Managed]` / `[Embed]` / … attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    /// e.g. `"Bindable"`, `"Managed"`, `"Embed"`, `"Style"`.
    pub id: String,
    /// Named args, e.g. `event="changed"`.
    pub args: Vec<(String, String)>,
    /// Positional args, e.g. `[Bindable("changed")]`.
    pub positional: Vec<String>,
}

impl Metadata {
    #[must_use]
    pub fn plain(id: &str) -> Self {
        Self {
            id: id.into(),
            args: vec![],
            positional: vec![],
        }
    }

    #[must_use]
    pub fn event(id: &str, event: &str) -> Self {
        Self {
            id: id.into(),
            args: vec![("event".into(), event.into())],
            positional: vec![],
        }
    }

    /// Named `key=` value, e.g. `[Style(name="color")]` → `"color"`.
    #[must_use]
    pub fn value(&self, key: &str) -> Option<&str> {
        self.args
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Render back to AS3 metadata text, e.g.
    /// `[Bindable(event="change")]` or `[HostComponent("spark.Foo")]`.
    /// Args keep insertion order (never `HashMap` iteration).
    #[must_use]
    pub fn render(&self) -> String {
        let mut parts: Vec<String> = self
            .args
            .iter()
            .map(|(k, v)| format!("{k}=\"{v}\""))
            .collect();
        parts.extend(self.positional.iter().map(|v| format!("\"{v}\"")));
        if parts.is_empty() {
            format!("[{}]", self.id)
        } else {
            format!("[{}({})]", self.id, parts.join(", "))
        }
    }

    /// Mirrors `BindableFirstPassEvaluator.getEventName`: named
    /// `event=` wins, else single positional value.
    #[must_use]
    pub fn event_name(&self) -> Option<String> {
        if let Some((_, v)) = self.args.iter().find(|(k, _)| k == "event") {
            return Some(v.clone());
        }
        if self.positional.len() == 1 {
            return Some(self.positional[0].clone());
        }
        None
    }
}

/// A class member. Generated members carry real AS3: [`MethodDef::body_summary`]
/// holds the compilable statement list and [`MethodDef::decl`] the full
/// declaration, so the rewrite step materializes them by parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Member {
    Var(VarDef),
    Getter(GetterDef),
    Setter(SetterDef),
    /// Plain or generated method (e.g. `addEventListener` delegations).
    /// `generated == true` marks second-pass output.
    Method(MethodDef),
}

/// Member visibility (ASC attribute token). Absence of a token is
/// package-internal, matching AS3 semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Visibility {
    Public,
    Protected,
    #[default]
    Internal,
    Private,
}

impl Visibility {
    /// The AS3 keyword the Bindable template's `attributeString`
    /// carries for this visibility.
    #[must_use]
    pub const fn keyword(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Protected => "protected",
            Self::Internal => "internal",
            Self::Private => "private",
        }
    }

    /// Visibility from an ASC attribute list (`public`/`protected`/
    /// `private`/`internal` token; anything else is internal).
    #[must_use]
    pub fn from_attrs(attrs: &ash_asc_parser::ast::Attrs) -> Self {
        if attrs.has_modifier(ash_asc_parser::ast::Modifiers::PUBLIC) {
            Self::Public
        } else if attrs.has_modifier(ash_asc_parser::ast::Modifiers::PROTECTED) {
            Self::Protected
        } else if attrs.has_modifier(ash_asc_parser::ast::Modifiers::PRIVATE) {
            Self::Private
        } else {
            Self::Internal
        }
    }

    #[must_use]
    pub const fn is_public(self) -> bool {
        matches!(self, Self::Public)
    }

    /// Java `ensureNonPublic` (`makeAttrListPrivate`): only `public`
    /// is demoted to `private`; protected/internal/private survive.
    #[must_use]
    pub const fn ensure_non_public(self) -> Self {
        match self {
            Self::Public => Self::Private,
            other => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarDef {
    pub name: String,
    pub ty: String,
    pub is_static: bool,
    pub vis: Visibility,
    pub is_const: bool,
    pub metadata: Vec<Metadata>,
    /// Initializer summary. `None` = no initializer; `Some` carries the
    /// rewritten AS3 expression text (e.g. an `[Embed]` asset class ref).
    /// Mirrors `VariableBindingNode.initializer`.
    pub initializer: Option<String>,
    /// Full AS3 declaration (`[Meta] public var x:T = init;`), when known.
    /// The real lowering leaves this empty (members render from fields);
    /// generated members set it so the rewrite inserts exact source.
    pub decl: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetterDef {
    pub name: String,
    pub ty: String,
    pub is_static: bool,
    pub vis: Visibility,
    pub metadata: Vec<Metadata>,
    /// Full AS3 declaration when known (see [`VarDef::decl`]).
    pub decl: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetterDef {
    pub name: String,
    pub ty: String,
    pub is_static: bool,
    pub vis: Visibility,
    pub metadata: Vec<Metadata>,
    /// Full AS3 declaration when known (see [`VarDef::decl`]).
    pub decl: String,
}

impl VarDef {
    #[must_use]
    pub fn is_public(&self) -> bool {
        self.vis.is_public()
    }
}

impl GetterDef {
    #[must_use]
    pub fn is_public(&self) -> bool {
        self.vis.is_public()
    }
}

impl SetterDef {
    #[must_use]
    pub fn is_public(&self) -> bool {
        self.vis.is_public()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodDef {
    pub name: String,
    /// Real AS3 body: the compilable statement list (was a prose summary).
    pub body_summary: String,
    pub is_static: bool,
    pub generated: bool,
    /// Full AS3 declaration when known (see [`VarDef::decl`]).
    pub decl: String,
}

/// A `{a.b[0]}`-style binding source found in a function body.
/// Stand-in for the `MemberExpressionNode` subtrees
/// `DataBindingFirstPassEvaluator` walks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingExpr {
    pub id: usize,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassDef {
    pub name: String,
    /// Dotted package, e.g. `"mx.controls"`. Empty = top-level script.
    /// Needed by the Signature pass (`P<package>` prefix).
    pub package: String,
    /// Superclass name, if declared. Needed by the Signature pass
    /// (`E<base>`) and Embed compat validation.
    pub super_class: Option<String>,
    /// Attribute words on the class (`public`, `final`, `dynamic`).
    /// Empty renders as `public class`.
    pub attrs: Vec<String>,
    pub metadata: Vec<Metadata>,
    /// Interface list, e.g. `"flash.events.IEventDispatcher"`.
    pub interfaces: Vec<String>,
    pub imports: Vec<String>,
    pub members: Vec<Member>,
    /// Binding expressions found in method bodies.
    pub bindings: Vec<BindingExpr>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Program {
    pub classes: Vec<ClassDef>,
}

impl ClassDef {
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            package: String::new(),
            super_class: None,
            attrs: vec![],
            metadata: vec![],
            interfaces: vec![],
            imports: vec![],
            members: vec![],
            bindings: vec![],
        }
    }

    #[must_use]
    pub fn has_metadata(&self, id: &str) -> bool {
        self.metadata.iter().any(|m| m.id == id)
    }

    #[must_use]
    pub fn member_names(&self) -> Vec<String> {
        self.members
            .iter()
            .map(|m| match m {
                Member::Var(v) => format!("var {}", v.name),
                Member::Getter(g) => format!("get {}", g.name),
                Member::Setter(s) => format!("set {}", s.name),
                Member::Method(m) => format!("fn {}", m.name),
            })
            .collect()
    }
}

/// One-line rendering used by the before/after test snapshots.
#[must_use]
pub fn render(program: &Program) -> String {
    let mut out = String::new();
    for c in &program.classes {
        let _ = write!(out, "class {}", c.name);
        if !c.interfaces.is_empty() {
            let _ = write!(out, " : {}", c.interfaces.join(", "));
        }
        out.push('\n');
        for m in c.member_names() {
            let _ = writeln!(out, "  {m}");
        }
        for b in &c.bindings {
            let _ = writeln!(out, "  binding#{}: {{{}}}", b.id, b.source);
        }
    }
    out
}
