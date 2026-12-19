//! AST node types mirroring the `macromedia.asc.parser.*Node` family.
//!
//! The Java frontend has ~107 concrete node files; this crate covers the
//! compilable subset plus the E4X/member-form nodes (see `docs/workflow/spike-asc.md`
//! §7 for the coverage table). Each type names the Java node(s) it ports in
//! its doc comment so later passes can split them back out without renaming.
//!
//! Every expression carries a [`Span`] (`Expr.kind` + `Expr.span`), mirroring
//! `Node.pos` on every Java node — the semantic pass needs positions for all
//! diagnostics, not just declaration roots.

pub mod expr;
pub mod member;
pub mod meta;
pub mod program;
pub mod stmt;

pub use expr::{AssignOp, BinOp, Expr, ExprKind, ObjectKey, UnOp, XmlPart};
pub use member::{
    ClassDef, FunctionDef, FunctionSig, InterfaceDef, InterfaceMember, Iterator, Param, Qualified,
    Selector, SelectorKind, VarBinding, VarDef,
};
pub use meta::{MetaData, MetaItem};
pub use program::{Attrs, Import, Package, PackageItem, Program, TypeExpression};
pub use stmt::{BinaryDef, Case, Catch, ForInBinding, ForInit, PragmaArg, PragmaItem, Stmt};
