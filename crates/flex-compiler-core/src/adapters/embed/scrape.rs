//! `[Embed]` attachment for ActionScript sources: scrape trailing
//! metadata runs and attach them to the following declaration.

use flex_media::EmbedMeta;

/// Word characters allowed between trailing metadata and its declaration
/// (mirrors the `flex-as3` attach gap rule).
fn gap_allows_words(gap: &str) -> bool {
    if gap.is_empty() {
        return true;
    }
    gap.chars().all(|c| {
        c.is_whitespace()
            || c.is_alphanumeric()
            || c == '_'
            || c == '*'
            || c == ','
            || c == '.'
            || c == ':'
    })
}

/// 1-based `(line, col)` of a byte offset.
fn line_col(text: &str, offset: usize) -> (u32, u32) {
    let offset = offset.min(text.len());
    let line = u32::try_from(text[..offset].bytes().filter(|&b| b == b'\n').count())
        .unwrap_or(u32::MAX)
        .saturating_add(1);
    let col = u32::try_from(
        text[..offset]
            .rfind('\n')
            .map_or(offset, |at| offset - at - 1),
    )
    .unwrap_or(u32::MAX)
    .saturating_add(1);
    (line, col)
}

/// Attach trailing `[Embed]` runs to the declaration at `member_offset`.
fn attached_embeds<'a>(
    scraped: &'a [flex_as3::metadata::ScrapedMeta],
    source: &str,
    member_offset: usize,
) -> Vec<&'a flex_as3::metadata::ScrapedMeta> {
    let mut run: Vec<&flex_as3::metadata::ScrapedMeta> = Vec::new();
    let mut cursor = member_offset.min(source.len());
    for meta in scraped.iter().rev() {
        if meta.end > cursor {
            continue;
        }
        if gap_allows_words(&source[meta.end..cursor]) {
            run.push(meta);
            cursor = meta.offset;
        } else if !run.is_empty() {
            break;
        }
    }
    run.reverse();
    run.into_iter().filter(|m| m.meta.id == "Embed").collect()
}

/// Collect every attached `[Embed]` block in the program with positions.
pub(crate) fn collect_embeds(
    program: &asc_frontend::ast::Program,
    source: &str,
    scraped: &[flex_as3::metadata::ScrapedMeta],
) -> Vec<EmbedMeta> {
    use asc_frontend::ast::{PackageItem, Stmt, StmtKind};
    let mut out = Vec::new();
    let push =
        |offset: usize, scraped: &[flex_as3::metadata::ScrapedMeta], out: &mut Vec<EmbedMeta>| {
            for block in attached_embeds(scraped, source, offset) {
                let (line, col) = line_col(source, block.offset);
                out.push(EmbedMeta {
                    line,
                    col,
                    args: block.meta.args.clone(),
                    positional: block.meta.positional.clone(),
                });
            }
        };
    for pkg in &program.packages {
        for item in &pkg.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            match &stmt.as_ref().kind {
                StmtKind::Class(class) => {
                    push(class.span.offset, scraped, &mut out);
                    for member in &class.members {
                        match &member.kind {
                            StmtKind::Var(var) => push(var.span.offset, scraped, &mut out),
                            StmtKind::Function(func) => push(func.span.offset, scraped, &mut out),
                            _ => {}
                        }
                    }
                }
                StmtKind::Var(var) => push(var.span.offset, scraped, &mut out),
                StmtKind::Function(func) => push(func.span.offset, scraped, &mut out),
                _ => {}
            }
        }
    }
    for stmt in &program.statements {
        match &stmt.kind {
            StmtKind::Class(class) => {
                push(class.span.offset, scraped, &mut out);
                for member in &class.members {
                    match &member.kind {
                        StmtKind::Var(var) => push(var.span.offset, scraped, &mut out),
                        StmtKind::Function(func) => push(func.span.offset, scraped, &mut out),
                        _ => {}
                    }
                }
            }
            StmtKind::Var(var) => push(var.span.offset, scraped, &mut out),
            StmtKind::Function(func) => push(func.span.offset, scraped, &mut out),
            _ => {}
        }
    }
    out
}
