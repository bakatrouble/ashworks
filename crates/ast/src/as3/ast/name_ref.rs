//! Written qualified-name paths ([`QNameRef`]):
//! the identifier path exactly as written in type position.

use ash_ids::Symbol;

/// One step of a written qualified name path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum NameSegment {
    /// `.name` segment (or the leading name).
    Segment(Symbol),
    /// `::name` step.
    Qualified(Symbol),
    /// `::*` step.
    QualifiedStar,
    /// `::[]` step.
    QualifiedBracket,
}

/// A written (possibly unresolved, possibly relative) identifier
/// path: dotted segments and `::` steps in source order.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct QNameRef {
    pub parts: Vec<NameSegment>,
}

impl QNameRef {
    #[must_use]
    pub fn single(name: Symbol) -> Self {
        Self {
            parts: vec![NameSegment::Segment(name)],
        }
    }

    /// All-dotted path from segments.
    #[must_use]
    pub fn from_segments(segments: Vec<Symbol>) -> Self {
        Self {
            parts: segments.into_iter().map(NameSegment::Segment).collect(),
        }
    }

    /// Dotted-text path (`a.b.C` → segments `a`, `b`, `C`; `::` stays
    /// inside a segment's text). Boundary constructor for synthesized
    /// written names.
    #[must_use]
    pub fn from_dotted(text: &str) -> Self {
        Self::from_segments(text.split('.').map(Symbol::intern).collect())
    }

    /// Named steps in order (dotted segments and `::` names).
    pub fn segments(&self) -> impl Iterator<Item = Symbol> + '_ {
        self.parts.iter().filter_map(|part| match part {
            NameSegment::Segment(s) | NameSegment::Qualified(s) => Some(*s),
            NameSegment::QualifiedStar | NameSegment::QualifiedBracket => None,
        })
    }

    /// Number of named steps.
    #[must_use]
    pub fn segment_count(&self) -> usize {
        self.segments().count()
    }

    /// Last named step (`C` in `a.b.C` / `ns::C`).
    #[must_use]
    pub fn last(&self) -> Option<Symbol> {
        self.segments().last()
    }

    /// `true` for a single dotted segment (`Foo`).
    #[must_use]
    pub fn is_simple(&self) -> bool {
        matches!(self.parts.as_slice(), [NameSegment::Segment(_)])
    }

    /// `true` when any step is namespace-qualified (`::`).
    #[must_use]
    pub fn has_qualified(&self) -> bool {
        self.parts
            .iter()
            .any(|p| !matches!(p, NameSegment::Segment(_)))
    }

    /// Dotted rendering of the named steps (`a.b::C` → `a.b.C`).
    #[must_use]
    pub fn dotted(&self) -> String {
        self.segments()
            .map(|s| s.as_str().to_string())
            .collect::<Vec<_>>()
            .join(".")
    }
}

impl std::fmt::Display for QNameRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, part) in self.parts.iter().enumerate() {
            match part {
                NameSegment::Segment(s) => {
                    if i > 0 {
                        f.write_str(".")?;
                    }
                    f.write_str(s.as_str())?;
                }
                NameSegment::Qualified(s) => {
                    if i > 0 {
                        f.write_str("::")?;
                    }
                    f.write_str(s.as_str())?;
                }
                NameSegment::QualifiedStar => {
                    if i > 0 {
                        f.write_str("::")?;
                    }
                    f.write_str("*")?;
                }
                NameSegment::QualifiedBracket => {
                    if i > 0 {
                        f.write_str("::")?;
                    }
                    f.write_str("[]")?;
                }
            }
        }
        Ok(())
    }
}

/// Split a printed apply form at its first top-level `.<`:
/// `(head, args_text)` with `head` before `.<` and `args_text`
/// between that `<` and the matching final `>`.
pub(super) fn split_apply(text: &str) -> Option<(&str, &str)> {
    let start = text.find(".<")?;
    let rest = &text[start + 2..];
    let inner = rest.strip_suffix('>')?;
    Some((&text[..start], inner))
}

pub(super) trait TopLevelCommas {
    fn split_top_level_commas(&self) -> Vec<&str>;
}

impl TopLevelCommas for str {
    fn split_top_level_commas(&self) -> Vec<&str> {
        let mut parts = Vec::new();
        let mut depth = 0_i32;
        let mut start = 0_usize;
        for (i, ch) in self.char_indices() {
            match ch {
                '<' => depth += 1,
                '>' => depth -= 1,
                ',' if depth == 0 => {
                    parts.push(&self[start..i]);
                    start = i + 1;
                }
                _ => {}
            }
        }
        parts.push(&self[start..]);
        parts
    }
}

/// Parse a printed dotted/qualified path into parts
/// (`a.b::C.d` → Segment(a), Segment(b), Qualified(C), Segment(d)).
pub(super) fn parse_qname_ref(text: &str) -> QNameRef {
    let mut parts = Vec::new();
    for (group, chunk) in text.split("::").enumerate() {
        for (i, seg) in chunk.split('.').enumerate() {
            if seg.is_empty() {
                continue;
            }
            let part = if group == 0 {
                NameSegment::Segment(Symbol::intern(seg))
            } else if i == 0 {
                match seg {
                    "*" => NameSegment::QualifiedStar,
                    "[]" => NameSegment::QualifiedBracket,
                    _ => NameSegment::Qualified(Symbol::intern(seg)),
                }
            } else {
                NameSegment::Segment(Symbol::intern(seg))
            };
            parts.push(part);
        }
    }
    if parts.is_empty() {
        parts.push(NameSegment::Segment(Symbol::intern(text)));
    }
    QNameRef { parts }
}
