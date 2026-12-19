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
        clippy::many_single_char_names,
        reason = "root counter non-negative; a/b/c mirror the Java locals"
    )]
    pub fn solve(eqn: &mut [f64], res: &mut [f64]) -> i32 {
        let a = eqn[2];
        let b = eqn[1];
        let c = eqn[0];
        let mut roots = 0_i32;
        if a == 0.0 {
            if b == 0.0 {
                return -1;
            }
            res[roots as usize] = -c / b;
            roots += 1;
        } else {
            let mut d = b * b - 4.0 * a * c;
            if d < 0.0 {
                return 0;
            }
            d = d.sqrt();
            if b < 0.0 {
                d = -d;
            }
            let q = (b + d) / -2.0;
            res[roots as usize] = q / a;
            roots += 1;
            if q != 0.0 {
                res[roots as usize] = c / q;
                roots += 1;
            }
        }
        roots
    }
}
