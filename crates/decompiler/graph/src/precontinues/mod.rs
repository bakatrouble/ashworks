// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.precontinues`: graph
//! simplification for detecting loop precontinues (the target of
//! a `continue` in a `for` loop).
//!
//! Java `Node` subclasses share one struct here with a `kind` tag
//! (subclass fields `onTrue`/`onFalse`/`body`/`nodes` become
//! `Option` fields); each Java subclass file is a constructor
//! module (`if_node`, `while_node`, `do_while_node`,
//! `joined_node`) over `node::Node`.

pub mod do_while_node;
pub mod graph_precontinue_detector;
pub mod if_node;
pub mod joined_node;
pub mod node;
pub mod while_node;
