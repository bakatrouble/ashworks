// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.action` — AS2 pipeline.
//! Only the interfaces the graph model items implement are ported
//! in this slice; the AS2 action decompiler proper is a later phase
//! (see `docs/workflow/ffdec-lib-port.md` boundary notes).

pub mod model;
