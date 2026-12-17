//! `PackageItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Import, ImportDirectiveItem, Tokens};
use genco::fmt;

/// Structured `package` language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageItem {
    pub name: String,
    pub imports: Vec<String>,
    /// Explicit import directives (including unterminated ones), used
    /// in place of [`Self::imports`] when non-empty.
    pub directives: Vec<ImportDirectiveItem>,
    pub body: Tokens,
}

impl ItemFormat for PackageItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let name = this.name.as_str();
            let imports = this.imports.iter().map(String::as_str).collect::<Vec<_>>();
            let body = &this.body;
            let imports = imports.as_slice();
            let mut contents = Tokens::new();
            if this.directives.is_empty() {
                for import in imports {
                    contents.push();
                    contents.append(Import((*import).to_owned()));
                }
                if !imports.is_empty() {
                    contents.push();
                }
            } else {
                for directive in &this.directives {
                    contents.push();
                    contents.append(directive.clone());
                }
                contents.push();
            }
            contents.append(body);
            let header = if name.is_empty() {
                "package".to_owned()
            } else {
                format!("package {name}")
            };
            let mut result = Tokens::new();
            result.append(header);
            if config.collapse_empty_blocks && contents.is_empty() {
                if config.open_brace_new_line {
                    result.push();
                    result.append("{}");
                } else {
                    result.append(" {}");
                }
            } else {
                if config.open_brace_new_line {
                    result.push();
                    result.append("{");
                } else {
                    result.append(" {");
                }
                if config.indent_package_contents {
                    result.indent();
                    result.append(&contents);
                    result.unindent();
                } else {
                    result.push();
                    result.append(&contents);
                    result.push();
                }
                result.append("}");
            }
            crate::Declaration::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl PackageItem {
    /// Construct a package with imports inside its braces.
    ///
    /// `name` may be empty for the default package. Each import is a qualified
    /// name or wildcard; names and the body must already be valid AS3.
    #[must_use]
    pub fn new(name: &str, imports: &[&str], body: &Tokens) -> Self {
        PackageItem {
            name: name.to_owned(),
            imports: imports.iter().map(|s| (*s).to_owned()).collect(),
            directives: Vec::new(),
            body: body.clone(),
        }
    }

    /// Construct a package from explicit import directives, so
    /// individual imports can be unterminated (ASI-reliant templates).
    #[must_use]
    pub fn with_directives(name: &str, directives: &[ImportDirectiveItem], body: &Tokens) -> Self {
        PackageItem {
            name: name.to_owned(),
            imports: Vec::new(),
            directives: directives.to_vec(),
            body: body.clone(),
        }
    }

    /// Construct the directives form and wrap it in a token stream.
    #[must_use]
    pub fn tokens_with_directives(
        name: &str,
        directives: &[ImportDirectiveItem],
        body: &Tokens,
    ) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::with_directives(name, directives, body));
        result
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(name: &str, imports: &[&str], body: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(name, imports, body));
        result
    }
}
