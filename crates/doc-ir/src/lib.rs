//! `ash-doc-ir`: a small owned document IR with a width-aware
//! renderer — the shared layout layer for source printers.
//!
//! A printer builds an owned [`Doc`] tree (text, indent, group,
//! fill, line breaks) from its input tree and
//! [`Doc::render`] lays it out under a [`RenderOptions`] width
//! budget: groups render flat when they fit and broken otherwise,
//! hard lines always break. The IR is lifetime-free (documents own
//! their strings, so printers over borrowed input trees need no
//! coercion) and dependency-free.
//!
//! ```
//! use ash_doc_ir::{Doc, RenderOptions};
//!
//! let doc = Doc::group(Doc::concat([
//!     Doc::text("f("),
//!     Doc::indent(Doc::concat([Doc::soft_line(), Doc::text("a, b")])),
//!     Doc::soft_line(),
//!     Doc::text(")"),
//! ]));
//! assert_eq!(doc.render(&RenderOptions::default()), "f(a, b)");
//! ```
//!
//! Licensed under the Apache License, Version 2.0; see the
//! repository root `LICENSE`.

pub mod doc;
pub mod render;

pub use doc::Doc;
pub use render::{RenderOptions, render};
