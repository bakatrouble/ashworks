// SPDX-License-Identifier: LGPL-3.0-or-later
//! Natural-order comparison (Java
//! `natorder/NaturalOrderComparator.compare`).

use std::cmp::Ordering;

/// Natural-order comparison (Java
/// `natorder/NaturalOrderComparator.compare`, Dave
/// Koelle's algorithm; digit runs compare numerically,
/// leading spaces/zeros are skipped with zero counts as
/// the final tie-break).
#[must_use]
pub(crate) fn natural_compare(a: &str, b: &str) -> Ordering {
    fn char_at(chars: &[char], i: usize) -> char {
        chars.get(i).copied().unwrap_or('\0')
    }
    fn is_digit(c: char) -> bool {
        c.is_numeric() || c == '.' || c == ','
    }
    fn compare_right(a: &[char], b: &[char]) -> Ordering {
        let mut bias = Ordering::Equal;
        let (mut ia, mut ib) = (0usize, 0usize);
        loop {
            let ca = char_at(a, ia);
            let cb = char_at(b, ib);
            if !is_digit(ca) && !is_digit(cb) {
                return bias;
            }
            if !is_digit(ca) {
                return Ordering::Less;
            }
            if !is_digit(cb) {
                return Ordering::Greater;
            }
            if ca == '\0' && cb == '\0' {
                return bias;
            }
            if bias == Ordering::Equal {
                bias = ca.cmp(&cb);
            }
            ia += 1;
            ib += 1;
        }
    }
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let (mut ia, mut ib) = (0usize, 0usize);
    loop {
        let (mut nza, mut nzb) = (0i32, 0i32);
        let mut ca = char_at(&a_chars, ia);
        let mut cb = char_at(&b_chars, ib);
        while ca == ' ' || ca.is_whitespace() || ca == '0' {
            if ca == '0' {
                nza += 1;
            } else {
                nza = 0;
            }
            ia += 1;
            ca = char_at(&a_chars, ia);
        }
        while cb == ' ' || cb.is_whitespace() || cb == '0' {
            if cb == '0' {
                nzb += 1;
            } else {
                nzb = 0;
            }
            ib += 1;
            cb = char_at(&b_chars, ib);
        }
        if is_digit(ca) && is_digit(cb) {
            let bias = compare_right(&a_chars[ia..], &b_chars[ib..]);
            if bias != Ordering::Equal {
                return bias;
            }
        }
        if ca == '\0' && cb == '\0' {
            if nza != nzb {
                return nza.cmp(&nzb);
            }
            if a_chars.len() != b_chars.len() && a != b {
                return a_chars.len().cmp(&b_chars.len());
            }
            return a.cmp(b);
        }
        match ca.cmp(&cb) {
            Ordering::Equal => {}
            non_equal => return non_equal,
        }
        ia += 1;
        ib += 1;
    }
}
