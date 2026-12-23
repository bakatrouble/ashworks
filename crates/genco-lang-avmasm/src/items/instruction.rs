//! One instruction: mnemonic, structured operands, an
//! optional inline or standalone label, and an optional
//! trailing comment.
//!
//! The same item serves both VMs. AVM2 lines are
//! `constructprop QName(...), 0` (comma-joined operands,
//! `ofs…` label references, `;` comments); AVM1/2 actions
//! are `Push "a", register1, 20` / `DefineFunction2 "f", 0,
//! false {` (comma-joined push values, `loc…:` labels,
//! typed literals). Both join operands identically —
//! comma before each operand after the first, one space
//! before every operand — so one item covers both.
//!
//! Addresses and encoded bytes are not modeled: branch
//! targets are caller-supplied label references
//! ([`Operand::Label`]), and any address/bytes prefix is
//! the consuming utility's own composition around this
//! item.

use serde::Serialize;

use crate::FormatOptions;
use crate::items::{ItemFormat, LabelItem, quoted};
use core::cmp::Ordering;
use core::fmt::Write as _;
use core::hash::{Hash, Hasher};
use genco::fmt;

/// One instruction operand.
///
/// Pool lookups (multiname/namespace rendering, number
/// formatting for AVM2 pool values) stay with the caller —
/// the decompiler owns the constant pool; the language
/// owns text shapes and literal syntax. Literal shapes
/// follow the Flasm pcode lexer grammar, so rendered AVM1
/// lines re-parse: integral doubles print with `.0`
/// (`20` alone would re-lex as an integer), floats carry
/// the `f` suffix, registers/constants print
/// `register<N>`/`constant<N>`, and non-finite floats use
/// the lexer's `NaN`/`Infinity` spellings.
#[derive(Debug, Clone, Serialize)]
pub enum Operand {
    /// Already-rendered operand text (multiname, namespace,
    /// decimal text, a pre-rendered float4 tail, …).
    Raw(String),
    /// Raw pool/slot/local index, printed decimal.
    Index(u64),
    /// Integer literal (AVM1 push value), printed decimal.
    Integer(i64),
    /// Float literal (AVM1 push value), printed with the
    /// `f` suffix.
    Float(f32),
    /// Double literal (AVM1 push value); integral values
    /// print with a trailing `.0`.
    Double(f64),
    /// Boolean literal (`true`/`false`).
    Bool(bool),
    /// Null literal.
    Null,
    /// Undefined literal.
    Undefined,
    /// String literal, printed quoted with pcode escapes.
    Str(String),
    /// Register operand, printed `register<N>`.
    Register(u32),
    /// Constant-pool operand, printed `constant<N>`
    /// (the unresolved form; resolved values are usually
    /// passed as [`Operand::Str`]/[`Operand::Raw`]).
    Constant(u32),
    /// Branch/case target: a caller-supplied label name
    /// (`ofs015e`, `loc0345`), printed verbatim.
    Label(String),
    /// `lookupswitch` case list: label names printed
    /// `[label, label, …]` (the default-case target is a
    /// separate preceding [`Operand::Label`]).
    CaseLabels(Vec<String>),
    /// AVM2 float4 operand: four pre-rendered number texts
    /// printed space-separated.
    Float4([String; 4]),
}

impl Operand {
    /// Render this operand to its text form (no leading
    /// space, no separating comma).
    #[must_use]
    pub fn render(&self) -> String {
        let mut s = String::new();
        match self {
            Operand::Raw(text) | Operand::Label(text) => s.push_str(text),
            Operand::Index(index) => {
                let _ = write!(s, "{index}");
            }
            Operand::Integer(value) => {
                let _ = write!(s, "{value}");
            }
            Operand::Float(value) => s.push_str(&render_float(*value)),
            Operand::Double(value) => s.push_str(&render_double(*value)),
            Operand::Bool(value) => {
                let _ = write!(s, "{value}");
            }
            Operand::Null => s.push_str("null"),
            Operand::Undefined => s.push_str("undefined"),
            Operand::Str(value) => s.push_str(&quoted(value)),
            Operand::Register(number) => {
                let _ = write!(s, "register{number}");
            }
            Operand::Constant(index) => {
                let _ = write!(s, "constant{index}");
            }
            Operand::CaseLabels(labels) => {
                s.push('[');
                for (i, label) in labels.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(label);
                }
                s.push(']');
            }
            Operand::Float4(values) => {
                for (i, value) in values.iter().enumerate() {
                    if i > 0 {
                        s.push(' ');
                    }
                    s.push_str(value);
                }
            }
        }
        s
    }

    fn rank(&self) -> u8 {
        match self {
            Operand::Raw(_) => 0,
            Operand::Index(_) => 1,
            Operand::Integer(_) => 2,
            Operand::Float(_) => 3,
            Operand::Double(_) => 4,
            Operand::Bool(_) => 5,
            Operand::Null => 6,
            Operand::Undefined => 7,
            Operand::Str(_) => 8,
            Operand::Register(_) => 9,
            Operand::Constant(_) => 10,
            Operand::Label(_) => 11,
            Operand::CaseLabels(_) => 12,
            Operand::Float4(_) => 13,
        }
    }
}

/// Float literal text: Java-style non-finite spellings,
/// shortest decimal, `f` suffix (the lexer accepts an
/// integral float text like `0f` as a float token).
fn render_float(value: f32) -> String {
    if value.is_nan() {
        return "NaNf".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "Infinityf".to_owned()
        } else {
            "-Infinityf".to_owned()
        };
    }
    format!("{value}f")
}

/// Double literal text: Java-style non-finite spellings,
/// shortest decimal, with `.0` appended to integral text
/// so it re-lexes as a double rather than an integer.
fn render_double(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "Infinity".to_owned()
        } else {
            "-Infinity".to_owned()
        };
    }
    let text = format!("{value}");
    let integral = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit() || b == b'-');
    if integral { format!("{text}.0") } else { text }
}

// Manual Eq/Ord/Hash: float payloads have no Eq/Ord/Hash,
// so comparison and hashing go through the float bit
// patterns (a total, Eq-consistent order).
impl PartialEq for Operand {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Operand {}

impl PartialOrd for Operand {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Operand {
    fn cmp(&self, other: &Self) -> Ordering {
        match self.rank().cmp(&other.rank()) {
            Ordering::Equal => {}
            non_eq => return non_eq,
        }
        match (self, other) {
            (Operand::Raw(a), Operand::Raw(b))
            | (Operand::Str(a), Operand::Str(b))
            | (Operand::Label(a), Operand::Label(b)) => a.cmp(b),
            (Operand::Index(a), Operand::Index(b)) => a.cmp(b),
            (Operand::Register(a), Operand::Register(b))
            | (Operand::Constant(a), Operand::Constant(b)) => a.cmp(b),
            (Operand::Integer(a), Operand::Integer(b)) => a.cmp(b),
            (Operand::Float(a), Operand::Float(b)) => a.to_bits().cmp(&b.to_bits()),
            (Operand::Double(a), Operand::Double(b)) => a.to_bits().cmp(&b.to_bits()),
            (Operand::Bool(a), Operand::Bool(b)) => a.cmp(b),
            (Operand::Null, Operand::Null) | (Operand::Undefined, Operand::Undefined) => {
                Ordering::Equal
            }
            (Operand::CaseLabels(a), Operand::CaseLabels(b)) => a.cmp(b),
            (Operand::Float4(a), Operand::Float4(b)) => a.cmp(b),
            _ => Ordering::Equal,
        }
    }
}

impl Hash for Operand {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.rank().hash(state);
        match self {
            Operand::Raw(text) | Operand::Str(text) | Operand::Label(text) => text.hash(state),
            Operand::Index(index) => index.hash(state),
            Operand::Integer(value) => value.hash(state),
            Operand::Float(value) => value.to_bits().hash(state),
            Operand::Double(value) => value.to_bits().hash(state),
            Operand::Bool(value) => value.hash(state),
            Operand::Register(number) => number.hash(state),
            Operand::Constant(index) => index.hash(state),
            Operand::CaseLabels(labels) => labels.hash(state),
            Operand::Float4(values) => values.hash(state),
            Operand::Null | Operand::Undefined => {}
        }
    }
}

/// Structured instruction item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct InstructionItem {
    /// Inline label printed immediately before the mnemonic
    /// with no intervening space (AVM1 `loc0345:SetMember`
    /// form). `None` for ordinary lines; AVM2 labels
    /// usually stand on their own line as
    /// [`crate::Line::Label`].
    pub label: Option<LabelItem>,
    /// Mnemonic (`getlocal0`, `pushbyte`, `Push`,
    /// `DefineFunction2`, …).
    pub name: String,
    /// Operands, joined after the mnemonic.
    pub operands: Vec<Operand>,
    /// Trailing comment text (without the `;`), printed
    /// after one space and a `;`. Include any leading
    /// space the comment should carry (`" ignored"` prints
    /// `; ignored`).
    pub comment: Option<String>,
}

impl InstructionItem {
    /// Construct an instruction with no label or comment.
    #[must_use]
    pub fn new(name: &str, operands: Vec<Operand>) -> Self {
        Self {
            label: None,
            name: name.to_owned(),
            operands,
            comment: None,
        }
    }

    /// Attach an inline label; builder style.
    #[must_use]
    pub fn with_label(mut self, label: LabelItem) -> Self {
        self.label = Some(label);
        self
    }

    /// Attach a trailing comment; builder style.
    #[must_use]
    pub fn with_comment(mut self, comment: &str) -> Self {
        self.comment = Some(comment.to_owned());
        self
    }

    /// Wrap in a token stream.
    #[must_use]
    pub fn tokens(self) -> crate::Tokens {
        let mut result = crate::Tokens::new();
        result.append(self);
        result
    }

    /// Rendered line text: optional inline label, mnemonic,
    /// operands, optional `;comment`.
    #[must_use]
    pub fn render(&self) -> String {
        let mut s = String::new();
        if let Some(label) = &self.label {
            s.push_str(label.render());
        }
        s.push_str(&self.name);
        for (i, operand) in self.operands.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push(' ');
            s.push_str(&operand.render());
        }
        if let Some(comment) = &self.comment {
            s.push_str(" ;");
            s.push_str(comment);
        }
        s
    }
}

impl ItemFormat for InstructionItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        _config: &FormatOptions,
        _format: &(),
    ) -> fmt::Result {
        out.write_str(&self.render())
    }
}
