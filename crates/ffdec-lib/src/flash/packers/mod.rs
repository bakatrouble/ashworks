// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.packers`
//! (binary-data packers). Java stream pairs port
//! as byte slices: `decrypt`/`encrypt` return
//! `None` where Java returns `false` (all-or-
//! nothing, no partial stream writes).

pub mod harman_air_packer;
pub mod harman_air_packer_with_key;
pub mod mochi_crypt_packer16_bit;
pub mod mochi_crypt_packer32_bit;
pub mod packer;

pub use packer::{Packer, PackerKind, available_packers};
