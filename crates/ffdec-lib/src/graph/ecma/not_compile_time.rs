// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.ecma.NotCompileTime`.
//!
//! Java's `public static NotCompileTime INSTANCE`
//! singleton (private constructor) becomes a per-thread
//! `Rc` singleton here (`Rc` values cannot live in a
//! static; mirrors `ObjectType::empty_object`). The
//! value rides in the execute domains as
//! `EcmaValue::NotCompileTime` (unified  — the
//! Simple deobfuscator previously used the string
//! `"not_compile_time"` (this type's Java `toString`)
//! as a stand-in sentinel).

use std::cell::RefCell;
use std::rc::Rc;

/// Not statically computable value (Java
/// `NotCompileTime`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotCompileTime {
    /// Java `INSTANCE` field presence marker (the Java
    /// class has no instance state).
    _private: (),
}

impl NotCompileTime {
    /// The singleton as an `EcmaValue` (execute-domain
    /// push form).
    #[must_use]
    pub fn value() -> crate::graph::eval_value::EcmaValue {
        crate::graph::eval_value::EcmaValue::NotCompileTime(Self::instance())
    }

    /// The singleton instance (Java `INSTANCE`).
    #[must_use]
    pub fn instance() -> Rc<Self> {
        thread_local! {
            static INSTANCE: RefCell<Option<Rc<NotCompileTime>>> =
                const { RefCell::new(None) };
        }
        INSTANCE.with(|cell| {
            let mut slot = cell.borrow_mut();
            slot.get_or_insert_with(|| Rc::new(Self { _private: () }))
                .clone()
        })
    }
}

impl std::fmt::Display for NotCompileTime {
    /// Java `toString()` returns `"not_compile_time"`
    /// (NotCompileTime.java:33-36).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not_compile_time")
    }
}
