pub(crate) mod bodies_a;
pub(crate) mod bodies_a_prop_lex;
pub(crate) mod bodies_b;
pub(crate) mod bodies_c;
pub use bodies_a::call_ins;
pub use bodies_a::call_method_ins;
pub use bodies_a_prop_lex::call_prop_lex_ins;
pub use bodies_b::call_prop_void_ins;
pub use bodies_b::call_property_ins;
pub use bodies_b::call_static_ins;
pub use bodies_c::call_super_ins;
pub use bodies_c::call_super_void_ins;

mod behavior;
pub use behavior::ExecutingBehavior;
