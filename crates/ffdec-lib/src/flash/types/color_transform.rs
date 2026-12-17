// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.ColorTransform`.
//! Documented deferrals: `toRescaleOp`/`apply`
//! image filtering (needs the image/filtering
//! machinery); getter defaults, `toString`,
//! `hashCode` and getter-based equality ported.

use std::fmt;

/// Identity color transform base (Java
/// `ColorTransform`); private term fields are
/// never set by upstream constructors, so the
/// getters always return the defaults below.
#[derive(Debug, Clone, Default)]
pub struct ColorTransform {
    /// Red addition (Java `redAdd` field).
    pub red_add: i32,
    /// Green addition (Java `greenAdd` field).
    pub green_add: i32,
    /// Blue addition (Java `blueAdd` field).
    pub blue_add: i32,
    /// Alpha addition (Java `alphaAdd` field).
    pub alpha_add: i32,
    /// Red multiplier field (Java `redMulti`;
    /// getter returns the literal 256 instead).
    pub red_multi: i32,
    /// Green multiplier field (Java `greenMulti`).
    pub green_multi: i32,
    /// Blue multiplier field (Java `blueMulti`).
    pub blue_multi: i32,
    /// Alpha multiplier field (Java `alphaMulti`).
    pub alpha_multi: i32,
}

impl ColorTransform {
    /// Red addition (Java `getRedAdd`).
    #[must_use]
    pub const fn get_red_add(&self) -> i32 {
        0
    }

    /// Green addition (Java `getGreenAdd`).
    #[must_use]
    pub const fn get_green_add(&self) -> i32 {
        0
    }

    /// Blue addition (Java `getBlueAdd`).
    #[must_use]
    pub const fn get_blue_add(&self) -> i32 {
        0
    }

    /// Alpha addition (Java `getAlphaAdd`).
    #[must_use]
    pub const fn get_alpha_add(&self) -> i32 {
        0
    }

    /// Red multiplier (Java `getRedMulti`).
    #[must_use]
    pub const fn get_red_multi(&self) -> i32 {
        256
    }

    /// Green multiplier (Java `getGreenMulti`).
    #[must_use]
    pub const fn get_green_multi(&self) -> i32 {
        256
    }

    /// Blue multiplier (Java `getBlueMulti`).
    #[must_use]
    pub const fn get_blue_multi(&self) -> i32 {
        256
    }

    /// Alpha multiplier (Java `getAlphaMulti`).
    #[must_use]
    pub const fn get_alpha_multi(&self) -> i32 {
        256
    }

    /// Java `hashCode` over the eight getters.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        color_transform_hash(
            self.get_red_add(),
            self.get_green_add(),
            self.get_blue_add(),
            self.get_alpha_add(),
            self.get_red_multi(),
            self.get_green_multi(),
            self.get_blue_multi(),
            self.get_alpha_multi(),
        )
    }
}

/// Java `ColorTransform.hashCode` chain.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "Java hashCode chains all eight getters"
)]
pub fn color_transform_hash(
    red_add: i32,
    green_add: i32,
    blue_add: i32,
    alpha_add: i32,
    red_multi: i32,
    green_multi: i32,
    blue_multi: i32,
    alpha_multi: i32,
) -> i32 {
    let mut hash: i32 = 3;
    hash = 97_i32.wrapping_mul(hash).wrapping_add(red_add);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(green_add);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(blue_add);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(alpha_add);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(red_multi);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(green_multi);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(blue_multi);
    hash = 97_i32.wrapping_mul(hash).wrapping_add(alpha_multi);
    hash
}

/// Java `ColorTransform.toString` format over the
/// effective getter values.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "Java toString reads all eight getters"
)]
pub fn format_color_transform(
    red_add: i32,
    green_add: i32,
    blue_add: i32,
    alpha_add: i32,
    red_multi: i32,
    green_multi: i32,
    blue_multi: i32,
    alpha_multi: i32,
) -> String {
    format!(
        "[colorTransform redAdd={red_add}, greenAdd={green_add}, blueAdd={blue_add}, alphaAdd={alpha_add}, redMulti={red_multi}, greenMulti={green_multi}, blueMulti={blue_multi}, alphaMulti={alpha_multi}]"
    )
}

impl PartialEq for ColorTransform {
    fn eq(&self, other: &Self) -> bool {
        self.get_red_add() == other.get_red_add()
            && self.get_green_add() == other.get_green_add()
            && self.get_blue_add() == other.get_blue_add()
            && self.get_alpha_add() == other.get_alpha_add()
            && self.get_red_multi() == other.get_red_multi()
            && self.get_green_multi() == other.get_green_multi()
            && self.get_blue_multi() == other.get_blue_multi()
            && self.get_alpha_multi() == other.get_alpha_multi()
    }
}

impl Eq for ColorTransform {}

impl fmt::Display for ColorTransform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&format_color_transform(
            self.get_red_add(),
            self.get_green_add(),
            self.get_blue_add(),
            self.get_alpha_add(),
            self.get_red_multi(),
            self.get_green_multi(),
            self.get_blue_multi(),
            self.get_alpha_multi(),
        ))
    }
}
