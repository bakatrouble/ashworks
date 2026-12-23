// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod check_filter_escape;
pub use check_filter_escape::check_filter_ins;
pub use check_filter_escape::dxns_ins;
pub use check_filter_escape::dxns_late_ins;
pub use check_filter_escape::esc_x_attr_ins;
pub use check_filter_escape::esc_x_elem_ins;

mod behavior;
pub use behavior::XmlBehavior;
