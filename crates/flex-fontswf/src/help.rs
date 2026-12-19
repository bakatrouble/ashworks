//! Banner + usage text. Option lines mirror the reference tool's
//! help (see `docs/workflow/fontswf.md` §2); the banner identifies
//! this open replacement instead of reproducing the proprietary
//! Adobe version/copyright lines. The usage body is rendered
//! from the option table below by the kit's row renderer
//! (FLEX-302) — output is byte-identical to the former
//! hand-written text block.

use flex_cli_kit::help::{OptionRow, render_option_rows};

/// First line printed by every invocation mode.
pub const BANNER: &str = "fontswf (open replacement for the Adobe Font SWF Conversion Utility)\n";

/// Option rows of the usage block (spellings, metavar, help).
/// The description column sits at spec width 29 (the
/// `-aaa` row overflows it and gets exactly one space, as in
/// the reference).
pub const OPTION_ROWS: &[OptionRow] = &[
    OptionRow {
        spec: "-a, -alias",
        metavar: Some("<name>"),
        help: "set the font alias (defaults to font family name)",
    },
    OptionRow {
        spec: "-b, -bold",
        metavar: None,
        help: "treat the font as bold",
    },
    OptionRow {
        spec: "-i, -italic",
        metavar: None,
        help: "treat the font as italic",
    },
    OptionRow {
        spec: "-o, -output",
        metavar: Some("<file path>"),
        help: "specify the SWF output file path",
    },
    OptionRow {
        spec: "-u, -unicode-range",
        metavar: Some("<range>"),
        help: "set a unicode character range (default is '*' which includes all characters)",
    },
    OptionRow {
        spec: "-3",
        metavar: None,
        help: "generate DefineFont3 SWF tag",
    },
    OptionRow {
        spec: "-4",
        metavar: None,
        help: "generate DefineFont4 SWF tag (default)",
    },
    OptionRow {
        spec: "-aaa, -advanced-anti-aliasing",
        metavar: Some("[true|false]"),
        help: "toggle advanced anti-aliasing for DefineFont3 fonts (default is true)",
    },
];

/// Usage block printed for `-help` and for a missing input path.
/// The `Example:` line is the reference tool's own example.
#[must_use]
pub fn usage() -> String {
    format!(
        "Usage: fontswf [options] <Font File>\noptions:\n{}\nExample:\n  fontswf -4 -u U+0020-007F -bold -o C:/temp/myboldfont.swf C:/assets/fonts/myboldfont.ttf\n",
        render_option_rows(OPTION_ROWS, 29)
    )
}
