// SPDX-License-Identifier: LGPL-3.0-or-later
//! Stand-in for the Java `Configuration` singleton items the
//! decompiler pipeline reads (Java
//! `com.jpexs.decompiler.flash.configuration.Configuration`).
//!
//! Only the items with decompile-direction consumers are
//! ported, each as a process-wide cell mirroring the Java
//! `public static ConfigurationItem<Boolean>`: the shipped
//! default comes from the field's
//! `@ConfigurationDefaultBoolean` annotation, and hosts may
//! flip a value with the setter exactly as Java callers use
//! `ConfigurationItem.set`. Unported items stay absent (no
//! consumer in the port yet), not stubbed at a default.

use std::sync::atomic::{AtomicBool, Ordering};

/// Java `Configuration.simplifyExpressions`
/// (`@ConfigurationDefaultBoolean(false)`,
/// Configuration.java:647-650): gates the per-instruction
/// `stack.simplify()` calls in `AVM2Code.toSourceOutput`
/// (AVM2Code.java:1938) and `Action.actionsPartToTree`
/// (Action.java:1379), and the `simplify(implicitCoerce)`
/// branch of `GraphTargetItem.appendTry`
/// (GraphTargetItem.java:572). Shipped default is `false`
/// (flip landed FLEX-229; the port previously simplified
/// unconditionally).
static SIMPLIFY_EXPRESSIONS: AtomicBool = AtomicBool::new(false);

/// Java `Configuration.simplifyExpressions.get()`:
/// the current value (shipped default `false`).
#[must_use]
pub fn simplify_expressions() -> bool {
    SIMPLIFY_EXPRESSIONS.load(Ordering::Relaxed)
}

/// Java `Configuration.simplifyExpressions.set(value)`:
/// flips the process-wide setting.
pub fn set_simplify_expressions(value: bool) {
    SIMPLIFY_EXPRESSIONS.store(value, Ordering::Relaxed);
}
