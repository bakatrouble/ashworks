//! Document model: the extraction result shared by the XML, JSON and
//! HTML emitters.
//!
//! Shapes mirror the reference asdoc intermediate model
//! (`flex2.compiler.asdoc.DocComment`, `DocComment.java:31-145`):
//! packages, classes/interfaces, methods (incl. getters/setters), and
//! fields, each carrying its parsed doc comment and `[...]` metadata.
//! `toplevel.xml` records mirror `TopLevelGenerator` elements
//! (`TopLevelGenerator.java:317-548`): `classRec`/`interfaceRec`,
//! `method`, `field`, `packageRec`.

/// Access of a type or member. `Namespace` is a user-namespace qualifier
/// (`flash_proxy function …`); its payload is the qualifier name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Access {
    Public,
    Protected,
    Private,
    Internal,
    Namespace(String),
}

impl Access {
    /// Reference spelling (`public`, `p` for internal members' fullname
    /// prefix, …): the attribute text for the fixed four, the namespace
    /// name for `Namespace`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Public => "public",
            Self::Protected => "protected",
            Self::Private => "private",
            Self::Internal => "internal",
            Self::Namespace(name) => name,
        }
    }

    /// Fullname segment prefix for a member of explicit non-public
    /// access, mirroring the reference forms (`protected:helper`,
    /// `private:secret`, `pkg:plain` for internal; see probe output in
    /// `tests/unit/extract.rs`). `None` for public (bare name) and for
    /// internal members in the default package.
    #[must_use]
    pub fn fullname_prefix(&self, package: &str) -> Option<String> {
        match self {
            Self::Public => None,
            Self::Protected => Some("protected:".to_string()),
            Self::Private => Some("private:".to_string()),
            Self::Internal => {
                if package.is_empty() {
                    None
                } else {
                    Some(format!("{package}:"))
                }
            }
            Self::Namespace(name) => Some(format!("{name}:")),
        }
    }
}

/// One `@tag` from a doc comment, in source order. `value` is the tag
/// text after the tag name, trimmed; boolean tags (`@private`,
/// `@inheritDoc`) carry an empty value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocTag {
    pub name: String,
    pub value: String,
}

/// A parsed `/** … */` doc comment: description text (everything before
/// the first `@tag`) plus the tags in source order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocComment {
    pub description: String,
    pub tags: Vec<DocTag>,
}

impl DocComment {
    /// All values of tag `name` in source order (`@param`, `@see`, …).
    #[must_use]
    pub fn tag_values(&self, name: &str) -> Vec<&str> {
        self.tags
            .iter()
            .filter(|tag| tag.name == name)
            .map(|tag| tag.value.as_str())
            .collect()
    }

    /// First value of tag `name` (`@return`, `@default`, …).
    #[must_use]
    pub fn tag(&self, name: &str) -> Option<&str> {
        self.tags
            .iter()
            .find(|tag| tag.name == name)
            .map(|tag| tag.value.as_str())
    }

    #[must_use]
    pub fn has_tag(&self, name: &str) -> bool {
        self.tags.iter().any(|tag| tag.name == name)
    }

    /// `@private` — the reference keeps the member in `toplevel.xml`
    /// (with a `<private/>` element) but excludes it from HTML
    /// (`DocComment.hasPrivateTag`, `DocComment.java:117`).
    #[must_use]
    pub fn is_private(&self) -> bool {
        self.has_tag("private")
    }

    /// Description for `@param name`: the text after the first word of
    /// the first matching `@param` tag (the reference keeps the raw
    /// `name text` form in `<param>`; see `TopLevelGenerator.emitTags`).
    #[must_use]
    pub fn param_description(&self, param: &str) -> Option<String> {
        self.tag_values("param").into_iter().find_map(|value| {
            let mut parts = value.splitn(2, char::is_whitespace);
            let name = parts.next()?;
            let rest = parts.next().unwrap_or_default().trim();
            (name == param).then(|| rest.to_string())
        })
    }
}

/// One `[...]` metadata item (`key=value` or keyless).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetaArg {
    pub key: Option<String>,
    pub value: String,
}

/// One `[...]` annotation on a definition (mirrors `MetaDataNode`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Metadata {
    pub name: String,
    pub args: Vec<MetaArg>,
}

/// One formal parameter. `ty` is the qualified source type (`*` is
/// stored as `None`); `default` is the source text of the default
/// expression. `rest` marks `...name` (reference XML type
/// `restParam`, `DocComment.getParamTypes` `DocComment.java:77`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub ty: Option<String>,
    pub rest: bool,
    pub default: Option<String>,
}

/// Member shape. Getters/setters stay separate records (as in
/// `toplevel.xml`); the HTML emitter groups them into properties.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberKind {
    Method,
    Constructor,
    Getter,
    Setter,
    Field,
}

impl MemberKind {
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Method => "method",
            Self::Constructor => "constructor",
            Self::Getter => "getter",
            Self::Setter => "setter",
            Self::Field => "field",
        }
    }
}

/// One documented member. For methods `ty` is the result type; for
/// fields the variable type. `default` is the initializer source text
/// (fields) — parameters carry their own defaults.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "static/final/override/const are orthogonal AS3 modifier flags mirrored from the reference records, not a state machine"
)]
pub struct Member {
    pub name: String,
    pub kind: MemberKind,
    pub access: Access,
    pub is_static: bool,
    pub is_final: bool,
    pub is_override: bool,
    pub is_const: bool,
    pub ty: Option<String>,
    pub params: Vec<Param>,
    pub default: Option<String>,
    pub metadata: Vec<Metadata>,
    pub doc: DocComment,
}

impl Member {
    #[must_use]
    pub fn is_accessor(&self) -> bool {
        matches!(self.kind, MemberKind::Getter | MemberKind::Setter)
    }

    /// Reference `fullname` in `toplevel.xml` (`TopLevelGenerator`
    /// `emitFunction`/`emitField`): `pkg:Type/name`, access-prefixed
    /// segment for non-public members, `/get`·`/set` suffix for
    /// accessors. Interface methods carry the reference's doubled
    /// owner form (`pkg:Iface/pkg:Iface:name`).
    #[must_use]
    pub fn fullname(&self, owner: &TypeDef) -> String {
        let owner_full = owner.fullname();
        if owner.kind == TypeKind::Interface && self.kind == MemberKind::Method {
            return format!("{owner_full}/{owner_full}:{}", self.name);
        }
        let prefix = self
            .access
            .fullname_prefix(&owner.package)
            .unwrap_or_default();
        let suffix = match self.kind {
            MemberKind::Getter => "/get",
            MemberKind::Setter => "/set",
            _ => "",
        };
        format!("{owner_full}/{prefix}{}{suffix}", self.name)
    }
}

/// Class or interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeKind {
    Class,
    Interface,
}

impl TypeKind {
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::Interface => "interface",
        }
    }
}

/// One documented type, members in source order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeDef {
    pub name: String,
    pub kind: TypeKind,
    pub package: String,
    pub access: Access,
    pub is_final: bool,
    pub is_dynamic: bool,
    /// `extends` target (classes), qualified source form.
    pub base: Option<String>,
    /// `implements` list (classes).
    pub interfaces: Vec<String>,
    /// `extends` list (interfaces).
    pub bases: Vec<String>,
    pub source_file: String,
    pub metadata: Vec<Metadata>,
    pub doc: DocComment,
    pub members: Vec<Member>,
}

impl TypeDef {
    /// `pkg:Name`, or bare `Name` in the default package (the
    /// reference MXML form, `fullname='Comp'`).
    #[must_use]
    pub fn fullname(&self) -> String {
        if self.package.is_empty() {
            self.name.clone()
        } else {
            format!("{}:{}", self.package, self.name)
        }
    }

    /// Dotted `pkg.Name` form (the `-doc-classes`/`-exclude-classes`
    /// argument spelling).
    #[must_use]
    pub fn dotted(&self) -> String {
        if self.package.is_empty() {
            self.name.clone()
        } else {
            format!("{}.{}", self.package, self.name)
        }
    }

    #[must_use]
    pub fn is_public(&self) -> bool {
        self.access == Access::Public && !self.doc.is_private()
    }
}

/// `namespace name [= …]` at package level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamespaceDef {
    pub name: String,
    pub access: Access,
    pub doc: DocComment,
}

/// One package: its types, package-level functions/variables, and
/// namespace definitions, each in source order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageDef {
    pub name: String,
    pub doc: DocComment,
    pub types: Vec<TypeDef>,
    /// Top-level functions/variables (reference `p:topFunc` form).
    pub members: Vec<Member>,
    pub namespaces: Vec<NamespaceDef>,
}

/// The whole document model (sorted by package name on build).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Document {
    pub packages: Vec<PackageDef>,
}

impl Document {
    /// Merge `other`'s packages into this one by name (first package
    /// doc wins), then sort packages by name and types by
    /// `(name, source_file)` for deterministic output.
    pub fn absorb(&mut self, other: Document) {
        for pkg in other.packages {
            match self.packages.iter_mut().find(|p| p.name == pkg.name) {
                Some(existing) => {
                    if existing.doc.description.is_empty() && !pkg.doc.description.is_empty() {
                        existing.doc = pkg.doc.clone();
                    }
                    existing.types.extend(pkg.types);
                    existing.members.extend(pkg.members);
                    existing.namespaces.extend(pkg.namespaces);
                }
                None => self.packages.push(pkg),
            }
        }
        self.sort();
    }

    /// Deterministic ordering: packages by name, types by
    /// `(fullname, source_file)`.
    pub fn sort(&mut self) {
        for pkg in &mut self.packages {
            pkg.types.sort_by(|a, b| {
                a.fullname()
                    .cmp(&b.fullname())
                    .then_with(|| a.source_file.cmp(&b.source_file))
            });
        }
        self.packages.sort_by(|a, b| a.name.cmp(&b.name));
    }

    /// Drop types excluded by `-exclude-classes` (dotted or
    /// `pkg:Name` spellings) and apply `-doc-classes` /
    /// `-doc-namespaces` keep-filters when non-empty.
    pub fn filter(&mut self, args: &crate::args::AsdocArgs) {
        let excluded: Vec<String> = args
            .exclude_classes
            .iter()
            .map(|c| normalize_class(c))
            .collect();
        let doc_classes: Vec<String> = args
            .doc_classes
            .iter()
            .map(|c| normalize_class(c))
            .collect();
        for pkg in &mut self.packages {
            pkg.types.retain(|ty| {
                let key = ty.fullname();
                !excluded.contains(&key)
                    && (doc_classes.is_empty() || doc_classes.contains(&key))
                    && (args.doc_namespaces.is_empty() || args.doc_namespaces.contains(&pkg.name))
            });
        }
        self.packages.retain(|pkg| {
            !pkg.types.is_empty() || !pkg.members.is_empty() || !pkg.namespaces.is_empty()
        });
    }
}

/// Normalize a `-doc-classes`/`-exclude-classes` argument (`a.b.C`)
/// to fullname form (`a.b:C`); default-package names pass through.
fn normalize_class(arg: &str) -> String {
    match arg.rfind('.') {
        Some(at) if !arg[..at].contains(':') => format!("{}:{}", &arg[..at], &arg[at + 1..]),
        _ => arg.to_string(),
    }
}
