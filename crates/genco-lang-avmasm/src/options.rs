//! Formatting options for ASM/PCode listings.

use genco::fmt;

/// Formatting options passed as Genco's language `Config`.
///
/// The crate models only the assembly language itself
/// (mnemonics, operands, labels, comments, blocks,
/// directives, quoting). Addresses, encoded bytes, hex
/// dumps and statistics columns are the consuming
/// utility's concern: it composes its own prefixes and
/// suffixes around these items. The only layout knobs here
/// are the usual genco indentation width and final newline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatOptions {
    /// Spaces per indentation level for the token stream's
    /// genco indent/push tokens (default 4, the genco
    /// language default).
    pub indent_size: usize,
    /// End file output with a trailing newline (default
    /// true). Genco's stock `to_file_string` always emits a
    /// trailing newline; use [`FormatOptions::format_file`]
    /// to honor this option.
    pub insert_final_new_line: bool,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            indent_size: 4,
            insert_final_new_line: true,
        }
    }
}

impl FormatOptions {
    /// Genco formatter configuration for ASM output.
    #[must_use]
    pub fn genco_fmt_config(&self) -> fmt::Config {
        fmt::Config::from_lang::<crate::Avmasm>()
            .with_indentation(fmt::Indentation::Space(self.indent_size))
    }

    /// Format tokens with these options, without a trailing
    /// line.
    ///
    /// # Errors
    ///
    /// Propagates genco formatting errors.
    pub fn format(&self, tokens: &crate::Tokens) -> fmt::Result<String> {
        let fmt = self.genco_fmt_config();
        let mut writer = fmt::FmtWriter::new(String::new());
        {
            let mut formatter = writer.as_formatter(&fmt);
            tokens.format(&mut formatter, self, &())?;
        }
        Ok(writer.into_inner())
    }

    /// Format tokens as a file, honoring
    /// `insert_final_new_line`.
    ///
    /// # Errors
    ///
    /// Propagates genco formatting errors.
    pub fn format_file(&self, tokens: &crate::Tokens) -> fmt::Result<String> {
        let mut output = self.format(tokens)?;
        if self.insert_final_new_line && !output.is_empty() && !output.ends_with('\n') {
            output.push('\n');
        }
        Ok(output)
    }
}
