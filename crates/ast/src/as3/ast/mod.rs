//! AST node types mirroring the `macromedia.asc.parser.*Node` family.
//!
//! The Java frontend has ~107 concrete node files; this crate covers the
//! compilable subset plus the E4X/member-form nodes (see
//! §7 for the coverage table). Each type names the Java node(s) it ports in
//! its doc comment so later passes can split them back out without renaming.
//!
//! Every expression carries a [`Span`] (`Expr.kind` + `Expr.span`), mirroring
//! `Node.pos` on every Java node — the semantic pass needs positions for all
//! diagnostics, not just declaration roots.

pub mod attrs;
pub mod build;
pub mod construct;
pub mod expr;
pub mod member;
pub mod meta;
pub mod name_ref;
pub mod program;
pub mod stmt;
pub mod stmt_span;
pub mod ty;

use ash_ids::NodeId;

pub use expr::{AssignOp, BinOp, Expr, ExprKind, ObjectKey, UnOp};

/// Node id of a node no parser numbering pass has reached (hand-built
/// or lowered trees; parsed programs are numbered from 1 by
/// `crate::as3::visit::number_nodes`). `NodeId(0)` is never assigned by the
/// numbering pass, so `0` reads as "unnumbered" everywhere.
pub const UNNUMBERED_NODE: NodeId = NodeId::new(0);
pub use attrs::{Attrs, Modifiers};
pub use member::{
    ClassDef, FunctionDef, FunctionSig, InterfaceDef, InterfaceMember, Iterator, Param, Qualified,
    Selector, SelectorKind, VarBinding, VarDef,
};
pub use meta::{MetaData, MetaItem};
pub use name_ref::{NameSegment, QNameRef};
pub use program::{Import, ImportPath, Package, PackageItem, Program};
pub use stmt::{
    BinaryDef, Case, Catch, ForInBinding, ForInit, PragmaArg, PragmaItem, Stmt, StmtKind,
};
pub use ty::{TypeKind, TypeRef};
