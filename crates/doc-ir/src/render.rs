//! Width-aware renderer for [`Doc`](crate::Doc).
//!
//! The walk is an explicit stack machine: each command carries the
//! indent level and the flat/broken mode inherited from its enclosing
//! group. A group's mode is decided by measuring its flat width
//! together with the following commands up to the next forced break
//! (a hardline, or a line/softline already decided broken); if that
//! fits the remaining width the group is flat, else broken.
//! [`Fill`](crate::Doc::Fill) parts run the same measurement per
//! part, so one long part breaks alone at its separator.
//!
//! Indentation is emitted lazily: a break records a pending indent
//! that materializes only before the next text, so blank lines
//! carry no trailing whitespace and a trailing break leaves no
//! trailing indent. Text is emitted verbatim; after a text holding
//! line breaks the column is the width past its last break.

use crate::Doc;

/// Knobs for [`render`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderOptions {
    /// Nominal width of one indent level (columns), also the
    /// per-level width a tab counts for fitting. Zero behaves as 1.
    pub indent_width: usize,
    /// Indent with tabs instead of `indent_width` spaces per level.
    pub use_tabs: bool,
    /// Maximum line width in columns before a group breaks.
    /// `usize::MAX` disables breaking (everything flat).
    pub max_width: usize,
    /// Line terminator text (`"\n"` by default).
    pub newline: String,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            indent_width: 4,
            use_tabs: false,
            max_width: 80,
            newline: "\n".to_string(),
        }
    }
}

impl RenderOptions {
    fn level_width(&self) -> usize {
        self.indent_width.max(1)
    }

    fn indent_text(&self, level: usize) -> String {
        if self.use_tabs {
            "\t".repeat(level)
        } else {
            " ".repeat(level * self.level_width())
        }
    }

    fn indent_columns(&self, level: usize) -> usize {
        level * self.level_width()
    }
}

/// Render `doc` under `options`. Deterministic: the same document
/// and options always yield the same text.
#[must_use]
pub fn render(doc: &Doc, options: &RenderOptions) -> String {
    Renderer::new(options).run(doc)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Flat,
    Broken,
}

enum Kind<'doc> {
    Doc(&'doc Doc),
    FillPart(&'doc Doc),
    FillSep(&'doc Doc),
}

struct Cmd<'doc> {
    indent: usize,
    mode: Mode,
    kind: Kind<'doc>,
}

impl<'doc> Cmd<'doc> {
    fn doc(indent: usize, mode: Mode, doc: &'doc Doc) -> Self {
        Self {
            indent,
            mode,
            kind: Kind::Doc(doc),
        }
    }

    /// The probe (mode, doc) pair this command flattens to.
    fn probe(&self) -> (Mode, &'doc Doc) {
        match self.kind {
            Kind::Doc(doc) | Kind::FillPart(doc) => (Mode::Flat, doc),
            Kind::FillSep(doc) => (self.mode, doc),
        }
    }
}

struct Renderer<'opts> {
    options: &'opts RenderOptions,
    out: String,
    column: usize,
    pending_indent: Option<usize>,
}

impl<'opts> Renderer<'opts> {
    fn new(options: &'opts RenderOptions) -> Self {
        Self {
            options,
            out: String::new(),
            column: 0,
            pending_indent: None,
        }
    }

    fn current_column(&self) -> usize {
        self.pending_indent
            .map_or(self.column, |level| self.options.indent_columns(level))
    }

    fn remaining(&self) -> usize {
        self.options.max_width.saturating_sub(self.current_column())
    }

    fn emit_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Some(level) = self.pending_indent.take() {
            let indent = self.options.indent_text(level);
            // A tab indent counts its nominal column width, matching
            // the fitting measurement while the indent was pending.
            self.column = self.options.indent_columns(level);
            self.out.push_str(&indent);
        }
        self.out.push_str(text);
        let tail = text.rfind(['\n', '\r']).map_or(text, |at| {
            &text[at + text[at..].chars().next().map_or(1, char::len_utf8)..]
        });
        if tail.len() == text.len() {
            self.column += text.chars().count();
        } else {
            self.column = tail.chars().count();
        }
    }

    fn emit_break(&mut self, indent: usize) {
        self.out.push_str(&self.options.newline);
        self.column = 0;
        self.pending_indent = Some(indent);
    }

    /// Would the flat form of `first`, followed by the commands
    /// below on the stack, fit `remaining` columns before the next
    /// forced break?
    fn fits(&self, first: (Mode, &Doc), below: &[Cmd<'_>]) -> bool {
        let mut remaining = self.remaining();
        // Pop order must be `first`, then the stack below from its
        // top down: push the below commands bottom-up, `first` last.
        let mut work: Vec<(Mode, &Doc)> = Vec::new();
        for cmd in below {
            work.push(cmd.probe());
        }
        work.push(first);
        while let Some((mode, doc)) = work.pop() {
            match doc {
                Doc::Empty => {}
                Doc::Text(text) => {
                    for ch in text.chars() {
                        if ch == '\n' || ch == '\r' {
                            return true;
                        }
                        if remaining == 0 {
                            return false;
                        }
                        remaining -= 1;
                    }
                }
                Doc::Concat(docs) => {
                    for child in docs.iter().rev() {
                        work.push((mode, child));
                    }
                }
                Doc::Indent(inner) => work.push((mode, inner)),
                Doc::Group(inner) => work.push((Mode::Flat, inner)),
                Doc::Fill { separator, parts } => {
                    for (index, part) in parts.iter().enumerate().rev() {
                        work.push((Mode::Flat, part));
                        if index > 0 {
                            work.push((Mode::Flat, separator));
                        }
                    }
                }
                Doc::FlatAlt { flat, broken } => {
                    work.push((mode, if mode == Mode::Flat { flat } else { broken }));
                }
                Doc::Line => match mode {
                    Mode::Flat => {
                        if remaining == 0 {
                            return false;
                        }
                        remaining -= 1;
                    }
                    Mode::Broken => return true,
                },
                Doc::SoftLine => {
                    if mode == Mode::Broken {
                        return true;
                    }
                }
                Doc::HardLine => return true,
            }
        }
        true
    }

    fn run(&mut self, root: &Doc) -> String {
        let mut stack: Vec<Cmd<'_>> = vec![Cmd::doc(0, Mode::Broken, root)];
        while let Some(cmd) = stack.pop() {
            match cmd.kind {
                Kind::FillSep(doc) => {
                    stack.push(Cmd::doc(cmd.indent, cmd.mode, doc));
                }
                Kind::FillPart(doc) => {
                    let flat = self.fits((Mode::Flat, doc), &stack);
                    let mode = if flat { Mode::Flat } else { Mode::Broken };
                    if let Some(next) = stack.last_mut()
                        && matches!(next.kind, Kind::FillSep(_))
                    {
                        next.mode = mode;
                    }
                    stack.push(Cmd::doc(cmd.indent, mode, doc));
                }
                Kind::Doc(doc) => match doc {
                    Doc::Empty => {}
                    Doc::Text(text) => self.emit_text(text),
                    Doc::Concat(docs) => {
                        for child in docs.iter().rev() {
                            stack.push(Cmd::doc(cmd.indent, cmd.mode, child));
                        }
                    }
                    Doc::Indent(inner) => {
                        stack.push(Cmd::doc(cmd.indent + 1, cmd.mode, inner));
                    }
                    Doc::Group(inner) => {
                        let flat = self.fits((Mode::Flat, inner), &stack);
                        let mode = if flat { Mode::Flat } else { Mode::Broken };
                        stack.push(Cmd::doc(cmd.indent, mode, inner));
                    }
                    Doc::Fill { separator, parts } => {
                        for (index, part) in parts.iter().enumerate().rev() {
                            stack.push(Cmd {
                                indent: cmd.indent,
                                mode: Mode::Flat,
                                kind: Kind::FillPart(part),
                            });
                            if index > 0 {
                                stack.push(Cmd {
                                    indent: cmd.indent,
                                    mode: Mode::Flat,
                                    kind: Kind::FillSep(separator),
                                });
                            }
                        }
                    }
                    Doc::FlatAlt { flat, broken } => {
                        let branch = if cmd.mode == Mode::Flat { flat } else { broken };
                        stack.push(Cmd::doc(cmd.indent, cmd.mode, branch));
                    }
                    Doc::Line => match cmd.mode {
                        Mode::Flat => self.emit_text(" "),
                        Mode::Broken => self.emit_break(cmd.indent),
                    },
                    Doc::SoftLine => {
                        if cmd.mode == Mode::Broken {
                            self.emit_break(cmd.indent);
                        }
                    }
                    Doc::HardLine => self.emit_break(cmd.indent),
                },
            }
        }
        std::mem::take(&mut self.out)
    }
}
