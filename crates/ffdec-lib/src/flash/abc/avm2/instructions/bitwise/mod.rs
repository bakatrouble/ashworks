pub(crate) mod bodies_a;
pub(crate) mod bodies_b;
pub use bodies_a::bit_and_ins;
pub use bodies_a::bit_not_ins;
pub use bodies_a::bit_or_ins;
pub use bodies_a::bit_xor_ins;
pub use bodies_b::lshift_ins;
pub use bodies_b::rshift_ins;
pub use bodies_b::urshift_ins;

mod behavior;
pub use behavior::BitwiseBehavior;
