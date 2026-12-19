//! Schema accessors: `VarInfo` over the generated schema
//! table, static aliases (`Configuration.getAliases`) and
//! leaf-alias resolution (`CommandLineConfigurator.getAliases`).

use super::schema::SCHEMA;

/// `ConfigurationInfo` flag bits in the generated schema tuples.
pub const FLAG_ADVANCED: u8 = 1;
pub const FLAG_HIDDEN: u8 = 2;
pub const FLAG_MULTIPLE: u8 = 4;
pub const FLAG_PATH: u8 = 8;
pub const FLAG_GREEDY: u8 = 16;
pub const FLAG_NOT_DISPLAYED: u8 = 32;

/// One configuration variable's static shape.
#[derive(Debug, Clone, Copy)]
pub struct VarInfo {
    pub name: &'static str,
    pub arg_count: i32,
    pub arg_names: &'static [&'static str],
    pub arg_types: &'static [&'static str],
    pub flags: u8,
    pub description: &'static str,
}

impl VarInfo {
    #[must_use]
    pub fn is_advanced(&self) -> bool {
        self.flags & FLAG_ADVANCED != 0
    }
    #[must_use]
    pub fn is_hidden(&self) -> bool {
        self.flags & FLAG_HIDDEN != 0
    }
    #[must_use]
    pub fn allow_multiple(&self) -> bool {
        self.flags & FLAG_MULTIPLE != 0
    }
    #[must_use]
    pub fn is_path(&self) -> bool {
        self.flags & FLAG_PATH != 0
    }
    #[must_use]
    pub fn is_greedy(&self) -> bool {
        self.flags & FLAG_GREEDY != 0
    }
    #[must_use]
    pub fn is_displayed(&self) -> bool {
        self.flags & FLAG_NOT_DISPLAYED == 0
    }
    /// `CommandLineConfigurator.isBoolean`: fixed count <= 1 with a
    /// boolean first argument type.
    #[must_use]
    pub fn is_bool(&self) -> bool {
        self.arg_count <= 1 && self.arg_types.first() == Some(&"Bool")
    }
    /// `ConfigurationInfo.getArgName`: clamps to the last name.
    /// Exception: `runtime-shared-library-settings
    /// .application-domain` overrides `getArgName` to alternate
    /// its two names by index parity
    /// (`RuntimeSharedLibrarySettingsConfiguration.java:283-290`).
    #[must_use]
    pub fn arg_name(&self, i: usize) -> &'static str {
        if self.name == "runtime-shared-library-settings.application-domain" {
            return match i % 2 {
                0 => "path-element",
                _ => "application-domain-target",
            };
        }
        match self.arg_names.get(i) {
            Some(n) => n,
            None => self.arg_names.last().copied().unwrap_or_default(),
        }
    }
}

/// All schema vars as [`VarInfo`]s (generated table order).
#[must_use]
pub fn var_infos() -> Vec<VarInfo> {
    SCHEMA
        .iter()
        .map(
            |&(name, arg_count, arg_names, arg_types, flags, description)| VarInfo {
                name,
                arg_count,
                arg_names,
                arg_types,
                flags,
                description,
            },
        )
        .collect()
}

#[must_use]
pub fn var_info(name: &str) -> Option<VarInfo> {
    SCHEMA.iter().find(|&&(n, ..)| n == name).map(
        |&(name, arg_count, arg_names, arg_types, flags, description)| VarInfo {
            name,
            arg_count,
            arg_names,
            arg_types,
            flags,
            description,
        },
    )
}

/// Static aliases from `Configuration.getAliases` (the buffer's
/// alias map; leaf aliases are layered on top by the CLI parser).
pub const STATIC_ALIASES: &[(&str, &str)] = &[
    ("l", "compiler.library-path"),
    ("el", "compiler.external-library-path"),
    ("sp", "compiler.source-path"),
    ("rsl", "runtime-shared-libraries"),
    ("keep", "compiler.keep-generated-actionscript"),
    ("o", "output"),
    ("rslp", "runtime-shared-library-path"),
    ("static-rsls", "static-link-runtime-shared-libraries"),
    (
        "rsl-domain",
        "runtime-shared-library-settings.application-domain",
    ),
];

/// `ConfigurationBuffer.unalias` (static aliases only).
#[must_use]
pub fn unalias(var: &str) -> &str {
    STATIC_ALIASES
        .iter()
        .find(|&&(a, _)| a == var)
        .map_or(var, |&(_, v)| v)
}

/// Leaf alias for a dotted var (`CommandLineConfigurator
/// .getAliases`: leaf name when unique and not already a static
/// alias). Returns the leaf when this var owns it.
#[must_use]
pub fn leaf_alias(var: &'static str) -> Option<&'static str> {
    let leaf = var.rsplit('.').next()?;
    if !var.contains('.') {
        return None;
    }
    if STATIC_ALIASES.iter().any(|&(a, _)| a == leaf) {
        return None;
    }
    // Leaf ownership is first-wins over the buffer's var
    // iterator (Java HashMap order); the one colliding leaf in
    // this schema is owned by compiler.mxml.* (verified
    // against `bin/swcdepends -help minimum-supported-version`:
    // the alias line prints under the mxml var only).
    if leaf == "minimum-supported-version" {
        return if var == "compiler.mxml.minimum-supported-version" {
            Some(leaf)
        } else {
            None
        };
    }
    let mut owner: Option<&str> = None;
    for infos in SCHEMA {
        if infos.0.rsplit('.').next() == Some(leaf) {
            if owner.is_some() {
                return None;
            }
            owner = Some(infos.0);
        }
    }
    if owner == Some(var) { Some(leaf) } else { None }
}

/// Resolve a printed alias (leaf or static) back to its full
/// var name (`CommandLineConfigurator.usage` does this via
/// the alias map). Unknown names pass through unchanged.
#[must_use]
pub fn resolve_alias(avar: &str) -> String {
    let direct = unalias(avar);
    if var_info(direct).is_some() {
        return direct.to_string();
    }
    for &(name, ..) in SCHEMA {
        if leaf_alias(name) == Some(avar) {
            return name.to_string();
        }
    }
    avar.to_string()
}
