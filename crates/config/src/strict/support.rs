//! Schema lookup, error shape, and Java numeric decoding for the strict
//! walker. Rule citations live on the items themselves.

use super::schema;

/// `ConfigurationBuffer.isChildConfig` (`ConfigurationBuffer.java:620-623`).
pub(super) fn is_child_config(fullname: &str) -> bool {
    schema::CHILD_CONFIGS
        .iter()
        .any(|(name, _)| *name == fullname)
}

/// The buffer's alias map: `Configuration.getAliases`
/// (`Configuration.java:200-217`, installed on the mxmlc buffer at
/// `Mxmlc.java:106`). `ConfigurationBuffer.unalias` (`ConfigurationBuffer.java:1064`)
/// resolves an alias to its canonical var before every schema lookup
/// (`isValidVar`:613, `getInfo`:594, `getVarArgCount`:630,
/// `getVarArgName`:600-611, `setVar`:136).
pub(super) const ALIASES: &[(&str, &str)] = &[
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

/// `ConfigurationBuffer.unalias` (`ConfigurationBuffer.java:1064`): a single
/// map lookup, no recursion. A name that is not an alias is its own canonical
/// name.
pub(super) fn unalias(name: &str) -> &str {
    ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map_or(name, |(_, var)| *var)
}

/// `ConfigurationBuffer.isValidVar`/`getInfo`/`getVarArgCount`/`getVarArgName`
/// (`ConfigurationBuffer.java:613-634`, `:600-611`). Unaliases first, then
/// looks up the reflective schema. Returns
/// `(canonical_name, arg_count, arg_names, arg_types)`; the canonical name is
/// what Java passes into `ConfigurationValue`/`IncorrectArgumentCount`.
pub(super) fn lookup(name: &str) -> Option<(&str, i32, &[&str], &[&str])> {
    let canonical = unalias(name);
    schema::SCHEMA
        .iter()
        .find(|(var, _, _, _)| *var == canonical)
        .map(|(var, count, names, types)| (*var, *count, *names, *types))
}

/// One strict rejection: reference `{path}({line}): Error: {body}` shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrictError {
    /// Source line (1-based). `None` for whole-file errors (empty input).
    pub line: Option<u32>,
    /// Reference message body (no `Error:` prefix, no source).
    pub body: String,
    /// Offending source line (reference excerpt).
    pub excerpt: Option<String>,
}

impl StrictError {
    pub(crate) fn at(text: &str, line: u32, body: String) -> Self {
        let excerpt = text
            .lines()
            .nth(line.saturating_sub(1) as usize)
            .map(str::to_string);
        Self {
            line: Some(line),
            body,
            excerpt,
        }
    }

    /// Render against a display path (`<WORKDIR>/bad.xml`).
    #[must_use]
    pub fn to_reference_line(&self, path: &str) -> String {
        match (self.line, &self.excerpt) {
            (Some(line), Some(excerpt)) => {
                format!("{path}({line}): Error: {}\n\n{excerpt}\n", self.body)
            }
            _ => format!("{path}: Error: {}\n", self.body),
        }
    }
}

/// Value kind for single-arg vars (`ConfigurationBuffer.buildArgList`,
/// `ConfigurationBuffer.java:974-1027`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Bool,
    Int,
    Long,
    Str,
}

impl Kind {
    pub(super) fn from_schema(name: &str) -> Self {
        match name {
            "Bool" => Kind::Bool,
            "Int" => Kind::Int,
            "Long" => Kind::Long,
            _ => Kind::Str,
        }
    }
}

/// Java `Integer.decode` / `Long.decode` (`ConfigurationBuffer.java:985,998`):
/// optional sign, then `0x`/`0X`/`#` hex, `0` octal, or decimal.
pub(super) fn decode(value: &str) -> Option<i128> {
    let s = value.trim();
    let (negative, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let (radix, digits) =
        if let Some(r) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            (16, r)
        } else if let Some(r) = rest.strip_prefix('#') {
            (16, r)
        } else if rest.len() > 1 && rest.starts_with('0') {
            (8, &rest[1..])
        } else {
            (10, rest)
        };
    if digits.is_empty() {
        return None;
    }
    let magnitude = i128::from_str_radix(digits, radix).ok()?;
    Some(if negative { -magnitude } else { magnitude })
}

/// Expand the `{locale}` path token for each configured locale
/// (`CompilerConfiguration.expandLocaleToken:263-303`, reached from
/// `cfgSourcePath:1989` and `:1996`). A path with no token yields itself.
/// The strict walker sees one file at a time, so the hermetic default locale
/// is the `en_US` pinned by `FlexConfig::defaults()` / shipped flex-config.xml.
pub(super) fn expand_locale(path: &str, locales: &[&str]) -> Vec<String> {
    if !path.contains("{locale}") {
        return vec![path.to_string()];
    }
    locales
        .iter()
        .map(|locale| path.replace("{locale}", locale))
        .collect()
}
