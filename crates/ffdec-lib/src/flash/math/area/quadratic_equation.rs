// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.area.QuadraticEquation`.

/// Quadratic solver (Java `QuadraticEquation`;
/// stateless class as a unit struct).
#[derive(Debug, Clone, Copy, Default)]
pub struct QuadraticEquation;

impl QuadraticEquation {
    /// Solves `eqn[0] + eqn[1]*t + eqn[2]*t^2`
    /// writing roots into `res` (Java `solve`;
    /// `-1` when degenerate constant, else the
    /// root count).
    #[expect(
        clippy::cast_sign_loss,
        reason = "root counter non-negative; a/b/c locals"
    )]
    pub fn solve(eqn: &mut [f64], res: &mut [f64]) -> i32 {
        let leading_coeff = eqn[2];
        let linear_coeff = eqn[1];
        let constant_coeff = eqn[0];
        let mut roots = 0_i32;
        if leading_coeff == 0.0 {
            if linear_coeff == 0.0 {
                return -1;
            }
            res[roots as usize] = -constant_coeff / linear_coeff;
            roots += 1;
        } else {
            let mut discriminant =
                linear_coeff * linear_coeff - 4.0 * leading_coeff * constant_coeff;
            if discriminant < 0.0 {
                return 0;
            }
            discriminant = discriminant.sqrt();
            if linear_coeff < 0.0 {
                discriminant = -discriminant;
            }
            let quotient = (linear_coeff + discriminant) / -2.0;
            res[roots as usize] = quotient / leading_coeff;
            roots += 1;
            if quotient != 0.0 {
                res[roots as usize] = constant_coeff / quotient;
                roots += 1;
            }
        }
        roots
    }
}
