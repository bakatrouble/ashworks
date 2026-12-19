//! Driver-assigned identity newtypes (design section 2).
//!
//! `FileId`/`UnitId` are assigned by the driver in input order;
//! `NodeId` is unique within one file in parse order (numbered by a
//! post-parse walk in the later S1 step, never inside speculative
//! parser combinators, so ids stay deterministic under parallel
//! parsing). Global node keys are `(FileId, NodeId)` pairs.

use std::fmt;

macro_rules! id_newtype {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(u32);

        impl $name {
            /// Wrap a raw driver-assigned value.
            #[must_use]
            pub const fn new(value: u32) -> Self {
                Self(value)
            }

            /// Raw value.
            #[must_use]
            pub const fn get(self) -> u32 {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($name), self.0)
            }
        }
    };
}

id_newtype!(FileId, "Input file, assigned by the driver in input order.");
id_newtype!(
    UnitId,
    "Compilation unit, assigned by the driver in input order."
);
id_newtype!(
    NodeId,
    "AST node within one file, assigned in parse order by a post-parse numbering walk."
);
