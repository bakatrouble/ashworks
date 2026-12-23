pub(crate) mod call_method;
pub(crate) mod call_prop_lex;
pub(crate) mod call_property_static;
pub(crate) mod call_super;
pub use call_method::call_ins;
pub use call_method::call_method_ins;
pub use call_prop_lex::call_prop_lex_ins;
pub use call_property_static::call_prop_void_ins;
pub use call_property_static::call_property_ins;
pub use call_property_static::call_static_ins;
pub use call_super::call_super_ins;
pub use call_super::call_super_void_ins;

mod behavior;
pub use behavior::ExecutingBehavior;
