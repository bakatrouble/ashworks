//! Inheritance-table checks (`resolveInheritance`): circular
//! inheritance and final-base rejections across the staged siblings.

use super::checks::FileChecks;
use super::tables::{ClassInfo, simple_name};
use super::{CheckDiagnostic, DiagKind};
use ash_asc_parser::ast::TypeRef;

impl FileChecks<'_> {
    /// `resolveInheritance` rejections across the staged siblings:
    /// `The definition is in circular inheritance.` (file-level, one per
    /// class in the cycle) and `Base class is final.` (at the base name).
    pub(crate) fn check_inheritance(&self, info: &ClassInfo, out: &mut Vec<CheckDiagnostic>) {
        self.check_circular(info, out);
        let Some(base) = &info.base else {
            return;
        };
        let Some(base_info) = self.tables.find_class(&info.package, &base.qualified()) else {
            return;
        };
        if !base_info.is_final {
            return;
        }
        let (line, col) = self.base_position(info, base);
        let excerpt = self
            .text
            .lines()
            .nth(line.saturating_sub(1) as usize)
            .unwrap_or("")
            .to_string();
        out.push(CheckDiagnostic {
            path: self.path.to_string(),
            line,
            col,
            body: "Base class is final.".to_string(),
            excerpt,
            kind: DiagKind::Error,
        });
    }

    /// One file-level error when `info`'s `extends` chain returns to it.
    /// Identity is qualified (`package` + name): a class extending a
    /// same-simple-name class in another package (`MenuButton`
    /// extends `obj.MenuButton`) is not circular.
    pub(crate) fn check_circular(&self, info: &ClassInfo, out: &mut Vec<CheckDiagnostic>) {
        fn key(class: &ClassInfo) -> String {
            format!("{}\u{0}{}", class.package, class.name)
        }
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        seen.insert(key(info));
        let mut current = info;
        let mut circular = false;
        while let Some(base) = &current.base {
            let Some(next) = self.tables.find_class(&current.package, &base.qualified()) else {
                break;
            };
            if key(next) == key(info) {
                circular = true;
                break;
            }
            if !seen.insert(key(next)) {
                break;
            }
            current = next;
        }
        if circular {
            out.push(CheckDiagnostic {
                path: self.path.to_string(),
                line: 0,
                col: 0,
                body: "The definition is in circular inheritance.".to_string(),
                excerpt: String::new(),
                kind: DiagKind::FileError,
            });
        }
    }

    /// `(line, col)` of the `extends` base name on the class declaration.
    pub(crate) fn base_position(&self, info: &ClassInfo, base: &TypeRef) -> (u32, u32) {
        let head = base.head();
        let simple = base
            .last_segment()
            .map_or_else(|| simple_name(&head), |s| s.as_str());
        let start = usize::try_from(info.span.line).unwrap_or(1);
        for (index, line) in self.text.lines().enumerate() {
            let lineno = index + 1;
            if lineno < start {
                continue;
            }
            if lineno > start.saturating_add(8) {
                break;
            }
            let Some(at) = line.find("extends") else {
                continue;
            };
            let tail = &line[at + "extends".len()..];
            let skipped = tail.len() - tail.trim_start().len();
            if !tail.trim_start().starts_with(simple) {
                continue;
            }
            let col = at + "extends".len() + skipped + 1;
            return (
                u32::try_from(lineno).unwrap_or(1),
                u32::try_from(col).unwrap_or(1),
            );
        }
        (info.span.line, 1)
    }
}
