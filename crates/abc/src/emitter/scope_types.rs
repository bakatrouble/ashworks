//! Scope + class-under-emission records (split from `emitter`).

use std::collections::HashMap;

use asc_frontend::ast as A;

/// Import + same-file scope for qualifying otherwise-public names
/// (explicit imports, dotted annotations, same-file classes).
#[derive(Clone, Default, Debug)]
pub(crate) struct ImportScope {
    pub(crate) package: String,
    pub(crate) explicit: HashMap<String, String>,
    /// Undotted imports (`import Bar;`): explicit resolution skips
    /// them (same-package), but they still name class definitions for
    /// the constant-initializer cinit drop.
    pub(crate) bare_imports: std::collections::HashSet<String>,
    /// Wildcard-import packages (`import pkg.*`): join every scope set.
    pub(crate) wildcard_packages: Vec<String>,
}

/// A class/interface member for name resolution (own or same-file).
/// `ty` carries the declared type of slot/const members (for typed
/// increments); methods and classes leave it `None`. `ret` carries a
/// method/getter declared return type (call-result typing).
#[derive(Clone, Debug)]
pub(crate) struct MemberDecl {
    pub(crate) name: String,
    pub(crate) attrs: Vec<String>,
    pub(crate) is_static: bool,
    pub(crate) kind: u8,
    pub(crate) ty: Option<A::TypeExpression>,
    pub(crate) ret: Option<A::TypeExpression>,
}

/// Object-first store shapes: instance bare stores initialize; explicit-`this`
/// and scope stores set. `This*` shapes intern their multiname at store time.
#[derive(Clone, Debug)]
pub(crate) enum StoreShape {
    ThisInit(String),
    ThisSet(String),
    /// Inherited instance member by bare name: `findproperty` then
    /// `initproperty` (the reference initializes inherited bare stores too).
    ScopeInit(u32),
    ScopeSet(u32),
    ScopeSetStrict(u32),
}

/// Class under emission, for member resolution and debug regions.
#[derive(Clone, Debug)]
pub(crate) struct CurClass {
    /// Short name (`Class`).
    pub(crate) short: String,
    pub(crate) pkg_uri: String,
    pub(crate) private_ns: u32,
    /// Base chain, most-ancestral first, direct base included, self excluded
    /// (from [`Emitter::class_chain`]).
    pub(crate) chain: Vec<String>,
    /// Class-level `use namespace` names, included in every method's scope set.
    pub(crate) user_ns_names: Vec<String>,
    /// `[Mixin]` class: foreign-receiver runtime-namespace accesses
    /// take the LONG form (namespace load as a find/get pair).
    pub(crate) is_mixin: bool,
}
