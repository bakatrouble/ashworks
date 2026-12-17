//! Member declaration shapes recorded during the walk for
//! stage-gate inherited-conflict resolution (see
//! `inheritconflict`).

/// Member declaration shape recorded for inherited-conflict
/// resolution (see `inheritconflict`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclKind {
    Var,
    Const,
    Method,
    Getter,
    Setter,
}

/// Declared access of a member (for inherited-override
/// namespace checks).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclAccess {
    Public,
    Protected,
    Internal,
    Private,
    Custom(String),
}

impl DeclAccess {
    /// Accessibility ordering for override-narrowing checks
    /// (custom namespaces compare unequal to everything).
    #[must_use]
    pub(crate) fn level(&self) -> u8 {
        match self {
            DeclAccess::Private => 0,
            DeclAccess::Internal => 1,
            DeclAccess::Protected => 2,
            DeclAccess::Public | DeclAccess::Custom(_) => 3,
        }
    }
}

/// One member declaration recorded during the walk for
/// stage-gate inherited-conflict resolution.
#[derive(Clone, Debug)]
pub struct MemberDecl {
    /// Dotted owner name (class/interface/generated script class).
    pub owner: String,
    pub owner_is_interface: bool,
    pub name: String,
    pub kind: DeclKind,
    pub is_static: bool,
    pub is_override: bool,
    /// Name span offset (diagnostic position).
    pub offset: usize,
    /// Definition span offset (static+override error position).
    pub attrs_offset: usize,
    pub access: DeclAccess,
}
