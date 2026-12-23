//! Text scrapers feeding the generated units (metadata + MXML/CSS roots).

use super::sanitize;

/// Scan ActionScript text for `[ResourceBundle("name")]` metadata values
/// (mirrors `SyntaxTreeEvaluator.processResourceBundle`, which feeds
/// `unit.resourceBundleHistory`). Handles both quote styles; duplicates
/// are dropped, order of first appearance is kept.
#[must_use]
pub fn scrape_resource_bundles(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("ResourceBundle") {
        let after = &rest[at + "ResourceBundle".len()..];
        let open = after.find('(');
        let Some(open) = open else {
            rest = after;
            continue;
        };
        let inside = &after[open + 1..];
        let inside = inside.trim_start();
        let quote = inside.chars().next();
        let Some(q) = quote else {
            rest = inside;
            continue;
        };
        if q != '"' && q != '\'' {
            rest = inside;
            continue;
        }
        let body = &inside[1..];
        if let Some(end) = body.find(q) {
            let name = &body[..end];
            if !name.is_empty() && !out.iter().any(|n| n == name) {
                out.push(name.to_string());
            }
            rest = &body[end + 1..];
        } else {
            rest = body;
        }
    }
    out
}

/// Scan ActionScript text for type-name metadata dependencies:
/// class-level `[Event(... type="...")]` (`processEventMetaData`,
/// `SyntaxTreeEvaluator.java:488-495`), class-level
/// `[Style(... type="...")]` (`StyleEvaluator.processStyle` adds
/// the `type` value to `unit.expressions`,
/// `StyleEvaluator.java:63-81`), and member-level
/// `[ArrayElementType("...")]` / `[InstanceType("...")]`
/// (`SyntaxTreeEvaluator.java:356-366,462-472`), each of which
/// adds the named type to `unit.expressions`. A `[Event]`/`[Style]`
/// without a `type` item records nothing. Duplicates are dropped,
/// order of first appearance is kept.
#[must_use]
pub fn scrape_metadata_type_deps(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let after = rest[open + 1..].trim_start();
        let id_len = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        let id = &after[..id_len];
        let kind = match id {
            "Event" | "Style" => 0,
            "ArrayElementType" | "InstanceType" => 1,
            _ => {
                rest = &rest[open + 1..];
                continue;
            }
        };
        let Some(args) = after[id_len..].trim_start().strip_prefix('(') else {
            rest = &rest[open + 1..];
            continue;
        };
        let Some((inside, tail)) = split_paren_list(args) else {
            break;
        };
        let ty = if kind == 0 {
            metadata_type_value(inside)
        } else {
            first_quoted(inside)
        };
        if let Some(ty) = ty
            && !ty.is_empty()
            && !out.iter().any(|seen| seen == &ty)
        {
            out.push(ty);
        }
        rest = tail;
    }
    out
}

/// `(args, tail)` of a parenthesized list, honoring quoted strings.
fn split_paren_list(args: &str) -> Option<(&str, &str)> {
    let mut quote: Option<char> = None;
    let mut depth = 0usize;
    for (i, c) in args.char_indices() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
            }
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '(' => depth += 1,
            None if c == ')' => {
                if depth == 0 {
                    return Some((&args[..i], &args[i + 1..]));
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

/// First quoted string literal in `s`.
fn first_quoted(s: &str) -> Option<String> {
    let start = s.find(['"', '\''])?;
    let q = s[start..].chars().next()?;
    let body = &s[start + 1..];
    body.find(q).map(|end| body[..end].to_string())
}

/// The `type = "..."` item value of an `[Event(...)]` argument list.
fn metadata_type_value(args: &str) -> Option<String> {
    let mut rest = args;
    while let Some(at) = rest.find("type") {
        let after = rest[at + "type".len()..].trim_start();
        let Some(eq) = after.strip_prefix('=') else {
            rest = &rest[at + "type".len()..];
            continue;
        };
        return first_quoted(eq.trim_start());
    }
    None
}

/// Scan generated ActionScript for `import qname;` statements. A generated
/// compilation unit's imports are the dependency roots Java records for it
/// (`modules/compiler/src/java/flex2/compiler/as3/SyntaxTreeEvaluator.java:365-378`):
/// seeding SWC metadata harvest with them lets a class pulled in transitively
/// contribute its `[ResourceBundle]` name to the loader's
/// `compiledResourceBundleNames` union
/// (`modules/compiler/src/java/flex2/tools/PreLink.java:848-857`). Wildcard
/// and namespace imports name no single definition and are skipped.
#[must_use]
pub fn scrape_as3_imports(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("import ") else {
            continue;
        };
        let Some(name) = rest.strip_suffix(';') else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() || name.ends_with(".*") || name.chars().any(char::is_whitespace) {
            continue;
        }
        if !out.iter().any(|seen| seen == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// Import roots of staged generated embed-class sources (FXG text wrappers
/// among them). Those sources compile in a later batch, so their imports are
/// absent from `root_deps(units)` when the loader's first-batch snapshot is
/// taken; seeding the SWC `[ResourceBundle]` metadata harvest with them lets
/// a transitively pulled class contribute its bundle name to
/// `compiledResourceBundleNames` (`PreLink.java:848-857`,
/// `SyntaxTreeEvaluator.java:365-378`).
#[must_use]
pub fn embed_class_import_roots(units: &[ash_resolve::CompilationUnit]) -> Vec<String> {
    let mut out = Vec::new();
    for unit in units {
        for embed_class in &unit.assets.embed_classes {
            for name in scrape_as3_imports(&embed_class.code) {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
    }
    out
}

/// Scan ActionScript text for bare `[Mixin]` annotations and return the
/// annotated class names (mirrors `SyntaxTreeEvaluator`, which records the
/// enclosing class in `unit.mixins`).
#[must_use]
pub fn scrape_mixins(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("[Mixin]") {
        let after = &rest[at + "[Mixin]".len()..];
        // The annotated declaration follows: `… class Name …`.
        if let Some(ci) = after.find("class") {
            let tail = after[ci + "class".len()..].trim_start().to_string();
            let end = tail
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(tail.len());
            let name = &tail[..end];
            if !name.is_empty() && !out.iter().any(|n| n == name) {
                out.push(name.to_string());
            }
            rest = &after[ci + "class".len() + end..];
        } else {
            break;
        }
    }
    out
}

/// Scan ActionScript text for `[RequiresLicense(...)]` annotations
/// and return `(id, handler)` pairs with Java's defaults applied
/// (`SyntaxTreeEvaluator.processLicenseMetaData`: id defaults to the
/// annotated class's package or the class name, handler to
/// `<package>.LicenseHandler` / `<id>LicenseHandler`, then
/// `NodeMagic.normalizeClassName`). The annotated class is the next
/// `class Name` declaration, qualified by the package declaration
/// when present (the `scrape_mixins` text-transfer precedent). One
/// entry per annotation, encounter order kept (Java's map then
/// iterates its own order; the port surfaces errors in this order).
#[must_use]
pub fn scrape_license_reqs(text: &str) -> Vec<(String, String)> {
    let package = source_package(text);
    let mut out: Vec<(String, String)> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("[RequiresLicense") {
        let after = &rest[at + "[RequiresLicense".len()..];
        let Some(args) = after.trim_start().strip_prefix('(') else {
            rest = after;
            continue;
        };
        let Some((inside, tail)) = split_paren_list(args) else {
            break;
        };
        if let Some(class) = annotated_class_name(tail) {
            let qualified = if package.is_empty() {
                class.clone()
            } else {
                format!("{package}.{class}")
            };
            let class_package = qualified.rsplit_once('.').map(|(p, _)| p.to_string());
            let id = metadata_attr_value(inside, "id")
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| class_package.clone().unwrap_or_else(|| qualified.clone()));
            let handler = metadata_attr_value(inside, "handler")
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| match &class_package {
                    Some(p) => format!("{p}.LicenseHandler"),
                    None => format!("{id}LicenseHandler"),
                });
            out.push((id, normalize_class_name(&handler)));
        }
        rest = tail;
    }
    out
}

/// The file's `package …` declaration name, or `""` (global package).
fn source_package(text: &str) -> String {
    match text.find("package ") {
        Some(p) => {
            let tail = text[p + "package ".len()..].trim_start();
            let end = tail
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
                .unwrap_or(tail.len());
            tail[..end].to_string()
        }
        None => String::new(),
    }
}

/// Next `class Name` declaration after `text` (the annotated
/// declaration for a metadata annotation, `scrape_mixins` shape).
fn annotated_class_name(text: &str) -> Option<String> {
    let ci = text.find("class")?;
    let tail = text[ci + "class".len()..].trim_start();
    let end = tail
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(tail.len());
    let name = &tail[..end];
    (!name.is_empty()).then(|| name.to_string())
}

/// One `key="value"` / `key='value'` attribute in a metadata arg list.
fn metadata_attr_value(args: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=");
    let start = args.find(&needle)? + needle.len();
    let rest = args[start..].trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let body = &rest[1..];
    body.find(quote).map(|end| body[..end].to_string())
}

/// `NodeMagic.normalizeClassName` port: dotted package + short name
/// folded to colon form (the symbol-table census shape).
fn normalize_class_name(handler: &str) -> String {
    match handler.rsplit_once('.') {
        Some((package, short)) if !package.is_empty() && !short.is_empty() => {
            format!("{package}:{short}")
        }
        _ => handler.to_string(),
    }
}

/// First element local name of an MXML document (`Application` for
/// `<s:Application …>`, `VBox` for `<mx:VBox …>`). Skips the XML prolog,
/// comments, DOCTYPE and processing instructions. Returns `None` when no
/// element is found.
#[must_use]
pub fn mxml_root_local(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        i += 1;
        if i >= bytes.len() {
            break;
        }
        match bytes[i] {
            b'?' => {
                // Processing instruction (incl. the prolog): skip to `?>`.
                while i + 1 < bytes.len() && !(bytes[i] == b'?' && bytes[i + 1] == b'>') {
                    i += 1;
                }
                i += 2;
            }
            b'!' => {
                // Comment or DOCTYPE: comments end at `-->`.
                if text[i..].starts_with("!--") {
                    if let Some(end) = text[i..].find("-->") {
                        i += end + 3;
                    } else {
                        break;
                    }
                } else {
                    while i < bytes.len() && bytes[i] != b'>' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'/' => {
                i += 1;
            }
            _ => {
                // Element open tag: read `prefix:Local` up to whitespace/`/`/`>`.
                let start = i;
                while i < bytes.len()
                    && !bytes[i].is_ascii_whitespace()
                    && bytes[i] != b'/'
                    && bytes[i] != b'>'
                {
                    i += 1;
                }
                let qualified = &text[start..i];
                let local = qualified.rsplit(':').next().unwrap_or(qualified);
                if !local.is_empty() {
                    return Some(local.to_string());
                }
            }
        }
    }
    None
}

/// File stem sanitized like the adapters do, for CSS-root factory/style
/// names.
#[must_use]
pub fn css_stem(source_name: &str) -> String {
    let normalized = source_name.replace('\\', "/");
    let file = normalized.rsplit('/').next().unwrap_or(&normalized);
    let stem = file.split('.').next().unwrap_or(file);
    sanitize(stem)
}
