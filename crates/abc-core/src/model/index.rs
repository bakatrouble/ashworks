//! Typed pool/table index newtypes for the unified model.

macro_rules! index_newtype {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub u32);

        impl $name {
            pub const ZERO: Self = Self(0);

            #[must_use]
            pub const fn raw(self) -> u32 {
                self.0
            }

            #[must_use]
            pub const fn from_raw(v: u32) -> Self {
                Self(v)
            }

            #[must_use]
            pub const fn is_zero(self) -> bool {
                self.0 == 0
            }

            #[must_use]
            pub const fn get(self) -> usize {
                self.0 as usize
            }
        }

        impl From<u32> for $name {
            fn from(v: u32) -> Self {
                Self(v)
            }
        }

        impl From<$name> for u32 {
            fn from(v: $name) -> Self {
                v.0
            }
        }

        impl PartialEq<u32> for $name {
            fn eq(&self, other: &u32) -> bool {
                self.0 == *other
            }
        }

        impl PartialEq<$name> for u32 {
            fn eq(&self, other: &$name) -> bool {
                *self == other.0
            }
        }
    };
}

index_newtype!(StringIdx, "Wire string-pool index (0 = null).");
index_newtype!(NsIdx, "Wire namespace-pool index (0 = null).");
index_newtype!(NsSetIdx, "Wire namespace-set-pool index (0 = null).");
index_newtype!(MultinameIdx, "Wire multiname-pool index (0 = null).");
index_newtype!(MethodIdx, "Method-table index (0-based position).");
index_newtype!(ClassIdx, "Class-table index (0-based position).");
index_newtype!(MetadataIdx, "Metadata-table index (0-based position).");
index_newtype!(IntIdx, "Wire int-pool index (0 = null).");
index_newtype!(UintIdx, "Wire uint-pool index (0 = null).");
index_newtype!(DoubleIdx, "Wire double-pool index (0 = null).");
index_newtype!(DecimalIdx, "Wire decimal-pool index (0 = null).");
