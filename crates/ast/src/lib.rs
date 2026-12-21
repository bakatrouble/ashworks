//! `ash-ast`: the single home for AST definitions — the AS3 tree
//! (`as3`, moved out of `asc-parser` together with its visitors,
//! node numbering, and trivia side-table types), the AS2 tree
//! (`as2`, moved out of `ash-as2`), and the shared XML tree (`xml`,
//! generic over `{…}` holes).
//!
//! The parsers (`ash-asc-parser`, `ash-as2`) depend on this crate
//! and build these types; printers and semantic passes consume
//! them from here. Node identity (`NodeId`/`Symbol`) stays in
//! `ash-ids`, as before.
//!
//! Licensed under the Apache License, Version 2.0; see the
//! repository root `LICENSE`.

pub mod as2;
pub mod as3;
pub mod xml;
