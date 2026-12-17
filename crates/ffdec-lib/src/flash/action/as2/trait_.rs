// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/as2/Trait.java`: the AS2 trait
//! interface (Java `Trait`). Concrete types are
//! [`super::variable::Variable`] and
//! [`super::method::Method`].
//!
//! Documented deviation: Java getters return `String`
//! (nullable); the port returns owned `String` for the
//! non-null getters and `Option<String>` for `getCallType`
//! (`Variable.getCallType()` returns null upstream).

/// AS2 trait (Java `Trait` interface).
pub trait Trait {
    /// Whether the trait is static (Java `isStatic`).
    #[must_use]
    fn is_static(&self) -> bool;

    /// Name of the trait (Java `getName`).
    #[must_use]
    fn get_name(&self) -> String;

    /// Type of the trait (Java `getType`).
    #[must_use]
    fn get_type(&self) -> String;

    /// Call type of the trait (Java `getCallType`).
    #[must_use]
    fn get_call_type(&self) -> Option<String>;

    /// Class name of the trait (Java `getClassName`).
    #[must_use]
    fn get_class_name(&self) -> String;

    /// Java `toString` form.
    fn trait_to_string(&self) -> String;
}
