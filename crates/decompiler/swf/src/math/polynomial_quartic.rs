// SPDX-License-Identifier: LGPL-3.0-or-later
//! Quartic root solving split out of
//! `polynomial.rs` (Java `Polynomial.getQuarticRoots`
//! + `newtonSecantBisection`).
//!
//! Deviation: Java `RuntimeException` throws
//! become `None` (the caller discards all roots,
//! matching the catch in `Intersections`).

use super::polynomial::Polynomial;
use crate::numconv::exact_eq;

/// Java `sign(x)` for non-null `x`: `-1.0` when
/// negative, `1.0` otherwise.
fn sign(x: f64) -> f64 {
    if x < 0.0 { -1.0 } else { 1.0 }
}

/// Newton/secant/bisection root refinement
/// (Java `newtonSecantBisection`, bounded case;
/// `None` where Java throws).
fn newton_secant_bisection(
    x0: f64,
    poly: &Polynomial,
    deriv: &Polynomial,
    max_iterations: i32,
    min_in: f64,
    max_in: f64,
) -> Option<f64> {
    let mut x = x0;
    let accuracy = 14.0;
    let min_correction_factor = 10_f64.powf(-accuracy);
    let mut min = min_in;
    let mut max = max_in;
    if min > max {
        return None;
    }
    let mut y_atmin = poly.eval(min);
    let mut y_atmax = poly.eval(max);
    if exact_eq(sign(y_atmin), sign(y_atmax)) {
        return None;
    }
    let mut prev_dfx = 0.0;
    let mut prev_x_ef_correction = 0.0;
    for _ in 0..max_iterations {
        let mut dfx = deriv.eval(x);
        if exact_eq(dfx, 0.0) {
            if exact_eq(prev_dfx, 0.0) {
                return None;
            }
            dfx = prev_dfx;
        }
        prev_dfx = dfx;
        let y = poly.eval(x);
        let x_correction = y / dfx;
        let mut x_new = x - x_correction;
        let is_enough = x_correction.abs() <= min_correction_factor * x.abs()
            || exact_eq(prev_x_ef_correction, (x - x_correction) - x);
        if is_enough {
            break;
        }
        if exact_eq(sign(y), sign(y_atmax)) {
            max = x;
            y_atmax = y;
        } else if exact_eq(sign(y), sign(y_atmin)) {
            min = x;
            y_atmin = y;
        } else {
            x = x_new;
            break;
        }
        if x_new < min || x_new > max {
            if exact_eq(sign(y_atmin), sign(y_atmax)) {
                break;
            }
            let ratio_limit = 50.0;
            let aimed_bisect_offset = 0.25;
            let dy = y_atmax - y_atmin;
            let dx = max - min;
            let x_correction2 = if exact_eq(dy, 0.0) {
                x - (min + dx * 0.5)
            } else if (dy / y_atmin.min(y_atmax)).abs() > ratio_limit {
                x - (min
                    + dx * (0.5
                        + if y_atmin.abs() < y_atmax.abs() {
                            -aimed_bisect_offset
                        } else {
                            aimed_bisect_offset
                        }))
            } else {
                x - (min - y_atmin / dy * dx)
            };
            x_new = x - x_correction2;
            let is_enough2 = x_correction2.abs() <= min_correction_factor * x.abs()
                || exact_eq(prev_x_ef_correction, (x - x_correction2) - x);
            if is_enough2 {
                break;
            }
        }
        prev_x_ef_correction = x - x_new;
        x = x_new;
    }
    Some(x)
}

/// Quartic roots (Java `getQuarticRoots`); empty
/// when a refinement throws upstream (see module
/// doc deviation).
#[must_use]
pub fn quartic_roots(poly_in: &Polynomial) -> Vec<f64> {
    let mut results: Vec<f64> = Vec::new();
    let n = poly_in.get_degree();
    if n != 4 {
        return results;
    }
    let mut poly = Polynomial::empty();
    poly.coefs.clone_from(&poly_in.coefs);
    let lead = *poly.coefs.last().unwrap_or(&0.0);
    poly.divide_equals_scalar(lead);
    let errf = 1e-15;
    if poly.coefs[0].abs() < 10.0 * errf * poly.coefs[3].abs() {
        poly.coefs[0] = 0.0;
    }
    let poly_d = poly.get_derivative();
    let mut derrt = poly_d.clone().get_roots();
    derrt.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let rb = poly_in.bounds();
    let maxabs_x = rb.min_x.abs().max(rb.max_x.abs());
    let zero_epsilon = poly_in.zero_error_estimate_max(Some(maxabs_x));
    let mut dery: Vec<f64> = derrt.iter().map(|root| poly.eval(*root)).collect();
    for value in &mut dery {
        if value.abs() < zero_epsilon {
            *value = 0.0;
        }
    }
    let dx = (0.1 * (rb.max_x - rb.min_x) / f64::from(n)).max(errf);
    let mut guesses: Vec<f64> = Vec::new();
    let mut minmax: Vec<[f64; 2]> = Vec::new();
    if !derrt.is_empty() {
        let nr = derrt.len() - 1;
        let mut i: usize = 0;
        if exact_eq(dery[0], 0.0) {
            results.push(derrt[0]);
            results.push(derrt[0]);
            i += 1;
        } else if !exact_eq(sign(dery[0]), sign(poly.eval(derrt[0] - dx) - dery[0])) {
            guesses.push(derrt[0] - dx);
            minmax.push([rb.min_x, derrt[0]]);
        }
        while i < nr {
            if exact_eq(dery[i + 1], 0.0) {
                results.push(derrt[i + 1]);
                results.push(derrt[i + 1]);
                i += 1;
            } else if !exact_eq(sign(dery[i]), sign(dery[i + 1])) {
                guesses.push(f64::midpoint(derrt[i], derrt[i + 1]));
                minmax.push([derrt[i], derrt[i + 1]]);
            }
            i += 1;
        }
        if !exact_eq(dery[nr], 0.0)
            && !exact_eq(sign(dery[nr]), sign(poly.eval(derrt[nr] + dx) - dery[nr]))
        {
            guesses.push(derrt[nr] + dx);
            minmax.push([derrt[nr], rb.max_x]);
        }
    }
    if !guesses.is_empty() {
        // Refine each guess against its bracket.
        let mut refined: Vec<f64> = Vec::new();
        for (idx, guess) in guesses.iter().enumerate() {
            match newton_secant_bisection(
                *guess,
                &poly,
                &poly_d,
                32,
                minmax[idx][0],
                minmax[idx][1],
            ) {
                Some(v) => refined.push(v),
                None => return Vec::new(),
            }
        }
        results.extend(refined);
    }
    results
}
