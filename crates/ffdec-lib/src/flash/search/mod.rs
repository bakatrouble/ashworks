// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.flash.search`:
//! the `MethodId` record consumed by the
//! `getMethodInfos` trait scans (6e-96). The search
//! proper (`ActionScriptSearch` and friends) is a
//! separate seam.

pub mod method_id;

pub use method_id::MethodId;
