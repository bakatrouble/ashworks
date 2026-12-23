// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.base.HasSeparateAlphaChannel`.

/// Separate-alpha image tag (Java
/// `HasSeparateAlphaChannel` interface).
pub trait HasSeparateAlphaChannel {
    /// Has alpha channel (Java `hasAlphaChannel`).
    fn has_alpha_channel(&self) -> bool;

    /// Alpha bytes (Java `getImageAlpha`).
    fn get_image_alpha(&self) -> Vec<u8>;

    /// Sets alpha bytes (Java `setImageAlpha`).
    fn set_image_alpha(&mut self, data: Vec<u8>);
}
