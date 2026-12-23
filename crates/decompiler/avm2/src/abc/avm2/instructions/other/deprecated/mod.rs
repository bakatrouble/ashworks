// SPDX-License-Identifier: LGPL-3.0-or-later
pub(crate) mod coerce_numeric;
pub use coerce_numeric::coerce_b_ins;
pub use coerce_numeric::coerce_d_ins;
pub use coerce_numeric::coerce_i_ins;
pub use coerce_numeric::coerce_u_ins;

mod behavior;
pub use behavior::DeprecatedBehavior;
