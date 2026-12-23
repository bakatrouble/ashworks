pub(crate) mod debug_info;
pub use debug_info::debug_file_ins;
pub use debug_info::debug_ins;
pub use debug_info::debug_line_ins;

mod behavior;
pub use behavior::DebugBehavior;
