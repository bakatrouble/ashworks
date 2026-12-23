pub(crate) mod equals_greater_less;
pub(crate) mod less_than_strict_equals;
pub use equals_greater_less::equals_ins;
pub use equals_greater_less::greater_equals_ins;
pub use equals_greater_less::greater_than_ins;
pub use equals_greater_less::less_equals_ins;
pub use less_than_strict_equals::less_than_ins;
pub use less_than_strict_equals::strict_equals_ins;

mod behavior;
pub use behavior::ComparisonBehavior;
