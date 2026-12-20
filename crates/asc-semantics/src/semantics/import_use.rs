//! One recorded `import` statement (split from `core.rs` for the
//! line cap; the facts fields moved with it).

use ash_asc_parser::lexer::Span;

use super::symbols::ScopeId;

/// One `import` statement as collected, in source traversal order.
#[derive(Debug)]
pub(crate) struct ImportUse {
    pub(crate) path: ash_asc_parser::ast::ImportPath,
    /// Separator-dot span for the reference `(line): col:` import position
    /// (`None` for undotted paths — those keep the position-free shape).
    pub(crate) dot: Option<Span>,
    pub(crate) span: Span,
    pub(crate) file: usize,
    /// Scope the import was collected in (the lexical site the
    /// `typed` import facts classify).
    pub(crate) scope: ScopeId,
    /// Dotted name of the enclosing class when this import is a
    /// direct class-body member; `None` at every other site.
    pub(crate) class_body: Option<String>,
}
