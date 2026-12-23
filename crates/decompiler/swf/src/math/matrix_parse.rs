// SPDX-License-Identifier: LGPL-3.0-or-later
//! Layout split of commonshape `Matrix`: SVG
//! transform-list parsing (Java `parseSvgNumberList`
//! / `parseSvgMatrix`, Matrix.java:319-441).

use super::matrix::Matrix;

impl Matrix {
    /// Parses an SVG number list (Java
    /// `parseSvgNumberList` :319-329).
    #[must_use]
    pub fn parse_svg_number_list(params: &str) -> Vec<String> {
        let mut text = params.to_string();
        while text.contains("  ") {
            text = text.replace("  ", " ");
        }
        let text = text.trim().replace(", ", ",").replace(' ', ",");
        let mut args: Vec<String> = if text.is_empty() {
            Vec::new()
        } else {
            text.split(',').map(str::to_string).collect()
        };
        // Java String.split drops trailing empties.
        while args.last().is_some_and(String::is_empty) {
            args.pop();
        }
        args
    }

    /// Parses an SVG transform list (Java
    /// `parseSvgMatrix` :331-441; divisors scale
    /// the result back like upstream).
    #[must_use]
    pub fn parse_svg_matrix(
        transform_str: &str,
        translate_divisor: f64,
        unit_divisor: f64,
    ) -> Self {
        let mut ret = Self::new();
        let mut remaining = transform_str;
        while !remaining.is_empty() {
            let Some(open) = remaining.find('(') else {
                break;
            };
            let func_name = remaining[..open].trim();
            let after_open = &remaining[open + 1..];
            let Some(close) = after_open.find(')') else {
                break;
            };
            let params = &after_open[..close];
            remaining = after_open[close + 1..].trim();
            let args = Self::parse_svg_number_list(params);
            ret = Self::apply_transform(ret, func_name, &args);
        }
        ret.translate_x *= translate_divisor;
        ret.translate_y *= translate_divisor;
        ret.rotate_skew0 *= unit_divisor;
        ret.rotate_skew1 *= unit_divisor;
        ret.scale_x *= unit_divisor;
        ret.scale_y *= unit_divisor;
        ret
    }

    /// Number argument parsed as `f64`, if present.
    fn parse_arg(args: &[String], index: usize) -> Option<f64> {
        args.get(index)
            .and_then(|arg| arg.trim().parse::<f64>().ok())
    }

    /// Applies one SVG transform function to `ret`.
    fn apply_transform(ret: Self, func_name: &str, args: &[String]) -> Self {
        match func_name {
            "matrix" if args.len() == 6 => {
                if let (Some(sx), Some(r0), Some(r1), Some(sy), Some(tx), Some(ty)) = (
                    Self::parse_arg(args, 0),
                    Self::parse_arg(args, 1),
                    Self::parse_arg(args, 2),
                    Self::parse_arg(args, 3),
                    Self::parse_arg(args, 4),
                    Self::parse_arg(args, 5),
                ) {
                    let result = Self::from_components(sx, sy, r0, r1, tx, ty);
                    return ret.concatenate(&result);
                }
            }
            "translate" if args.len() == 1 || args.len() == 2 => {
                if let Some(tx) = Self::parse_arg(args, 0) {
                    let ty = if args.len() == 2 {
                        Self::parse_arg(args, 1).unwrap_or(0.0)
                    } else {
                        0.0
                    };
                    let result = Self::from_components(1.0, 1.0, 0.0, 0.0, tx, ty);
                    return ret.concatenate(&result);
                }
            }
            "scale" if args.len() == 1 || args.len() == 2 => {
                if let Some(sx) = Self::parse_arg(args, 0) {
                    let sy = if args.len() == 2 {
                        Self::parse_arg(args, 1).unwrap_or(sx)
                    } else {
                        sx
                    };
                    let result = Self::from_components(sx, sy, 0.0, 0.0, 0.0, 0.0);
                    return ret.concatenate(&result);
                }
            }
            "skewX" if args.len() == 1 => {
                if let Some(angle) = Self::parse_arg(args, 0) {
                    let result = Self::get_skew_x_instance(angle);
                    return ret.concatenate(&result);
                }
            }
            "skewY" if args.len() == 1 => {
                if let Some(angle) = Self::parse_arg(args, 0) {
                    let result = Self::get_skew_y_instance(angle);
                    return ret.concatenate(&result);
                }
            }
            "rotate" if args.len() == 1 || args.len() == 3 => {
                if let Some(angle) = Self::parse_arg(args, 0) {
                    let (tx, ty) = if args.len() == 3 {
                        (
                            Self::parse_arg(args, 1).unwrap_or(0.0),
                            Self::parse_arg(args, 2).unwrap_or(0.0),
                        )
                    } else {
                        (0.0, 0.0)
                    };
                    let result = Self::get_rotate_instance(angle, tx, ty);
                    return ret.concatenate(&result);
                }
            }
            _ => {}
        }
        ret
    }
}
