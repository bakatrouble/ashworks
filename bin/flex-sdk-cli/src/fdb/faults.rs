//! Fault-action table (`handle` / `info handle`): client-side
//! port of `flex/tools/debugger/cli/FaultActions.java` +
//! `DebugCLI.appendFault` formatting. Faults start with all
//! actions disabled; `stop`=bit1, `print`=bit2, `no`-prefix clears.

use crate::fdb::repl::Repl;
use std::collections::BTreeMap;

/// Fault table (`FaultActions`): name → action bits (stop=1, print=2;
/// all faults start disabled, `FaultActions.add`).
pub fn default_faults() -> BTreeMap<String, u32> {
    [
        "invalid_target",
        "recursion_limit",
        "invalid_with",
        "proto_limit",
        "invalid_url",
        "exception",
        "stack_underflow",
        "zero_divide",
        "script_timeout",
    ]
    .into_iter()
    .map(|name| (name.to_string(), 0))
    .collect()
}

/// Fault descriptions (`fdb_en.properties`).
fn fault_description(name: &str) -> &'static str {
    match name {
        "invalid_target" => "Bad target name for ActionSetTarget instruction",
        "recursion_limit" => "Upper bound on recusion limit reached",
        "invalid_with" => "Target of 'with' statement not an object",
        "proto_limit" => "Search up prototype chain reached limit",
        "invalid_url" => "Opening a URL failed",
        "exception" => "User exception thrown",
        "stack_underflow" => "Stack underflow occurred",
        "zero_divide" => "Divide by zero error",
        "script_timeout" => "ActionScript code is not progressing",
        _ => "",
    }
}

impl Repl<'_> {
    /// `handle [fault [actions…]]` + the fault table printer.
    pub(crate) fn do_handle(&mut self, args: &[&str]) {
        let Some(first) = args.first() else {
            self.println("Argument required (fault to handle).");
            return;
        };
        let names: Vec<String> = if first.eq_ignore_ascii_case("all") {
            self.faults.keys().cloned().collect()
        } else {
            vec![first.to_string()]
        };
        if !self.faults.contains_key(&names[0]) {
            self.println("Unrecognized fault.");
            return;
        }
        if args.len() < 2 {
            self.print_faults(&names);
            return;
        }
        for action in &args[1..] {
            let (negated, base) = match action.strip_prefix("no") {
                Some(rest) if !rest.is_empty() => (true, rest),
                _ => (false, *action),
            };
            let bit = match base {
                "stop" => 1,
                "print" => 2,
                _ => {
                    self.println(&format!("Unrecognized action '{action}'."));
                    return;
                }
            };
            for name in &names {
                let entry = self.faults.entry(name.clone()).or_default();
                if negated {
                    *entry &= !bit;
                } else {
                    *entry |= bit;
                }
            }
        }
    }

    /// `info handle` table (`appendFaultTitles`/`appendFault`).
    pub(crate) fn print_fault_table(&mut self) {
        let names: Vec<String> = self.faults.keys().cloned().collect();
        self.print_faults(&names);
    }

    fn print_faults(&mut self, names: &[String]) {
        self.println("Fault                         Stop    Print     Description");
        self.println("-----                         ----    -----     -----------");
        let mut sorted = names.to_vec();
        sorted.sort();
        for name in sorted {
            let bits = self.faults.get(&name).copied().unwrap_or(0);
            let stop = bits & 1 != 0;
            let print = bits & 2 != 0;
            let mut line = format!("{name:<30}");
            line.push_str(if stop { "Yes" } else { "No " });
            line.push_str("     ");
            line.push_str(if print { "Yes" } else { "No " });
            line.push_str("       ");
            line.push_str(fault_description(&name));
            self.println(&line);
        }
    }
}
