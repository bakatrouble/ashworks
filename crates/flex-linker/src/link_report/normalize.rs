//! `link_report::normalize`: split from `link_report.rs`.

/// Normalize a link-report for comparison: path roots → placeholders,
/// SWC locations in script names → basenames (FLEX-8: our renderer
/// emits basenames; reduce the reference side the same way),
/// `mod="..."` → `mod="<MOD>"`, CRLF → LF, trailing whitespace per line,
/// single trailing newline. Mirrors `tests/golden.rs::normalize` PATHS +
/// LINK-MOD + LINE-ENDINGS (kept local so `flex-linker` has no test-only
/// dependency on the harness).
pub fn normalize_link_report(text: &str, flex_home: &str, workdir: &str) -> String {
    let mut out = text.replace("\r\n", "\n");
    if !flex_home.is_empty() {
        out = out.replace(flex_home, "<FLEX_HOME>");
    }
    if !workdir.is_empty() {
        out = out.replace(workdir, "<WORKDIR>");
    }
    out = basename_swcs(&out);
    out = mask_mod_attr(&out);
    let lines: Vec<&str> = out.split('\n').map(str::trim_end).collect();
    let mut s = lines.join("\n");
    while s.ends_with("\n\n") {
        s.pop();
    }
    if !s.is_empty() && !s.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// Reduce `name="…/x.swc(…)"` and `name="…/x.swc$…"` script names to
/// basename form (the port's renderer shape, FLEX-8).
fn basename_swcs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("name=\"") {
        out.push_str(&rest[..start + 6]);
        rest = &rest[start + 6..];
        let Some(end) = rest.find('"') else {
            out.push_str(rest);
            return out;
        };
        let name = &rest[..end];
        let reduced = match name.find(".swc") {
            Some(at) if name[..at].contains('/') => {
                let slash = name[..at].rfind('/').unwrap_or(name.len());
                name[slash + 1..].to_string()
            }
            _ => name.to_string(),
        };
        out.push_str(&reduced);
        out.push('"');
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn mask_mod_attr(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("mod=\"") {
        out.push_str(&rest[..start + 5]);
        rest = &rest[start + 5..];
        if let Some(end) = rest.find('"') {
            out.push_str("<MOD>\"");
            rest = &rest[end + 1..];
        } else {
            out.push_str(rest);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

/// Canonicalize: [`normalize_link_report`], then sort each maximal run of
/// consecutive same-kind `<def/>`/`<pre/>`/`<dep/>`/`<ext/>`/`<missing/>`
/// lines, then sort whole `<script>...</script>` blocks by text. Mirrors
/// `tests/golden.rs::canonicalize_link_report`, extended from `<dep/>`-only
/// to every element kind: the reference emits all of them in
/// identity-hash order (nondeterministic across JVM runs), so order is
/// insignificant for every kind, not just `dep`.
#[must_use]
pub fn canonicalize_link_report(text: &str, flex_home: &str, workdir: &str) -> String {
    sort_script_blocks(&sort_element_runs(&normalize_link_report(
        text, flex_home, workdir,
    )))
}

fn element_kind(line: &str) -> Option<&'static str> {
    let t = line.trim_start();
    if !t.trim_end().ends_with("/>") {
        return None;
    }
    for kind in ["def", "pre", "dep", "ext", "missing"] {
        if t.starts_with(&format!("<{kind} ")) || t.starts_with(&format!("<{kind}/>")) {
            return Some(kind);
        }
    }
    None
}

fn sort_element_runs(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut run: Vec<String> = Vec::new();
    let mut run_kind: Option<&'static str> = None;
    for line in text.split('\n') {
        match (element_kind(line), run_kind) {
            (Some(kind), Some(current)) if kind == current => {
                run.push(line.to_string());
            }
            (Some(kind), _) => {
                run.sort();
                out.append(&mut run);
                run_kind = Some(kind);
                run.push(line.to_string());
            }
            (None, _) => {
                run.sort();
                out.append(&mut run);
                run_kind = None;
                out.push(line.to_string());
            }
        }
    }
    run.sort();
    out.append(&mut run);
    out.join("\n")
}

fn sort_script_blocks(text: &str) -> String {
    const OPEN: &str = "<script";
    const CLOSE: &str = "</script>";
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while let Some(rel) = text[i..].find(OPEN) {
        let start = i + rel;
        let after = text[start + OPEN.len()..].chars().next();
        if !matches!(after, Some(' ' | '>' | '\t' | '\n' | '\r')) {
            i = start + 1;
            continue;
        }
        let Some(end_rel) = text[start..].find(CLOSE) else {
            break;
        };
        let end = start + end_rel + CLOSE.len();
        spans.push((start, end));
        i = end;
    }
    if spans.len() < 2 {
        return text.to_string();
    }
    let mut blocks: Vec<&str> = spans.iter().map(|(s, e)| &text[*s..*e]).collect();
    blocks.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut prev = 0;
    for ((s, e), b) in spans.iter().zip(blocks.iter()) {
        out.push_str(&text[prev..*s]);
        out.push_str(b);
        prev = *e;
    }
    out.push_str(&text[prev..]);
    out
}
