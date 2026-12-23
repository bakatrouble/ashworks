//! `CommandLineConfigurator.parse` state machine for the
//! swcdepends schema (Start/Args/Exec modes, `+token` handling,
//! equals/append forms). The default var is the sentinel
//! `no-default-arg`: positional arguments are
//! `UnexpectedDefaults`, and `--` walks into the reference's
//! null-`ConfigurationInfo` NPE (surfaced as [`ParseError::Npe`]).

use std::collections::{HashMap, HashSet};

use super::{
    Buffer, ConfigError, SOURCE_COMMAND_LINE, VarInfo, incorrect_count, leaf_alias, unalias,
    unknown_variable, var_info,
};

/// Parse failure: a configuration exception, or the `--`
/// null-info NPE the reference dies with in `ARGS` mode
/// (`CommandLineConfigurator.java:219,238`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    Config(ConfigError),
    Npe,
}

impl From<ConfigError> for ParseError {
    fn from(e: ConfigError) -> Self {
        ParseError::Config(e)
    }
}

/// Exact `Throwable` text of the `--` NPE (`logError` in the
/// tool's Throwable catch).
pub const NPE_MESSAGE: &str = "Cannot invoke \"flex2.compiler.config.ConfigurationInfo.getArgCount()\" because \"info\" is null";

type ParseResult<T> = Result<T, ParseError>;

/// `CommandLineConfigurator.getAliases`: static buffer aliases
/// plus unique leaf aliases.
fn cli_aliases() -> HashMap<String, String> {
    let mut map: HashMap<String, String> = HashMap::new();
    for &(a, v) in super::STATIC_ALIASES {
        map.insert(a.to_string(), v.to_string());
    }
    for &(name, ..) in super::SCHEMA {
        if let Some(leaf) = leaf_alias(name)
            && !map.contains_key(leaf)
        {
            map.insert(leaf.to_string(), name.to_string());
        }
    }
    map
}

/// Parse state for the `CommandLineConfigurator` machine.
#[derive(PartialEq)]
enum Mode {
    Start,
    Args,
    Exec,
    Done,
}

struct ParseState<'a> {
    mode: Mode,
    i: usize,
    /// Canonical var name, or the `no-default-arg` sentinel.
    var: Option<String>,
    var_arg_count: i32,
    arg_list: Vec<String>,
    seen: HashSet<String>,
    append: bool,
    dash: bool,
    args: &'a [String],
    aliases: HashMap<String, String>,
}

impl Buffer {
    /// `CommandLineConfigurator.parse(buffer, "no-default-arg", args)`.
    pub fn parse_cli(&mut self, args: &[String]) -> ParseResult<()> {
        let mut st = ParseState {
            mode: Mode::Start,
            i: 0,
            var: None,
            var_arg_count: -2,
            arg_list: Vec::new(),
            seen: HashSet::new(),
            append: false,
            dash: true,
            args,
            aliases: cli_aliases(),
        };
        while st.mode != Mode::Done {
            match st.mode {
                Mode::Start => self.step_start(&mut st)?,
                Mode::Args => Self::consume_one_argument(&mut st)?,
                Mode::Exec => self.step_exec(&mut st)?,
                Mode::Done => {}
            }
        }
        Ok(())
    }

    fn step_start(&mut self, st: &mut ParseState<'_>) -> ParseResult<()> {
        let args = st.args;
        if st.i == args.len() {
            st.mode = Mode::Done;
            return Ok(());
        }
        st.mode = Mode::Args;
        st.var_arg_count = -2;
        let arg = &args[st.i];
        if arg == "--" {
            st.dash = false;
            st.var = Some("no-default-arg".to_string());
            st.i += 1;
        } else if st.dash && arg.starts_with('+') {
            self.token_arg(st)?;
            st.mode = Mode::Start;
        } else if st.dash && is_an_argument(arg) {
            self.option_arg(st)?;
        } else {
            // defaultvar is "no-default-arg": UnexpectedDefaults.
            return Err(
                ConfigError::no_source("no default arguments are expected".to_string()).into(),
            );
        }
        Ok(())
    }

    /// `+token=value` / `++token value` handling.
    fn token_arg(&mut self, st: &mut ParseState<'_>) -> ParseResult<()> {
        let args = st.args;
        let arg = &args[st.i];
        let c = if arg.len() > 1 && arg.as_bytes()[1] == b'+' {
            2
        } else {
            1
        };
        if let Some(eq) = arg.find('=') {
            let token = arg[c..eq].to_string();
            let value = arg[eq + 1..].to_string();
            self.set_token(&token, &value);
            st.i += 1;
            return Ok(());
        }
        let token = arg[c..].to_string();
        if st.i + 1 == args.len() {
            return Err(ConfigError::command_line(format!(
                "no value provided for token '{token}'"
            ))
            .into());
        }
        let value = args[st.i + 1].clone();
        self.set_token(&token, &value);
        st.i += 2;
        Ok(())
    }

    /// `-var`, `-var=value`, `-var+=value` (and `--` forms).
    fn option_arg(&mut self, st: &mut ParseState<'_>) -> ParseResult<()> {
        let args = st.args;
        let arg = &args[st.i];
        let c = if arg.len() > 1 && arg.as_bytes()[1] == b'-' {
            2
        } else {
            1
        };
        let plusequals = arg.find("+=");
        let equals = arg.find('=');
        let mut rest: Option<String> = None;
        let raw_var: String = if let Some(pe) = plusequals {
            rest = Some(arg[pe + 2..].to_string());
            st.append = true;
            arg[c..pe].to_string()
        } else if let Some(eq) = equals {
            rest = Some(arg[eq + 1..].to_string());
            arg[c..eq].to_string()
        } else {
            arg[c..].to_string()
        };
        st.i += 1;
        let resolved = st
            .aliases
            .get(&raw_var)
            .cloned()
            .unwrap_or_else(|| raw_var.clone());
        if var_info(unalias(&resolved)).is_none() {
            return Err(unknown_variable(&resolved, SOURCE_COMMAND_LINE, -1).into());
        }
        st.var = Some(resolved);
        if equals.is_some() {
            let rest = rest.unwrap_or_default();
            if rest.is_empty() {
                // `-var=` clears (also for `-var+=`: the append
                // flag stays set for the next EXEC, as in Java).
                self.clear_var(
                    st.var.as_deref().unwrap_or_default(),
                    SOURCE_COMMAND_LINE,
                    -1,
                )?;
                st.mode = Mode::Start;
            } else {
                let info = Self::state_info(st)?;
                st.arg_list.extend(java_split(&rest, info.is_path()));
                st.var_arg_count = info.arg_count;
                st.mode = Mode::Exec;
            }
        }
        Ok(())
    }

    fn state_info(st: &ParseState<'_>) -> ParseResult<VarInfo> {
        let name = st.var.as_deref().unwrap_or_default();
        match var_info(unalias(name)) {
            Some(info) => Ok(info),
            None => Err(ParseError::Npe),
        }
    }

    fn consume_one_argument(st: &mut ParseState<'_>) -> ParseResult<()> {
        // `isBoolean(buffer, var)` dereferences the info before
        // the EOF check: the no-default-arg sentinel NPEs here.
        let info = Self::state_info(st)?;
        if st.var_arg_count == -2 {
            if info.is_bool() {
                st.var_arg_count = 0;
                st.mode = Mode::Exec;
                return Ok(());
            }
            st.var_arg_count = info.arg_count;
        }
        if st.i == st.args.len() {
            st.mode = Mode::Exec;
            return Ok(());
        }
        if !info.is_greedy() && st.dash && is_an_argument(&st.args[st.i]) {
            if st.var_arg_count == -1 {
                st.mode = Mode::Exec;
                return Ok(());
            }
            return Err(incorrect_count(
                st.var_arg_count,
                st.arg_list.len(),
                info.name,
                SOURCE_COMMAND_LINE,
                -1,
            )
            .into());
        }
        st.arg_list.push(st.args[st.i].clone());
        st.i += 1;
        if st.arg_list.len() == usize::try_from(st.var_arg_count).unwrap_or(usize::MAX) {
            st.mode = Mode::Exec;
        }
        Ok(())
    }

    fn step_exec(&mut self, st: &mut ParseState<'_>) -> ParseResult<()> {
        let info = Self::state_info(st)?;
        if st.var_arg_count != -1
            && st.arg_list.len() != usize::try_from(st.var_arg_count).unwrap_or(0)
        {
            return Err(incorrect_count(
                st.var_arg_count,
                st.arg_list.len(),
                info.name,
                SOURCE_COMMAND_LINE,
                -1,
            )
            .into());
        }
        if st.var_arg_count == 0 {
            st.arg_list.push("true".to_string());
        }
        let taken = std::mem::take(&mut st.arg_list);
        self.set_var(info.name, taken, SOURCE_COMMAND_LINE, -1, None, st.append)?;
        st.append = false;
        st.seen.insert(info.name.to_string());
        st.mode = Mode::Start;
        Ok(())
    }
}

/// `-foo` is an argument; `-5`, `-` are not (first char after the
/// dash numeric per `Character.isDigit`).
#[expect(
    clippy::is_digit_ascii_radix,
    reason = "Java Character.isDigit is Unicode Nd, not ASCII-only"
)]
fn is_an_argument(arg: &str) -> bool {
    arg.starts_with('-')
        && arg.len() > 1
        && arg[1..].chars().next().is_some_and(|c| !c.is_digit(10))
}

/// Java `String.split` with limit 0: trailing empty segments are
/// discarded; path vars split on `,` and `:` (the Unix
/// `pathSeparatorChar`).
fn java_split(rest: &str, is_path: bool) -> Vec<String> {
    let mut parts: Vec<String> = if is_path {
        rest.split([',', ':']).map(ToString::to_string).collect()
    } else {
        rest.split(',').map(ToString::to_string).collect()
    };
    while parts.last().is_some_and(String::is_empty) {
        parts.pop();
    }
    parts
}
