//! `FileConfigurator.Handler` element handlers: start/end
//! element state machine over the loader's frame stack.

use std::path::Path;

use quick_xml::events::BytesStart;

use super::{Frame, Loader, attr_value, canonical_name, get_file_path, local_tag};
use crate::swcdepends::config::{Buffer, ConfigError, incorrect_count, unalias, unknown_variable};

impl Loader {
    pub(super) fn start_element(
        &mut self,
        buf: &mut Buffer,
        stack: &mut Vec<Frame>,
        e: &BytesStart<'_>,
        line: i32,
    ) -> Result<(), ConfigError> {
        let element = local_tag(e);
        if stack.is_empty() {
            if element != self.root {
                return Err(ConfigError::at(
                    &self.source,
                    line,
                    format!("unexpected element '{element}', expected '{}'", self.root),
                ));
            }
            stack.push(Frame::new(""));
            return Ok(());
        }
        let Some(ctx) = stack.last_mut() else {
            return Ok(());
        };
        if ctx.ignore {
            return Ok(());
        }
        if !self.pending_text.is_empty() {
            return Err(ConfigError::at(
                &self.source,
                line,
                "unexpected CDATA".to_string(),
            ));
        }
        let fullname = if ctx.base.is_empty() {
            element.clone()
        } else {
            format!("{}.{element}", ctx.base)
        };
        if ctx.item.is_some() {
            // Java passes contextPath as the source here (bug kept).
            let src = self.context.clone().unwrap_or_default();
            return Err(ConfigError::at(
                &src,
                line,
                format!("unexpected element '{element}'"),
            ));
        }
        if ctx.var.is_some() {
            if ctx.var_arg_count == 1 {
                return Err(ConfigError::at(
                    &self.source,
                    line,
                    format!("unexpected element '{element}'"),
                ));
            }
            ctx.item = Some(element);
            return Ok(());
        }
        if let Some(info) = buf.info_for(&canonical_name(&fullname)) {
            let var = unalias(&canonical_name(&fullname)).to_string();
            self.check_append(e, &var, line)?;
            let Some(ctx) = stack.last_mut() else {
                return Ok(());
            };
            ctx.var = Some(var);
            ctx.var_arg_count = info.arg_count;
            ctx.append = Self::append_attr(e);
            return Ok(());
        }
        if buf.is_child_config(&fullname) {
            if let Some(src) = attr_value(e, "file-path") {
                let joined = get_file_path(&src, self.context.as_deref());
                // `cfgbuf.setVar(element + "-file-path", ...)` on the
                // parent buffer first (Java), then the child load.
                buf.set_var(
                    &format!("{element}-file-path"),
                    vec![joined.clone()],
                    self.context.as_deref().unwrap_or(""),
                    line,
                    self.context.clone(),
                    false,
                )?;
                let child_text = std::fs::read_to_string(&joined).map_err(|_| {
                    ConfigError::at(
                        &self.context.clone().unwrap_or_default(),
                        line,
                        format!(
                            "could not open '{src}' while processing configuration variable '' "
                        ),
                    )
                })?;
                let parent = Path::new(&joined)
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned());
                let mut child_loader = Loader {
                    source: joined.clone(),
                    context: parent,
                    root: element.clone(),
                    pending_text: String::new(),
                };
                let mut child_buf = Buffer::default();
                child_loader.load(&mut child_buf, &child_text)?;
                // mergeChild: rekey values under the child prefix.
                for (k, vals) in child_buf.values {
                    buf.values.insert(format!("{element}.{k}"), vals);
                }
            }
            stack.push(Frame::new(&fullname));
            return Ok(());
        }
        Err(unknown_variable(&fullname, &self.source, line))
    }

    pub(super) fn check_append(
        &self,
        e: &BytesStart<'_>,
        _var: &str,
        line: i32,
    ) -> Result<(), ConfigError> {
        // BadAppendValue text has no var placeholder
        // (ConfigurationException_en.properties).
        if let Some(a) = attr_value(e, "append")
            && !a.eq_ignore_ascii_case("true")
            && !a.eq_ignore_ascii_case("false")
        {
            return Err(ConfigError::at(
                &self.source,
                line,
                "'append' value must be 'true' or 'false'".to_string(),
            ));
        }
        Ok(())
    }

    pub(super) fn append_attr(e: &BytesStart<'_>) -> bool {
        attr_value(e, "append").is_some_and(|a| a.eq_ignore_ascii_case("true"))
    }

    pub(super) fn end_element(
        &mut self,
        buf: &mut Buffer,
        stack: &mut Vec<Frame>,
        element: &str,
        line: i32,
    ) -> Result<(), ConfigError> {
        let Some(ctx) = stack.last_mut() else {
            return Ok(());
        };
        if ctx.ignore {
            if ctx.item.as_deref() == Some(element) {
                stack.pop();
                self.pending_text.clear();
            }
            return Ok(());
        }
        if element == self.root {
            return Ok(());
        }
        if ctx.item.take().is_some() {
            let text = std::mem::take(&mut self.pending_text);
            // item name is the element just closed
            ctx.arg_list.push((Some(element.to_string()), text, line));
            return Ok(());
        }
        if let Some(var) = ctx.var.take() {
            let count = ctx.var_arg_count;
            let append = ctx.append;
            ctx.append = false;
            if count > 1 && ctx.arg_list.is_empty() {
                return Err(incorrect_count(count, 0, &var, &self.source, line));
            }
            if count == 1 {
                let text = std::mem::take(&mut self.pending_text);
                ctx.arg_list.push((None, text, line));
            } else if !self.pending_text.is_empty() {
                return Err(ConfigError::at(
                    &self.source,
                    line,
                    "unexpected CDATA".to_string(),
                ));
            }
            self.pending_text.clear();
            let items = std::mem::take(&mut ctx.arg_list);
            self.file_set_var(buf, &var, count, &items, line, append)?;
            return Ok(());
        }
        // done with a child config
        if stack.len() > 1 {
            stack.pop();
        }
        Ok(())
    }

    pub(super) fn file_set_var(
        &self,
        buf: &mut Buffer,
        var: &str,
        count: i32,
        items: &[(Option<String>, String, i32)],
        line: i32,
        append: bool,
    ) -> Result<(), ConfigError> {
        let Some(info) = buf.info_for(var) else {
            return Err(unknown_variable(var, &self.source, line));
        };
        let mut by_name = count > 1;
        let mut map: Vec<(&str, &str)> = Vec::new();
        if by_name {
            for (name, value, _) in items {
                if let Some(n) = name {
                    if map.iter().any(|&(k, _)| k == n) {
                        by_name = false;
                        break;
                    }
                    map.push((n, value));
                }
            }
        }
        let mut args: Vec<String> = Vec::new();
        if by_name {
            while args.len() < map.len() {
                let name = info.arg_name(args.len());
                let Some((_, val)) = map.iter().find(|&&(k, _)| k == name) else {
                    return Err(ConfigError::at(
                        &self.source,
                        line,
                        format!("configuration variable '{var}' requires a value for '{name}'"),
                    ));
                };
                args.push((*val).to_string());
            }
        } else {
            for (idx, (name, value, item_line)) in items.iter().enumerate() {
                let expected = info.arg_name(idx);
                if let Some(found) = name
                    && found != expected
                {
                    return Err(ConfigError::at(
                        &self.source,
                        *item_line,
                        format!(
                            "configuration variable '{var}' expected '{expected}', got '{found}'"
                        ),
                    ));
                }
                args.push(value.clone());
            }
        }
        buf.set_var(var, args, &self.source, line, self.context.clone(), append)
    }
}
