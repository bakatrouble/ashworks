//! Structured attribute lists ([`Attrs`], FLEX-294 S4; design
//! `docs/workflow/design-ids-visitor-facts.md` section 3.1).
//!
//! The historical `Vec<String>` form made every consumer re-scan
//! spellings (`attrs.iter().any(|a| a == "static")`) and lose the
//! modifier/namespace distinction. [`Attrs`] keeps the faithful
//! source-order word list (`words`, including unknown words such as
//! user-namespace qualifiers and `*`, so diagnostics that quote the
//! first attribute stay identical) with derived query views:
//! [`Modifiers`] bitflags for the known keyword attributes, the
//! first namespace qualifier, and the remaining unknown words.

use flex_ids::Symbol;

/// Known attribute keywords as bitflags (`public`, `static`, …,
/// plus the `get`/`set`/`prototype`/`static_protected` words
/// synthesized or consumed by later passes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers(u32);

impl Modifiers {
    pub const PUBLIC: Self = Self(1 << 0);
    pub const PRIVATE: Self = Self(1 << 1);
    pub const PROTECTED: Self = Self(1 << 2);
    pub const INTERNAL: Self = Self(1 << 3);
    pub const STATIC: Self = Self(1 << 4);
    pub const FINAL: Self = Self(1 << 5);
    pub const OVERRIDE: Self = Self(1 << 6);
    pub const DYNAMIC: Self = Self(1 << 7);
    pub const NATIVE: Self = Self(1 << 8);
    pub const GET: Self = Self(1 << 9);
    pub const SET: Self = Self(1 << 10);
    pub const PROTOTYPE: Self = Self(1 << 11);
    pub const STATIC_PROTECTED: Self = Self(1 << 12);

    /// All access-modifier bits (`public`/`private`/`protected`/
    /// `internal`).
    pub const ACCESS: Self =
        Self(Self::PUBLIC.0 | Self::PRIVATE.0 | Self::PROTECTED.0 | Self::INTERNAL.0);

    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    #[must_use]
    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub const fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Flag set without this modifier (for retain-style filters).
    #[must_use]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub const fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The modifier for a written attribute word, when known.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Some(match word {
            "public" => Self::PUBLIC,
            "private" => Self::PRIVATE,
            "protected" => Self::PROTECTED,
            "internal" => Self::INTERNAL,
            "static" => Self::STATIC,
            "final" => Self::FINAL,
            "override" => Self::OVERRIDE,
            "dynamic" => Self::DYNAMIC,
            "native" => Self::NATIVE,
            "get" => Self::GET,
            "set" => Self::SET,
            "prototype" => Self::PROTOTYPE,
            "static_protected" => Self::STATIC_PROTECTED,
            _ => return None,
        })
    }

    /// `true` for the nine keyword attributes the parser's
    /// `parse_attrs` accepts (`public`, `static`, …): anything else
    /// in an attribute list is a user-namespace qualifier. This is
    /// the historical `is_keyword_attr` set.
    #[must_use]
    pub fn is_core_keyword(word: Symbol) -> bool {
        matches!(
            word.as_str(),
            "public"
                | "private"
                | "protected"
                | "internal"
                | "static"
                | "final"
                | "override"
                | "dynamic"
                | "native"
        )
    }

    /// Written word for a single-bit modifier (`None` for empty or
    /// multi-bit values).
    #[must_use]
    pub const fn word(self) -> Option<&'static str> {
        if self.0 == Self::PUBLIC.0 {
            Some("public")
        } else if self.0 == Self::PRIVATE.0 {
            Some("private")
        } else if self.0 == Self::PROTECTED.0 {
            Some("protected")
        } else if self.0 == Self::INTERNAL.0 {
            Some("internal")
        } else if self.0 == Self::STATIC.0 {
            Some("static")
        } else if self.0 == Self::FINAL.0 {
            Some("final")
        } else if self.0 == Self::OVERRIDE.0 {
            Some("override")
        } else if self.0 == Self::DYNAMIC.0 {
            Some("dynamic")
        } else if self.0 == Self::NATIVE.0 {
            Some("native")
        } else if self.0 == Self::GET.0 {
            Some("get")
        } else if self.0 == Self::SET.0 {
            Some("set")
        } else if self.0 == Self::PROTOTYPE.0 {
            Some("prototype")
        } else if self.0 == Self::STATIC_PROTECTED.0 {
            Some("static_protected")
        } else {
            None
        }
    }
}

/// Attribute list (`public private static final override …`, plus
/// user namespace qualifiers like `ruffle` in `ruffle function f()`).
/// Mirrors `AttributeListNode`.
///
/// `words` is the faithful source-order record (every attribute
/// word as written, duplicates and unknown words included);
/// `modifiers`, `namespace`, and `other` are derived views rebuilt
/// by every constructor and mutator: known words set modifier bits,
/// the first unknown word is the namespace qualifier, and any
/// further unknown words stay in `other` in source order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attrs {
    pub modifiers: Modifiers,
    pub namespace: Option<Symbol>,
    pub other: Vec<Symbol>,
    pub words: Vec<Symbol>,
}

impl Attrs {
    /// Build from written attribute words in source order.
    #[must_use]
    pub fn from_words(words: impl IntoIterator<Item = Symbol>) -> Self {
        let mut attrs = Self {
            words: words.into_iter().collect(),
            ..Self::default()
        };
        attrs.rebuild();
        attrs
    }

    /// Build from written attribute words (synthesized lists).
    #[must_use]
    pub fn from_strs(words: &[&str]) -> Self {
        Self::from_words(words.iter().map(|w| Symbol::intern(w)))
    }

    fn rebuild(&mut self) {
        self.modifiers = Modifiers::default();
        self.namespace = None;
        self.other.clear();
        for word in &self.words {
            match Modifiers::from_word(word.as_str()) {
                Some(flag) => self.modifiers.insert(flag),
                None if self.namespace.is_none() => self.namespace = Some(*word),
                None => self.other.push(*word),
            }
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.words.len()
    }

    /// First attribute word in source order (for the reference's
    /// definition-keyword diagnostic).
    #[must_use]
    pub fn first_word(&self) -> Option<Symbol> {
        self.words.first().copied()
    }

    /// Every attribute word in source order.
    pub fn words(&self) -> impl Iterator<Item = Symbol> + '_ {
        self.words.iter().copied()
    }

    /// `true` when `word` appears anywhere in the list.
    #[must_use]
    pub fn has_word(&self, word: &str) -> bool {
        self.words.contains(&Symbol::intern(word))
    }

    /// `true` when any of `flag`s is set.
    #[must_use]
    pub fn has_modifier(&self, flag: Modifiers) -> bool {
        self.modifiers.intersects(flag)
    }

    pub fn push_word(&mut self, word: Symbol) {
        self.words.push(word);
        self.rebuild();
    }

    pub fn extend_words(&mut self, more: impl IntoIterator<Item = Symbol>) {
        self.words.extend(more);
        self.rebuild();
    }

    pub fn insert_word_first(&mut self, word: Symbol) {
        self.words.insert(0, word);
        self.rebuild();
    }

    pub fn retain_words(&mut self, keep: impl Fn(Symbol) -> bool) {
        self.words.retain(|w| keep(*w));
        self.rebuild();
    }

    /// Replace every occurrence of `from` with `to` (the Java
    /// `makeAttrListPrivate` public→private rewrite).
    pub fn replace_word(&mut self, from: &str, to: Symbol) {
        for word in &mut self.words {
            if word.as_str() == from {
                *word = to;
            }
        }
        self.rebuild();
    }

    /// Words joined with single spaces (the historical
    /// `attrs.join(" ")` rendering).
    #[must_use]
    pub fn word_text(&self) -> String {
        self.words
            .iter()
            .map(|w| w.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

impl std::ops::BitOr for Modifiers {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for Modifiers {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl std::fmt::Display for Attrs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.word_text())
    }
}
