// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (subset) of `com.jpexs.decompiler.flash.AppResources`:
//! Java reads a `ResourceBundle` (`flash/locales/AppResources*.properties`).
//! Only the default-bundle keys the decompiler graph items use are
//! embedded here (`decompilerMark` from `AppResources.properties`);
//! missing keys return the key itself instead of throwing
//! `MissingResourceException` (documented PARTIAL in the file map).

/// Default-bundle keys used by the graph decompiler items.
#[must_use]
pub fn translate(key: &str) -> String {
    match key {
        // AppResources.properties: decompilerMark = decompiler mark
        "decompilerMark" => "decompiler mark".to_string(),
        // AppResources.properties:67-68
        "decompilationWarning.obfuscatedIdentifiers" => {
            "WARNING: The original code has obfuscated identifiers.".to_string()
        }
        "decompilationWarning.replacementsFollow" => "List of replacements follows:".to_string(),
        other => other.to_string(),
    }
}
