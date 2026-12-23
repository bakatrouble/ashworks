//! `CommandLineConfigurator.parse` state machine for the
//! digest schema (Start/Args/Exec modes, `+token` handling,
//! equals/append forms, interspersed-default detection).

use std::collections::HashSet;

use super::{
    Buffer, ConfigError, DEFAULT_VAR, RSL_FILE, SOURCE_COMMAND_LINE, VarInfo, incorrect_count,
    unalias, unknown_variable, var_info,
};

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
    var: Option<&'static VarInfo>,
    var_arg_count: i32,
    arg_list: Vec<String>,
    seen: HashSet<&'static str>,
    append: bool,
    dash: bool,
    args: &'a [String],
}

impl Buffer {
    /// `CommandLineConfigurator.parse` state machine.
    pub fn parse(&mut self, args: &[String]) -> Result<(), ConfigError> {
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

    fn step_start(&mut self, st: &mut ParseState<'_>) -> Result<(), ConfigError> {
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
            st.var = Some(&RSL_FILE);
            st.i += 1;
        } else if st.dash && arg.starts_with('+') {
            self.token_arg(st)?;
            st.mode = Mode::Start;
        } else if st.dash && is_an_argument(arg) {
            self.option_arg(st)?;
        } else {
            st.var = Some(&RSL_FILE);
        }
        Ok(())
    }

    /// `+token=value` / `++token value` handling.
    fn token_arg(&mut self, st: &mut ParseState<'_>) -> Result<(), ConfigError> {
        let args = st.args;
        let arg = &args[st.i];
        let c = if arg.len() > 1 && arg.as_bytes()[1] == b'+' {
            2
        } else {
            1
        };
        if let Some(eq) = arg.find('=') {
            let token = arg[c..eq].to_string();
            self.tokens.insert(token, arg[eq + 1..].to_string());
            st.i += 1;
            return Ok(());
        }
        let token = arg[c..].to_string();
        if st.i + 1 == args.len() {
            return Err(ConfigError::new(
                SOURCE_COMMAND_LINE,
                format!("no value provided for token '{token}'"),
            ));
        }
        self.tokens.insert(token, args[st.i + 1].clone());
        st.i += 2;
        Ok(())
    }

    /// `-var`, `-var=value`, `-var+=value` (and `--` forms).
    fn option_arg(&mut self, st: &mut ParseState<'_>) -> Result<(), ConfigError> {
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
        let resolved = unalias(&raw_var);
        let Some(info) = var_info(resolved) else {
            return Err(unknown_variable(resolved, SOURCE_COMMAND_LINE));
        };
        st.var = Some(info);
        if equals.is_some() {
            let rest = rest.unwrap_or_default();
            if rest.is_empty() {
                self.clear_var(info.name, SOURCE_COMMAND_LINE)?;
                st.mode = Mode::Start;
            } else {
                st.arg_list.extend(java_split(&rest, info.is_path));
                st.var_arg_count = info.arg_count;
                st.mode = Mode::Exec;
            }
        }
        Ok(())
    }

    fn state_info(st: &ParseState<'_>) -> Result<&'static VarInfo, ConfigError> {
        var_info(st.var.map_or("", |v| v.name))
            .ok_or_else(|| unknown_variable(st.var.map_or("", |v| v.name), SOURCE_COMMAND_LINE))
    }

    fn consume_one_argument(st: &mut ParseState<'_>) -> Result<(), ConfigError> {
        let info = Self::state_info(st)?;
        if st.var_arg_count == -2 {
            if info.is_bool {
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
        if !info.is_greedy && st.dash && is_an_argument(&st.args[st.i]) {
            if st.var_arg_count == -1 {
                st.mode = Mode::Exec;
                return Ok(());
            }
            return Err(incorrect_count(
                st.var_arg_count,
                st.arg_list.len(),
                info.name,
                SOURCE_COMMAND_LINE,
            ));
        }
        // The AmbiguousParse guard needs a non-greedy unlimited
        // var; the digest schema has none (help is greedy).
        st.arg_list.push(st.args[st.i].clone());
        st.i += 1;
        if st.arg_list.len() == usize::try_from(st.var_arg_count).unwrap_or(usize::MAX) {
            st.mode = Mode::Exec;
        }
        Ok(())
    }

    fn step_exec(&mut self, st: &mut ParseState<'_>) -> Result<(), ConfigError> {
        let info = Self::state_info(st)?;
        if st.var_arg_count != -1
            && st.arg_list.len() != usize::try_from(st.var_arg_count).unwrap_or(0)
        {
            return Err(incorrect_count(
                st.var_arg_count,
                st.arg_list.len(),
                info.name,
                SOURCE_COMMAND_LINE,
            ));
        }
        if st.var_arg_count == 0 {
            st.arg_list.push("true".to_string());
        }
        if st.seen.contains(info.name) && info.name == DEFAULT_VAR {
            return Err(ConfigError::new(
                SOURCE_COMMAND_LINE,
                "default arguments may not be interspersed with other options".to_string(),
            ));
        }
        let taken = std::mem::take(&mut st.arg_list);
        self.set_var(info.name, taken, SOURCE_COMMAND_LINE, st.append)?;
        st.append = false;
        st.seen.insert(info.name);
        st.mode = Mode::Start;
        Ok(())
    }
}

/// `String.isDigit` first-char test plus the leading dash:
/// `-5` and bare `-` are default arguments, not options.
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
/// discarded; path vars split on `,` and the OS path separator.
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
