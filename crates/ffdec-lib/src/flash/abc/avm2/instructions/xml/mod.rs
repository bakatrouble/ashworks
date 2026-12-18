// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod bodies_a;
pub use bodies_a::check_filter_ins;
pub use bodies_a::dxns_ins;
pub use bodies_a::dxns_late_ins;
pub use bodies_a::esc_x_attr_ins;
pub use bodies_a::esc_x_elem_ins;

mod behavior;
pub use behavior::XmlBehavior;
