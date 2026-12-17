//! Argument parsing for the `fontswf` command surface (see
//! `docs/workflow/fontswf.md` §2 for the reference options table).
//!
//! Hand-rolled (the proprietary tool is a simple getopt-style
//! parser, not a `CommandLineConfigurator` tool): single-dash
//! long names (`-bold`, `-output`) with `--` spellings accepted,
//! `=` values, and an optional boolean for `-aaa`.

/// Which font tag to generate (`-3` vs `-4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontMode {
    /// `-3`: `DefineFont3` glyph outlines.
    DefineFont3,
    /// `-4` (the reference default): `DefineFont4` CFF passthrough.
    /// `explicit` distinguishes a user-passed `-4` from the default
    /// (the `fontswf-cff-synthesis` gate treats them differently).
    DefineFont4 { explicit: bool },
}

impl Default for FontMode {
    fn default() -> Self {
        Self::DefineFont4 { explicit: false }
    }
}

/// Parsed command line.
#[derive(Debug, Default)]
pub struct Args {
    /// Positional font input path.
    pub input: Option<String>,
    /// `-a`/`-alias` font alias override.
    pub alias: Option<String>,
    /// `-o`/`-output` SWF output path.
    pub output: Option<String>,
    /// `-u`/`-unicode-range` spec (`"*"`/absent = full face).
    pub unicode_range: Option<String>,
    /// `-3`/`-4` mode.
    pub mode: FontMode,
    /// `-b`/`-bold` presence + value.
    pub bold: Option<bool>,
    /// `-i`/`-italic` presence + value.
    pub italic: Option<bool>,
    /// `-aaa`/`-advanced-anti-aliasing` validated value.
    pub advanced_anti_aliasing: Option<bool>,
    /// `-help`/`-h`/`--help`.
    pub help: bool,
}

fn parse_bool(option: &str, value: &str) -> Result<bool, String> {
    if value.eq_ignore_ascii_case("true") {
        Ok(true)
    } else if value.eq_ignore_ascii_case("false") {
        Ok(false)
    } else {
        Err(format!("invalid boolean value '{value}' for {option}"))
    }
}

/// Parse `args` (without argv[0]). Error strings are CLI-facing
/// (`Error: <msg>` at the `run` layer).
pub fn parse(args: &[String]) -> Result<Args, String> {
    let mut out = Args::default();
    let mut positionals: Vec<String> = Vec::new();
    let mut iter = args.iter().peekable();
    let mut terminated = false;
    while let Some(arg) = iter.next() {
        if terminated {
            positionals.push(arg.clone());
            continue;
        }
        if arg == "--" {
            terminated = true;
            continue;
        }
        let Some(rest) = arg.strip_prefix('-') else {
            positionals.push(arg.clone());
            continue;
        };
        if rest.is_empty() {
            positionals.push(arg.clone());
            continue;
        }
        let rest = rest.strip_prefix('-').unwrap_or(rest);
        let (name, inline) = match rest.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (rest, None),
        };
        // Value-taking option: inline `=value` or the next argument.
        let take_value = |iter: &mut std::iter::Peekable<std::slice::Iter<'_, String>>|
         -> Result<String, String> {
            match inline.clone() {
                Some(value) => Ok(value),
                None => iter
                    .next()
                    .cloned()
                    .ok_or_else(|| format!("missing value for -{name}")),
            }
        };
        match name {
            "3" => out.mode = FontMode::DefineFont3,
            "4" => out.mode = FontMode::DefineFont4 { explicit: true },
            "a" | "alias" => out.alias = Some(take_value(&mut iter)?),
            "o" | "output" => out.output = Some(take_value(&mut iter)?),
            "u" | "unicode-range" => out.unicode_range = Some(take_value(&mut iter)?),
            "b" | "bold" => {
                out.bold = Some(match inline {
                    Some(value) => parse_bool("-bold", &value)?,
                    None => true,
                });
            }
            "i" | "italic" => {
                out.italic = Some(match inline {
                    Some(value) => parse_bool("-italic", &value)?,
                    None => true,
                });
            }
            "aaa" | "advanced-anti-aliasing" => {
                out.advanced_anti_aliasing = Some(match inline {
                    Some(value) => parse_bool("-aaa", &value)?,
                    None => match iter.peek().map(|next| next.as_str()) {
                        Some(next)
                            if next.eq_ignore_ascii_case("true")
                                || next.eq_ignore_ascii_case("false") =>
                        {
                            let value = iter.next().cloned().unwrap_or_default();
                            parse_bool("-aaa", &value)?
                        }
                        _ => true,
                    },
                });
            }
            "help" | "h" => out.help = true,
            other => return Err(format!("unknown option: -{other}")),
        }
    }
    match positionals.len() {
        0 => {}
        1 => out.input = Some(positionals.pop().unwrap_or_default()),
        _ => return Err("multiple font input paths".to_string()),
    }
    Ok(out)
}
