//! Legacy `asdoc` argv `+token` scan (FLEX-305): split
//! `+name[=value]` / `++name[=value]` token definitions out
//! of the raw argv before clap parsing. Token
//! context/expansion and `-load-config` layering live in
//! the `flex-asdoc` library (`config` module there).

/// Filtered argv and the `(name, value)` token definitions found.
pub type PlusTokens = (Vec<String>, Vec<(String, String)>);

/// Split `+name[=value]` / `++name[=value]` token definitions out
/// of the raw argv (before `--`), mirroring `CommandLineConfigurator`
/// START mode (`CommandLineConfigurator.java:104-140`): bare
/// `+name` consumes the next token as its value; no consumable
/// next token is the `no value provided for token` error.
/// `flexlib`/`configname` stay in the argv for their normalize
/// paths. Returns `(filtered_argv, tokens_in_argv_order)`.
pub fn extract_plus_tokens(raw: &[String]) -> Result<PlusTokens, String> {
    let mut filtered: Vec<String> = Vec::with_capacity(raw.len());
    let mut tokens: Vec<(String, String)> = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let arg = &raw[i];
        if arg == "--" {
            filtered.extend(raw[i..].iter().cloned());
            break;
        }
        let Some((name, value)) = parse_plus_token(arg) else {
            filtered.push(arg.clone());
            i += 1;
            continue;
        };
        if name == "flexlib" || name == "configname" {
            filtered.push(arg.clone());
            i += 1;
            continue;
        }
        if let Some(value) = value {
            tokens.push((name, value));
            i += 1;
        } else {
            let Some(next) = raw
                .get(i + 1)
                .filter(|a| !a.starts_with('-') && !a.starts_with('+'))
            else {
                return Err(name);
            };
            tokens.push((name, next.clone()));
            i += 2;
        }
    }
    Ok((filtered, tokens))
}

fn parse_plus_token(arg: &str) -> Option<(String, Option<String>)> {
    let rest = arg.strip_prefix('+')?;
    let rest = rest.strip_prefix('+').unwrap_or(rest);
    if rest.is_empty() {
        return None;
    }
    match rest.split_once('=') {
        Some((name, value)) => Some((name.to_string(), Some(value.to_string()))),
        None => Some((rest.to_string(), None)),
    }
}
