// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/as2`: the AS2 class model
//! (`Trait`/`Variable`/`Method`), the built-in class
//! index (`ActionScript2Classes`), and generated tables
//! parsed from the upstream `as2_classes.txt` resource.
//!
//! The crippled-header detector
//! (`ActionScript2ClassDetectorCrippled`) is ported as
//! faithful dead code (no upstream callers; 6e-84).

/// Built-in class index (Java `ActionScript2Classes`).
pub mod action_script2_classes;
/// AS2 class detector (Java `ActionScript2ClassDetector`).
/// Crippled-header AS2 class detector (Java
/// `ActionScript2ClassDetectorCrippled`).
/// Generated builtin-class tables.
pub mod generated;
/// AS2 method trait (Java `Method`).
/// AS2 method trait (defined in `graph::as2_method` with
/// the AS2 trait data); re-exported here.
pub use crate::graph::as2_method as method;
/// AS2 trait interface (defined in `graph::as2_trait`);
/// re-exported here.
pub use crate::graph::as2_trait as trait_;
/// Uninitialized class fields detector (Java
/// `UninitializedClassFieldsDetector`).
pub mod uninitialized_class_fields_detector;
/// AS2 variable trait (defined in `graph::as2_variable`);
/// re-exported here.
pub use crate::graph::as2_variable as variable;

pub use action_script2_classes::ActionScript2Classes;
pub use method::Method;
pub use trait_::Trait;
pub use uninitialized_class_fields_detector::UninitializedClassFieldsDetector;
pub use variable::Variable;
