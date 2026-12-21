//! Source spans (`Span`/`Spanned`/`FileId`).
//!
//! Portions derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/span.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: moved verbatim; module
//! docs added.

use ash_ids::NodeId;
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use std::fmt;
use std::ops::Deref;

#[derive(Clone)]
pub struct Spanned<T> {
    pub span: Span,
    /// Per-file node id assigned by the post-parse numbering walk
    /// (`crate::as2::ast::number_nodes`); `NodeId(0)` (unnumbered) for
    /// hand-built nodes and for the HIR side, which shares this
    /// wrapper. Ignored by `Debug`/`Serialize`/`PartialEq` so oracle
    /// dumps and serialized forms are unchanged by numbering.
    pub id: NodeId,
    pub value: T,
}

impl<T> Spanned<T> {
    #[must_use]
    pub fn new(span: Span, value: T) -> Self {
        Self {
            span,
            id: NodeId::new(0),
            value,
        }
    }

    #[must_use]
    pub fn with_id(span: Span, id: NodeId, value: T) -> Self {
        Self { span, id, value }
    }
}

impl<T> Deref for Spanned<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.value
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "node id intentionally omitted from dumps (oracle shape)"
)]
impl<T> fmt::Debug for Spanned<T>
where
    T: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Spanned")
            .field("span", &self.span)
            .field("value", &self.value)
            .finish()
    }
}

impl<T> Copy for Spanned<T> where T: Copy {}

impl<T> Serialize for Spanned<T>
where
    T: Serialize,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut s = serializer.serialize_struct("Spanned", 2)?;
        s.serialize_field("span", &self.span)?;
        s.serialize_field("value", &self.value)?;
        s.end()
    }
}

impl<T> PartialEq for Spanned<T>
where
    T: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.span == other.span && self.value == other.value
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct FileId(pub(crate) usize);

impl FileId {
    #[must_use]
    pub const fn new(value: usize) -> Self {
        Self(value)
    }

    /// Raw value.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

impl From<usize> for FileId {
    fn from(value: usize) -> Self {
        Self(value)
    }
}

#[derive(Copy, Clone, Default, PartialEq, Eq, Hash, Serialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub file: Option<FileId>,
}

impl Span {
    #[must_use]
    pub fn new_unchecked(start: usize, end: usize, file: FileId) -> Self {
        Self {
            start,
            end,
            file: Some(file),
        }
    }

    #[must_use]
    pub fn encompassing(a: Span, b: Span) -> Self {
        assert_eq!(
            a.file, b.file,
            "Cannot encompass spans from different files"
        );
        let start = a.start.min(b.start);
        let end = a.end.max(b.end);
        let file = a.file;
        Self { start, end, file }
    }
}

impl fmt::Debug for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (self.start..self.end).fmt(f)
    }
}
