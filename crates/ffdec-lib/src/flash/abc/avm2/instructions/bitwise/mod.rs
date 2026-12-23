pub(crate) mod bit_logic;
pub(crate) mod shifts;
pub use bit_logic::bit_and_ins;
pub use bit_logic::bit_not_ins;
pub use bit_logic::bit_or_ins;
pub use bit_logic::bit_xor_ins;
pub use shifts::lshift_ins;
pub use shifts::rshift_ins;
pub use shifts::urshift_ins;

mod behavior;
pub use behavior::BitwiseBehavior;
