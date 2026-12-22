// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.Polynomial`
//! (based on kld-polynomial; quartic root solving
//! split into `polynomial_quartic`).
//!
//! Deviation: Java `RuntimeException` throws in
//! the numeric helpers return empty root lists
//! (the quartic solver's only caller in
//! `Intersections` catches the same throw and
//! discards all roots).

#![expect(
    clippy::float_cmp,
    reason = "polynomial solves branch on coefficients being exactly 0.0 or 1.0 for degree reduction"
)]

use super::polynomial_quartic::quartic_roots;

/// Polynomial with ascending coefficients
/// (Java `coefs[0]` is the constant term; the
/// constructor input list is highest-first).
#[derive(Debug, Clone)]
pub struct Polynomial {
    /// Ascending coefficients.
    pub coefs: Vec<f64>,
}

/// Bounds rectangle (Java private `Rect`).
#[derive(Debug, Clone, Copy)]
pub struct PolyRect {
    /// Minimum X.
    pub min_x: f64,
    /// Minimum Y (unused, kept for parity).
    pub min_y: f64,
    /// Maximum X.
    pub max_x: f64,
    /// Maximum Y (unused, kept for parity).
    pub max_y: f64,
}

impl Polynomial {
    /// New polynomial from highest-first
    /// coefficients (Java constructor reverses
    /// the input list).
    #[must_use]
    pub fn new(coefs_high_first: &[f64]) -> Self {
        let coefs: Vec<f64> = coefs_high_first.iter().rev().copied().collect();
        Self { coefs }
    }

    /// Empty polynomial (Java `new Polynomial(new
    /// ArrayList<>())` seam used by the quartic
    /// and bounds helpers).
    #[must_use]
    pub fn empty() -> Self {
        Self { coefs: Vec::new() }
    }

    /// Degree (Java `getDegree`).
    #[must_use]
    pub fn get_degree(&self) -> i32 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_possible_wrap,
            reason = "coefficient count fits i32 by construction"
        )]
        let degree = self.coefs.len() as i32 - 1;
        degree
    }

    fn get_linear_root(&self) -> Vec<f64> {
        let mut result = Vec::new();
        let alpha = self.coefs[1];
        if alpha != 0.0 {
            result.push(-self.coefs[0] / alpha);
        }
        result
    }

    fn get_quadratic_roots(&self) -> Vec<f64> {
        let mut results = Vec::new();
        if self.get_degree() == 2 {
            let alpha = self.coefs[2];
            let beta = self.coefs[1] / alpha;
            let gamma = self.coefs[0] / alpha;
            let delta = beta * beta - 4.0 * gamma;
            if delta > 0.0 {
                let epsilon = delta.sqrt();
                results.push(f64::midpoint(-beta, epsilon));
                results.push(0.5 * (-beta - epsilon));
            } else if delta == 0.0 {
                results.push(0.5 * -beta);
            }
        }
        results
    }

    fn bounds_upper_real_fujiwara(&self) -> [f64; 2] {
        let ax = &self.coefs;
        let term_count = ax.len() - 1;
        let an = ax[term_count];
        let alpha: Vec<f64> = if an == 1.0 {
            ax.clone()
        } else {
            ax.iter().map(|v_input| v_input / an).collect()
        };
        let mut beta: Vec<f64> = Vec::with_capacity(alpha.len());
        for (outer_idx, v_input) in alpha.iter().enumerate() {
            if outer_idx < term_count {
                let base = if outer_idx == 0 {
                    *v_input / 2.0
                } else {
                    *v_input
                };
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "exponent is a small coefficient index"
                )]
                let exponent = 1.0 / (term_count - outer_idx) as f64;
                beta.push(base.abs().powf(exponent));
            } else {
                beta.push(*v_input);
            }
        }
        let mut max_pos = 0.0;
        let mut nearmax_pos = 0.0;
        for (outer_idx, bi) in beta.iter().enumerate() {
            if outer_idx < term_count && alpha[outer_idx] < 0.0 {
                if max_pos < *bi {
                    nearmax_pos = max_pos;
                    max_pos = *bi;
                } else if nearmax_pos < *bi {
                    nearmax_pos = *bi;
                }
            }
        }
        let mut max_neg = 0.0;
        let mut nearmax_neg = 0.0;
        for (outer_idx, bi) in beta.iter().enumerate() {
            if outer_idx < term_count
                && ((term_count % 2 == outer_idx % 2 && alpha[outer_idx] < 0.0)
                    || (term_count % 2 != outer_idx % 2 && alpha[outer_idx] > 0.0))
            {
                if max_neg < *bi {
                    nearmax_neg = max_neg;
                    max_neg = *bi;
                } else if nearmax_neg < *bi {
                    nearmax_neg = *bi;
                }
            }
        }
        [-2.0 * max_neg, 2.0 * max_pos]
    }

    fn bounds_lower_real_fujiwara(&self) -> [f64; 2] {
        let mut poly = Polynomial::empty();
        poly.coefs = self.coefs.iter().rev().copied().collect();
        let mut res = poly.bounds_upper_real_fujiwara();
        res[0] = 1.0 / res[0];
        res[1] = 1.0 / res[1];
        res
    }

    /// Bounds (Java `bounds`).
    #[must_use]
    pub fn bounds(&self) -> PolyRect {
        let urb = self.bounds_upper_real_fujiwara();
        let mut rb = PolyRect {
            min_x: urb[0],
            min_y: 0.0,
            max_x: urb[1],
            max_y: 0.0,
        };
        if urb[0] == 0.0 && urb[1] == 0.0 {
            return rb;
        }
        if urb[0] == 0.0 {
            rb.min_x = self.bounds_lower_real_fujiwara()[1];
        } else if urb[1] == 0.0 {
            rb.max_x = self.bounds_lower_real_fujiwara()[0];
        }
        if rb.min_x > rb.max_x {
            rb.min_x = 0.0;
            rb.max_x = 0.0;
        }
        rb
    }

    /// Evaluates the polynomial (Java `eval`;
    /// the NaN throw is dropped, NaN propagates).
    #[must_use]
    pub fn eval(&self, horizontal_pos: f64) -> f64 {
        let mut result = 0.0;
        for outer_idx in (0..self.coefs.len()).rev() {
            result = result * horizontal_pos + self.coefs[outer_idx];
        }
        result
    }

    /// Zero error estimate (Java
    /// `zeroErrorEstimate()`).
    #[must_use]
    pub fn zero_error_estimate(&self) -> f64 {
        self.zero_error_estimate_max(None)
    }

    /// Zero error estimate with a bound
    /// (Java `zeroErrorEstimate(maxAbsX)`).
    #[must_use]
    pub fn zero_error_estimate_max(&self, max_abs_x: Option<f64>) -> f64 {
        let errf = 1e-15;
        let max_abs_x = if let Some(v_input) = max_abs_x {
            v_input
        } else {
            let rb = self.bounds();
            rb.min_x.abs().max(rb.max_x.abs())
        };
        if max_abs_x < 0.001 {
            return 2.0 * self.eval(errf).abs();
        }
        let term_count = self.coefs.len() - 1;
        let an = self.coefs[term_count];
        let mut middle_val = 0.0;
        for (outer_idx, v_input) in self.coefs.iter().enumerate() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "exponent is a small coefficient index"
            )]
            let power = outer_idx as f64;
            let nm = v_input / an * max_abs_x.powf(power);
            middle_val = if nm > middle_val { nm } else { middle_val };
        }
        10.0 * errf * middle_val
    }

    /// Cubic roots (Java `getCubicRoots`).
    #[must_use]
    pub fn get_cubic_roots(&self) -> Vec<f64> {
        let mut results = Vec::new();
        if self.get_degree() == 3 {
            let c3 = self.coefs[3];
            let c2 = self.coefs[2] / c3;
            let c1 = self.coefs[1] / c3;
            let c0 = self.coefs[0] / c3;
            let alpha = (3.0 * c1 - c2 * c2) / 3.0;
            let beta = (2.0 * c2 * c2 * c2 - 9.0 * c1 * c2 + 27.0 * c0) / 27.0;
            let offset = c2 / 3.0;
            let mut discrim = beta * beta / 4.0 + alpha * alpha * alpha / 27.0;
            let half_b = beta / 2.0;
            let zero_epsilon = self.zero_error_estimate();
            if discrim.abs() <= zero_epsilon {
                discrim = 0.0;
            }
            if discrim > 0.0 {
                let epsilon = discrim.sqrt();
                let mut root;
                let tmp = -half_b + epsilon;
                root = if tmp >= 0.0 {
                    tmp.powf(1.0 / 3.0)
                } else {
                    -(-tmp).powf(1.0 / 3.0)
                };
                let tmp = -half_b - epsilon;
                root += if tmp >= 0.0 {
                    tmp.powf(1.0 / 3.0)
                } else {
                    -(-tmp).powf(1.0 / 3.0)
                };
                results.push(root - offset);
            } else if discrim < 0.0 {
                let distance = (-alpha / 3.0).sqrt();
                let angle = (-discrim).sqrt().atan2(-half_b) / 3.0;
                let cos = angle.cos();
                let sin = angle.sin();
                let sqrt3 = 3.0_f64.sqrt();
                results.push(2.0 * distance * cos - offset);
                results.push(-distance * (cos + sqrt3 * sin) - offset);
                results.push(-distance * (cos - sqrt3 * sin) - offset);
            } else {
                let tmp = if half_b >= 0.0 {
                    -half_b.powf(1.0 / 3.0)
                } else {
                    (-half_b).powf(1.0 / 3.0)
                };
                results.push(2.0 * tmp - offset);
                results.push(-tmp - offset);
            }
        }
        results
    }

    /// Simplifies leading near-zero coefficients
    /// (Java `simplifyEquals()`).
    pub fn simplify_equals(&mut self) {
        self.simplify_equals_tol(1e-12);
    }

    /// Simplifies with a tolerance (Java
    /// `simplifyEquals(tolerance)`).
    pub fn simplify_equals_tol(&mut self, tolerance: f64) {
        let mut scale: f64 = 0.0;
        for coef in &self.coefs {
            scale = scale.max(coef.abs());
        }
        let threshold = tolerance * scale;
        loop {
            let degree = self.get_degree();
            if degree < 0 {
                break;
            }
            #[expect(
                clippy::cast_sign_loss,
                reason = "degree is non-negative in this branch"
            )]
            let idx = degree as usize;
            if self.coefs[idx].abs() <= threshold {
                self.coefs.truncate(self.coefs.len() - 1);
            } else {
                break;
            }
        }
    }

    /// Divides every coefficient by `scalar`
    /// (Java `divideEqualsScalar`).
    pub fn divide_equals_scalar(&mut self, scalar: f64) {
        for coef in &mut self.coefs {
            *coef /= scalar;
        }
    }

    /// Derivative polynomial (Java
    /// `getDerivative`).
    #[must_use]
    pub fn get_derivative(&self) -> Self {
        let mut pol = Polynomial::empty();
        pol.coefs = vec![0.0; self.coefs.len().saturating_sub(1)];
        for outer_idx in 1..self.coefs.len() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "coefficient index fits f64 exactly"
            )]
            let factor = outer_idx as f64;
            pol.coefs[outer_idx - 1] = factor * self.coefs[outer_idx];
        }
        pol
    }

    /// All real roots (Java `getRoots`).
    #[must_use]
    pub fn get_roots(&mut self) -> Vec<f64> {
        self.simplify_equals();
        match self.get_degree() {
            1 => self.get_linear_root(),
            2 => self.get_quadratic_roots(),
            3 => self.get_cubic_roots(),
            4 => quartic_roots(self),
            _ => Vec::new(),
        }
    }
}
