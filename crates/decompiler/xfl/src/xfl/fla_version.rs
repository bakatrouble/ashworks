// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `FLAVersion.java` (Java
//! `flash/xfl/FLAVersion.java:27-116`).
//!
//! Deviation: Java's `FlaFormatVersion` lives in
//! the external flashlib jar (not in `ffdec_lib`
//! sources); only its ordinal comparisons are
//! used by the converter, so [`CfbFlaVersion`]
//! ports the declaration order `F1..CS4` as an
//! ordinal stand-in. Binary `.fla` emission
//! itself is out of scope (XFL is the target);
//! the CFB version is carried for the guard and
//! component-converter selection rules.

/// Binary FLA format version ordinal order
/// (Java `FlaFormatVersion` declaration order
/// as referenced from `FLAVersion.java:27-36`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CfbFlaVersion {
    /// F1 (`FLAVersion.java:27`).
    F1,
    /// F2 (`FLAVersion.java:28`).
    F2,
    /// F3 (`FLAVersion.java:29`).
    F3,
    /// F4 (`FLAVersion.java:30`).
    F4,
    /// F5 (`FLAVersion.java:31`).
    F5,
    /// MX (`FLAVersion.java:32`).
    Mx,
    /// MX2004 (`FLAVersion.java:33`).
    Mx2004,
    /// F8 (`FLAVersion.java:34`).
    F8,
    /// CS3 (`FLAVersion.java:35`).
    Cs3,
    /// CS4 (`FLAVersion.java:36`).
    Cs4,
}

/// FLA version (Java `FLAVersion`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlaVersion {
    /// F1 (`FLAVersion.java:27`).
    F1,
    /// F2 (`FLAVersion.java:28`).
    F2,
    /// F3 (`FLAVersion.java:29`).
    F3,
    /// F4 (`FLAVersion.java:30`).
    F4,
    /// F5 (`FLAVersion.java:31`).
    F5,
    /// MX (`FLAVersion.java:32`).
    Mx,
    /// MX2004 (`FLAVersion.java:33`).
    Mx2004,
    /// F8 (`FLAVersion.java:34`).
    F8,
    /// CS3 (`FLAVersion.java:35`).
    Cs3,
    /// CS4 (`FLAVersion.java:36`).
    Cs4,
    /// CS5 (`FLAVersion.java:37`).
    Cs5,
    /// CS5.5 (`FLAVersion.java:38`).
    Cs55,
    /// CS6 (`FLAVersion.java:39`).
    Cs6,
    /// CC (`FLAVersion.java:40`).
    Cc,
}

impl FlaVersion {
    /// All versions in declaration order (Java
    /// `values()`).
    pub const ALL: [Self; 14] = [
        Self::F1,
        Self::F2,
        Self::F3,
        Self::F4,
        Self::F5,
        Self::Mx,
        Self::Mx2004,
        Self::F8,
        Self::Cs3,
        Self::Cs4,
        Self::Cs5,
        Self::Cs55,
        Self::Cs6,
        Self::Cc,
    ];

    /// Declaration ordinal (Java `ordinal()`).
    #[must_use]
    pub const fn ordinal(self) -> usize {
        match self {
            Self::F1 => 0,
            Self::F2 => 1,
            Self::F3 => 2,
            Self::F4 => 3,
            Self::F5 => 4,
            Self::Mx => 5,
            Self::Mx2004 => 6,
            Self::F8 => 7,
            Self::Cs3 => 8,
            Self::Cs4 => 9,
            Self::Cs5 => 10,
            Self::Cs55 => 11,
            Self::Cs6 => 12,
            Self::Cc => 13,
        }
    }

    /// From declaration ordinal.
    #[must_use]
    pub fn from_ordinal(ordinal: usize) -> Option<Self> {
        Self::ALL.get(ordinal).copied()
    }

    /// Short name (Java `shortName` /
    /// `toString()`, `FLAVersion.java:100-104`).
    #[must_use]
    pub const fn short_name(self) -> &'static str {
        match self {
            Self::F1 => "F1",
            Self::F2 => "F2",
            Self::F3 => "F3",
            Self::F4 => "F4",
            Self::F5 => "F5",
            Self::Mx => "MX",
            Self::Mx2004 => "MX2004",
            Self::F8 => "F8",
            Self::Cs3 => "CS3",
            Self::Cs4 => "CS4",
            Self::Cs5 => "CS5",
            Self::Cs55 => "CS5.5",
            Self::Cs6 => "CS6",
            Self::Cc => "CC",
        }
    }

    /// Application name (Java `applicationName`,
    /// `FLAVersion.java:96-98`).
    #[must_use]
    pub const fn application_name(self) -> &'static str {
        match self {
            Self::F1 => "FutureSplash Animator",
            Self::F2 => "Macromedia Flash 2",
            Self::F3 => "Macromedia Flash 3",
            Self::F4 => "Macromedia Flash 4",
            Self::F5 => "Macromedia Flash 5",
            Self::Mx => "Macromedia Flash MX",
            Self::Mx2004 => "Macromedia Flash MX 2004",
            Self::F8 => "Macromedia Flash 8",
            Self::Cs3 => "Adobe Flash Professional CS 3",
            Self::Cs4 => "Adobe Flash Professional CS 4",
            Self::Cs5 => "Adobe Flash Professional CS 5",
            Self::Cs55 => "Adobe Flash Professional CS 5.5",
            Self::Cs6 => "Adobe Flash Professional CS 6",
            Self::Cc => "Adobe Flash Professional CC",
        }
    }

    /// Binary FLA version, when this version
    /// targets binary `.fla` (Java
    /// `getCfbFlaVersion()`, `FLAVersion.java:82-84`;
    /// `null` from CS5 on).
    #[must_use]
    pub const fn cfb_fla_version(self) -> Option<CfbFlaVersion> {
        match self {
            Self::F1 => Some(CfbFlaVersion::F1),
            Self::F2 => Some(CfbFlaVersion::F2),
            Self::F3 => Some(CfbFlaVersion::F3),
            Self::F4 => Some(CfbFlaVersion::F4),
            Self::F5 => Some(CfbFlaVersion::F5),
            Self::Mx => Some(CfbFlaVersion::Mx),
            Self::Mx2004 => Some(CfbFlaVersion::Mx2004),
            Self::F8 => Some(CfbFlaVersion::F8),
            Self::Cs3 => Some(CfbFlaVersion::Cs3),
            Self::Cs4 => Some(CfbFlaVersion::Cs4),
            Self::Cs5 | Self::Cs55 | Self::Cs6 | Self::Cc => None,
        }
    }

    /// XFL schema version string (Java
    /// `xflVersion()`, `FLAVersion.java:86-88`;
    /// `null` before CS5).
    #[must_use]
    pub const fn xfl_version(self) -> Option<&'static str> {
        match self {
            Self::Cs5 => Some("2.0"),
            Self::Cs55 => Some("2.1"),
            Self::Cs6 => Some("2.2"),
            Self::Cc => Some("2.4"),
            _ => None,
        }
    }

    /// Maximum SWF version (Java
    /// `maxSwfVersion()`, `FLAVersion.java:90-92`).
    #[must_use]
    pub const fn max_swf_version(self) -> i32 {
        match self {
            Self::F1 => 1,
            Self::F2 => 2,
            Self::F3 => 3,
            Self::F4 => 4,
            Self::F5 => 5,
            Self::Mx => 6,
            Self::Mx2004 => 7,
            Self::F8 => 8,
            Self::Cs3 => 9,
            Self::Cs4 | Self::Cs5 => 10,
            Self::Cs55 => 11,
            Self::Cs6 => 17,
            Self::Cc => i32::MAX,
        }
    }

    /// Minimum AS version (Java `minASVersion()`,
    /// `FLAVersion.java:94-96`).
    #[must_use]
    pub const fn min_as_version(self) -> i32 {
        match self {
            Self::Mx2004 | Self::F8 => 2,
            Self::Cs3 | Self::Cs4 | Self::Cs5 | Self::Cs55 | Self::Cs6 | Self::Cc => 3,
            _ => 1,
        }
    }

    /// Maximum AS version (Java `maxASVersion`,
    /// `FLAVersion.java:30-40` constructor args).
    #[must_use]
    pub const fn max_as_version(self) -> i32 {
        match self {
            Self::Mx2004
            | Self::F8
            | Self::Cs3
            | Self::Cs4
            | Self::Cs5
            | Self::Cs55
            | Self::Cs6
            | Self::Cc => 3,
            _ => 1,
        }
    }

    /// Whether library folders are supported
    /// (Java `supportsLibraryFolders()`,
    /// `FLAVersion.java:78-80`).
    #[must_use]
    pub const fn supports_library_folders(self) -> bool {
        self.ordinal() >= Self::F4.ordinal()
    }

    /// Parse by short name (case-insensitive)
    /// or XFL version string (Java
    /// `fromString`, `FLAVersion.java:106-116`).
    #[must_use]
    pub fn from_string(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|v| v.short_name().eq_ignore_ascii_case(value) || v.xfl_version() == Some(value))
    }
}

impl core::fmt::Display for FlaVersion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.short_name())
    }
}
