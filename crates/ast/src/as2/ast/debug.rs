//! `StatementKind` `Debug` formatting (Rascal-oracle-compatible
//! dump shape; see the impl comment).

use super::StatementKind;
use std::fmt;

// Manual `Debug` (rather than derived) so the Rascal-oracle dump
// shape is preserved byte-for-byte: an unlabeled `Break`/`Continue`
// prints as the old unit variant (`Break`), not `Break(None)`.
impl fmt::Debug for StatementKind {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per variant mirrors the derived impl it replaces"
    )]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Declare(v) => f.debug_tuple("Declare").field(v).finish(),
            Self::Return(v) => f.debug_tuple("Return").field(v).finish(),
            Self::Throw(v) => f.debug_tuple("Throw").field(v).finish(),
            Self::Expr(v) => f.debug_tuple("Expr").field(v).finish(),
            Self::Block(v) => f.debug_tuple("Block").field(v).finish(),
            Self::ForIn { condition, body } => f
                .debug_struct("ForIn")
                .field("condition", condition)
                .field("body", body)
                .finish(),
            Self::While { condition, body } => f
                .debug_struct("While")
                .field("condition", condition)
                .field("body", body)
                .finish(),
            Self::If { condition, yes, no } => f
                .debug_struct("If")
                .field("condition", condition)
                .field("yes", yes)
                .field("no", no)
                .finish(),
            Self::Break(None) => write!(f, "Break"),
            Self::Break(Some(label)) => f.debug_tuple("Break").field(label).finish(),
            Self::Continue(None) => write!(f, "Continue"),
            Self::Continue(Some(label)) => f.debug_tuple("Continue").field(label).finish(),
            Self::Try(v) => f.debug_tuple("Try").field(v).finish(),
            Self::WaitForFrame {
                frame,
                scene,
                if_loaded,
            } => f
                .debug_struct("WaitForFrame")
                .field("frame", frame)
                .field("scene", scene)
                .field("if_loaded", if_loaded)
                .finish(),
            Self::TellTarget { target, body } => f
                .debug_struct("TellTarget")
                .field("target", target)
                .field("body", body)
                .finish(),
            Self::InlinePCode(v) => f.debug_tuple("InlinePCode").field(v).finish(),
            Self::With { target, body } => f
                .debug_struct("With")
                .field("target", target)
                .field("body", body)
                .finish(),
            Self::Switch { target, elements } => f
                .debug_struct("Switch")
                .field("target", target)
                .field("elements", elements)
                .finish(),
            Self::Import(v) => f.debug_tuple("Import").field(v).finish(),
            Self::Interface {
                name,
                extends,
                body,
            } => f
                .debug_struct("Interface")
                .field("name", name)
                .field("extends", extends)
                .field("body", body)
                .finish(),
            Self::Class {
                name,
                extends,
                implements,
                members,
            } => f
                .debug_struct("Class")
                .field("name", name)
                .field("extends", extends)
                .field("implements", implements)
                .field("members", members)
                .finish(),
            Self::Include(v) => f.debug_tuple("Include").field(v).finish(),
            Self::DoWhile { condition, body } => f
                .debug_struct("DoWhile")
                .field("condition", condition)
                .field("body", body)
                .finish(),
            Self::TimelineHandler {
                clip_event,
                event,
                body,
            } => f
                .debug_struct("TimelineHandler")
                .field("clip_event", clip_event)
                .field("event", event)
                .field("body", body)
                .finish(),
            Self::IntrinsicClass {
                name,
                extends,
                implements,
                members,
            } => f
                .debug_struct("IntrinsicClass")
                .field("name", name)
                .field("extends", extends)
                .field("implements", implements)
                .field("members", members)
                .finish(),
            Self::Error => write!(f, "Error"),
            Self::Labeled { label, body } => f
                .debug_struct("Labeled")
                .field("label", label)
                .field("body", body)
                .finish(),
            Self::StrictMode => write!(f, "StrictMode"),
            Self::RawText(v) => f.debug_tuple("RawText").field(v).finish(),
            Self::Placeholder(v) => f.debug_tuple("Placeholder").field(v).finish(),
            Self::Comment(v) => f.debug_tuple("Comment").field(v).finish(),
        }
    }
}
