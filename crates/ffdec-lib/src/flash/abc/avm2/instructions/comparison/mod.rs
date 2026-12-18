pub(crate) mod bodies_a;
pub(crate) mod bodies_b;
pub use bodies_a::equals_ins;
pub use bodies_a::greater_equals_ins;
pub use bodies_a::greater_than_ins;
pub use bodies_a::less_equals_ins;
pub use bodies_b::less_than_ins;
pub use bodies_b::strict_equals_ins;

mod behavior;
pub use behavior::ComparisonBehavior;
