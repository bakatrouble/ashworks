//! Genco-based ASM/PCode listing construction.
//!
//! [`Tokens`] and the standard Genco quoting macros can
//! express listing lines beyond the dedicated item helpers
//! in `items`. Mnemonics, label names and operand fragments
//! are caller-provided text, not validated identifiers.
//!
//! The crate models the assembly language itself —
//! mnemonics, operands, labels, comments, blocks and
//! directives for both AVM2 (ABC) listings and AVM1/2
//! (Flasm pcode) listings. Addresses, encoded bytes, hex
//! dumps and statistics columns are not modeled: a listing
//! utility composes its own prefixes and suffixes around
//! these items.
//!
//! ```
//! use genco_lang_avmasm::{
//!     FormatOptions, InstructionItem, LabelItem, Line, ListingItem, Operand, TryItem,
//! };
//!
//! let listing = ListingItem::new(vec![
//!     Line::Label(LabelItem::new("ofs0145:")),
//!     Line::Instruction(InstructionItem::new("getlocal0", vec![])),
//!     Line::Instruction(InstructionItem::new(
//!         "jump",
//!         vec![Operand::Label("ofs015e".to_owned())],
//!     )),
//!     Line::Try(TryItem::new("ofs0145", "ofs014a", "ofs014e", "null", "null")),
//! ]);
//! let mut tokens = genco_lang_avmasm::Tokens::new();
//! tokens.append(listing);
//! let source = FormatOptions::default().format_file(&tokens)?;
//! assert!(source.contains("jump ofs015e"));
//! assert!(source.contains("try from ofs0145 to ofs014a target ofs014e"));
//! # Ok::<(), genco::fmt::Error>(())
//! ```
//!
//! AVM1 actions use the same instruction item with typed
//! literal operands:
//!
//! ```
//! use genco_lang_avmasm::{ConstantPoolItem, FormatOptions, InstructionItem, Operand};
//!
//! let mut tokens = genco_lang_avmasm::Tokens::new();
//! tokens.append(ConstantPoolItem::new(vec!["Math".to_owned()]));
//! tokens.push();
//! tokens.append(InstructionItem::new(
//!     "Push",
//!     vec![Operand::Str("difex".to_owned()), Operand::Register(2)],
//! ));
//! tokens.push();
//! let source = FormatOptions::default().format_file(&tokens)?;
//! assert_eq!(source, "ConstantPool \"Math\"\nPush \"difex\", register2\n");
//! # Ok::<(), genco::fmt::Error>(())
//! ```

use core::fmt::Write as _;
use genco::fmt;

mod items;
use items::ItemFormat;
mod options;

pub use items::*;
pub use options::*;

/// Short alias for the language configuration passed to Genco.
pub type Config = FormatOptions;

/// Genco token stream formatted as ASM/PCode.
pub type Tokens = genco::Tokens<Avmasm>;

genco::impl_lang! {
    /// ASM/PCode listing formatting specialization.
    pub Avmasm {
    type Config = FormatOptions;
    type Format = ();
    type Item = Any;

    fn write_quoted(out: &mut fmt::Formatter<'_>, input: &str) -> fmt::Result {
        // PCode escapes: backslash forms for the usual
        // controls, \" and \', and \xHH for other C0
        // controls. This is also the shape the Flasm pcode
        // lexer accepts inside string literals, so quoted
        // operands and quote! interpolation agree.
        let mut buf = String::with_capacity(input.len());
        items::escape_pcode_into(&mut buf, input);
        out.write_str(&buf)
    }
    }

    InstructionItem(InstructionItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ListingItem(ListingItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    BlockItem(BlockItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    MethodListingItem(MethodListingItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    LabelItem(LabelItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    CommentItem(CommentItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    KeywordLine(KeywordLine) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    TryItem(TryItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    ConstantPoolItem(ConstantPoolItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    MethodHeaderItem(MethodHeaderItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    BodyHeaderItem(BodyHeaderItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    TraitHeaderItem(TraitHeaderItem) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
}
