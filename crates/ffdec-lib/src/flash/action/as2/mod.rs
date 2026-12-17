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
pub mod class_detector;
/// Crippled-header AS2 class detector (Java
/// `ActionScript2ClassDetectorCrippled`).
pub mod class_detector_crippled;
/// Generated builtin-class tables.
pub mod generated;
/// AS2 method trait (Java `Method`).
pub mod method;
/// AS2 trait interface (Java `Trait`).
pub mod trait_;
/// Uninitialized class fields detector (Java
/// `UninitializedClassFieldsDetector`).
pub mod uninitialized_class_fields_detector;
/// AS2 variable trait (Java `Variable`).
pub mod variable;

pub use action_script2_classes::ActionScript2Classes;
pub use class_detector::ActionScript2ClassDetector;
pub use class_detector_crippled::ActionScript2ClassDetectorCrippled;
pub use method::Method;
pub use trait_::Trait;
pub use uninitialized_class_fields_detector::UninitializedClassFieldsDetector;
pub use variable::Variable;
