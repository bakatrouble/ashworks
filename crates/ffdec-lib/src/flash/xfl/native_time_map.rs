// SPDX-License-Identifier: LGPL-3.0-or-later
//! Adobe TimeMap identifiers and progress
//! curves (Java `NativeTimeMap`,
//! `NativeTimeMap.java:19-128`).

/// TimeMap kind (Java `NativeTimeMap.Type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeMapType {
    /// Quadratic easing.
    Quadratic,
    /// Dual-quadratic easing.
    DualQuadratic,
    /// Cubic polynomial.
    Cubic,
    /// Quartic polynomial.
    Quartic,
    /// Quintic polynomial.
    Quintic,
    /// Dual-cubic polynomial.
    DualCubic,
    /// Dual-quartic polynomial.
    DualQuartic,
    /// Dual-quintic polynomial.
    DualQuintic,
    /// Spring wave.
    Spring,
    /// Bounce wave (out).
    Bounce,
    /// Bounce-in wave.
    BounceIn,
}

impl TimeMapType {
    /// XML `type` name (Java `xmlName`).
    #[must_use]
    pub const fn xml_name(self) -> &'static str {
        match self {
            Self::Quadratic => "Quadratic",
            Self::DualQuadratic => "DualQuadratic",
            Self::Cubic => "Cubic",
            Self::Quartic => "Quartic",
            Self::Quintic => "Quintic",
            Self::DualCubic => "DualCubic",
            Self::DualQuartic => "DualQuartic",
            Self::DualQuintic => "DualQuintic",
            Self::Spring => "Spring",
            Self::Bounce => "Bounce",
            Self::BounceIn => "BounceIn",
        }
    }

    const fn power(self) -> i32 {
        match self {
            Self::Cubic | Self::DualCubic => 3,
            Self::Quartic | Self::DualQuartic => 4,
            Self::Quintic | Self::DualQuintic => 5,
            _ => 0,
        }
    }

    const fn dual(self) -> bool {
        matches!(
            self,
            Self::DualCubic | Self::DualQuartic | Self::DualQuintic
        )
    }

    /// Whether this is a polynomial map (power >= 3).
    #[must_use]
    pub const fn is_polynomial(self) -> bool {
        self.power() >= 3
    }

    /// Whether this is a wave map (Spring/Bounce).
    #[must_use]
    pub const fn is_wave(self) -> bool {
        matches!(self, Self::Spring | Self::Bounce | Self::BounceIn)
    }
}

/// Native TimeMap instance (Java
/// `NativeTimeMap`): kind + strength +
/// frame intervals for bounce widths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeTimeMap {
    /// Map kind.
    pub type_: TimeMapType,
    /// Strength -100..=100.
    pub strength: i32,
    intervals: i32,
}

impl NativeTimeMap {
    /// New map (Java ctor; callers pass only
    /// valid strength/interval combinations,
    /// waves need strength > 0, bounce needs
    /// intervals > 0).
    #[must_use]
    pub const fn new(type_: TimeMapType, strength: i32) -> Self {
        Self {
            type_,
            strength,
            intervals: 0,
        }
    }

    /// Bounce interval count (0 for non-bounce).
    #[must_use]
    pub const fn intervals(&self) -> i32 {
        self.intervals
    }

    /// New wave map with bounce intervals.
    #[must_use]
    pub const fn with_intervals(type_: TimeMapType, strength: i32, intervals: i32) -> Self {
        Self {
            type_,
            strength,
            intervals: if matches!(type_, TimeMapType::Bounce | TimeMapType::BounceIn) {
                intervals
            } else {
                0
            },
        }
    }

    /// Progress at `t` (Java `progress`).
    #[must_use]
    pub fn progress(&self, t: f64) -> f64 {
        let strength = f64::from(self.strength);
        if self.type_.is_polynomial() {
            let power = self.type_.power();
            let power_f = f64::from(power);
            let q = if self.type_.dual() {
                if t <= 0.5 {
                    f64::midpoint(1.0, -(1.0 - 2.0 * t).powf(power_f))
                } else {
                    f64::midpoint(1.0, (2.0 * t - 1.0).powf(power_f))
                }
            } else {
                1.0 - (1.0 - t).powf(power_f)
            };
            return t + strength / 100.0 * (q - t);
        }
        match self.type_ {
            TimeMapType::Spring => {
                let first = 0.4 / strength;
                if t <= first {
                    return (std::f64::consts::PI * t / (2.0 * first)).sin();
                }
                let u = 2.0 * strength * (t - first) / (1.0 - first);
                0.7 + 0.3 * (-u / 2.0).exp() * (std::f64::consts::PI * u).cos()
            }
            TimeMapType::Bounce | TimeMapType::BounceIn => {
                let intervals = f64::from(self.intervals);
                let mut harmonic = 0.0;
                for j in 1..=self.strength {
                    harmonic += 1.0 / f64::from(j);
                }
                let frame = t * intervals;
                let mut start = 0_i32;
                for j in 1..=self.strength {
                    #[expect(clippy::cast_possible_truncation, reason = "bounded frame widths")]
                    let width = ((intervals / (f64::from(j) * harmonic)).round() as i32)
                        .min(self.intervals - start);
                    if width <= 0 {
                        break;
                    }
                    let start_f = f64::from(start);
                    let width_f = f64::from(width);
                    if frame <= start_f + width_f + 1e-9 {
                        let u = ((frame - start_f) / width_f).clamp(0.0, 1.0);
                        if self.type_ == TimeMapType::BounceIn && j == 1 {
                            return u * u;
                        }
                        let parabola = (1.0 - f64::from(j)).exp() * 4.0 * u * (1.0 - u);
                        return if self.type_ == TimeMapType::BounceIn {
                            1.0 - parabola
                        } else {
                            parabola
                        };
                    }
                    start += width;
                }
                if self.type_ == TimeMapType::BounceIn {
                    1.0
                } else {
                    0.0
                }
            }
            TimeMapType::Quadratic => t + strength / 100.0 * t * (1.0 - t),
            TimeMapType::DualQuadratic => {
                let basis = (if t < 0.5 { t } else { 1.0 - t }) * (1.0 - 2.0 * t);
                t + strength / 100.0 * basis
            }
            _ => t,
        }
    }
}
