// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/as2`: the AS2 class model
//! (`Trait`/`Variable`/`Method`), the built-in class
//! index (`ActionScript2Classes`), and generated tables
//! parsed from the upstream `as2_classes.txt` resource.
//!
//! Deferred to later slices (documented): the class
//! detectors (`ActionScript2ClassDetector`,
//! `ActionScript2ClassDetectorCrippled`,
//! `UninitializedClassFieldsDetector`).

/// Built-in class index (Java `ActionScript2Classes`).
pub mod action_script2_classes;
/// Generated builtin-class tables.
pub mod generated;
/// AS2 method trait (Java `Method`).
pub mod method;
/// AS2 trait interface (Java `Trait`).
pub mod trait_;
/// AS2 variable trait (Java `Variable`).
pub mod variable;

pub use action_script2_classes::ActionScript2Classes;
pub use method::Method;
pub use trait_::Trait;
pub use variable::Variable;
