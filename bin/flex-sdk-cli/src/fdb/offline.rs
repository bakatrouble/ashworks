//! Offline command implementations for [`crate::fdb::repl::Repl`]:
//! help topics, directory management, `show` basics, `set`
//! convenience variables, `source`, and the `info display` table.
//! Session-dependent variants live in `halted.rs`/`inspect.rs`.

use crate::fdb::commands::{self, Match};
use crate::fdb::repl::{Repl, sub_name};

impl Repl<'_> {
    pub(crate) fn do_help(&mut self, args: &[&str]) {
        let mut topic = "help".to_string();
        if let Some(first) = args.first() {
            match commands::determine(commands::COMMANDS, first) {
                Match::Hit(index) => {
                    let name = commands::COMMANDS[index];
                    topic = name.to_string();
                    if name == "info"
                        && let Some(second) = args.get(1)
                    {
                        topic = format!("info {}", sub_name(commands::INFO_COMMANDS, second));
                    } else if name == "show"
                        && let Some(second) = args.get(1)
                    {
                        topic = format!("show {}", sub_name(commands::SHOW_COMMANDS, second));
                    }
                }
                _ => topic = "?".to_string(),
            }
        }
        self.println(&crate::fdb::help::topic(&topic));
    }

    pub(crate) fn do_directory(&mut self, args: &[&str], line: &str) {
        if args.is_empty() {
            // Restore defaults: compiled-in dir, then cwd. Offline we
            // only know the cwd half.
            self.state.source_directories.clear();
            let cwd = self.state.working_directory.clone();
            if !cwd.is_empty() {
                self.state.source_directories.push(cwd);
            }
            return;
        }
        let rest = line
            .split_once(char::is_whitespace)
            .map_or("", |(_, rest)| rest)
            .trim();
        let mut position = 0;
        for chunk in rest.split(':') {
            let dir = chunk.trim().trim_matches('"');
            if !dir.is_empty() {
                self.state
                    .source_directories
                    .insert(position, dir.to_string());
                position += 1;
            }
        }
    }

    pub(crate) fn do_show(&mut self, args: &[&str]) {
        let Some(first) = args.first() else {
            self.println(&crate::fdb::help::topic("show"));
            return;
        };
        match commands::determine(commands::SHOW_COMMANDS, first) {
            Match::Hit(index) => match commands::SHOW_COMMANDS[index] {
                "directories" => {
                    self.println("Source directories searched:");
                    for dir in self.state.source_directories.clone() {
                        self.println(&format!("  {dir}"));
                    }
                }
                "properties" => {
                    let lines: Vec<String> = self
                        .state
                        .properties
                        .iter()
                        .map(|(name, value)| format!("{name} = {value}"))
                        .collect();
                    for line in lines {
                        self.println(&line);
                    }
                }
                "memory" => self.println("Used 0 - free 0 - total 0"),
                other => self.do_show_halted(other, &args[1..]),
            },
            Match::Unknown | Match::Ambiguous(_) => {
                self.println(&crate::fdb::help::topic("show"));
            }
        }
    }

    pub(crate) fn do_set(&mut self, line: &str) {
        let rest = line[3..].trim_start();
        if rest.is_empty() {
            self.println("Set command requires a variable followed by an expression");
            return;
        }
        let Some((lhs, rhs)) = rest.split_once('=') else {
            self.println("Expression must contain '=' operator.");
            return;
        };
        let name = lhs.trim();
        if name.starts_with('$') {
            self.state
                .properties
                .insert(name.to_string(), rhs.trim().to_string());
        } else if self.session.is_some() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            // Connected scalar assignment (OutSetVariable); offline
            // the reference surfaces NotConnectedException silently.
            self.do_set_var(name, rhs.trim());
        }
    }

    pub(crate) fn do_source(&mut self, args: &[&str]) {
        let Some(name) = args.first() else {
            self.println("'source' command requires pathname of file to source.");
            return;
        };
        match std::fs::read_to_string(name) {
            Ok(text) => {
                let lines: Vec<String> = text.lines().map(ToString::to_string).collect();
                let mut all = lines;
                all.append(&mut self.extra_lines);
                self.extra_lines = all;
            }
            Err(_) => self.println(&format!("{name}: No such file or directory.")),
        }
    }

    pub(crate) fn do_info(&mut self, args: &[&str]) {
        let Some(first) = args.first() else {
            self.println(&crate::fdb::help::topic("info"));
            return;
        };
        match commands::determine(commands::INFO_COMMANDS, first) {
            Match::Hit(index) if commands::INFO_COMMANDS[index] == "display" => {
                if self.state.displays.is_empty() {
                    self.println("No display expressions.");
                } else {
                    for entry in self.state.displays.clone() {
                        self.println(&format!("{}: {}", entry.number, entry.expression));
                    }
                }
            }
            Match::Hit(index) => {
                let sub = commands::INFO_COMMANDS[index];
                self.do_info_halted(sub, &args[1..]);
            }
            Match::Unknown | Match::Ambiguous(_) => {
                self.println(&crate::fdb::help::topic("info"));
            }
        }
    }
}
