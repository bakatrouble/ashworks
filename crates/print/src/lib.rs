//! `ash-print`: source printers for the shared ASTs — the AS3
//! printer ([`as3`]), the AS2 printer ([`as2`]), and the XML
//! printer ([`xml`]) — all rendering through the [`ash_doc_ir`]
//! document IR. Per-language options stay per module.
//!
//! Licensed under the Apache License, Version 2.0; see the
//! repository root `LICENSE`.

pub mod as2;
pub mod as3;
pub mod xml;
