//! AVM2 disassembly rendering: decoded instructions plus
//! exception table composed into objdump-style lines.

use crate::avm2::{branch_targets, decode, insn_item, label_of};
use crate::pool_text::{multiname_text, string_at};
use std::collections::HashSet;
use std::fmt::Write as _;
use swf::avm2::types::{AbcFile, MethodBody};

/// Render one method body as objdump-style listing lines.
pub(crate) fn render_method_listing(
    abc: &AbcFile,
    body: &MethodBody,
    opts: crate::RenderOptions,
) -> String {
    let pool = &abc.constant_pool;
    let method_name = crate::pool_text::idx_usize(body.method.as_u30())
        .and_then(|i| abc.methods.get(i))
        .map(|m| string_at(pool, m.name.as_u30()))
        .filter(|name| !name.is_empty());
    let mut s = String::new();
    let _ = write!(
        s,
        "; body method={} stack={} locals={} init_scope={} max_scope={}",
        body.method.as_u30(),
        body.max_stack,
        body.num_locals,
        body.init_scope_depth,
        body.max_scope_depth
    );
    if let Some(name) = method_name {
        let _ = write!(s, " name={name:?}");
    }
    s.push('\n');
    let (insns, tail) = decode(&body.code);
    let stats = opts
        .stats
        .then(|| crate::stats::walk(&insns, body, &abc.constant_pool));
    let addrs: HashSet<usize> = insns.iter().map(|ins| ins.addr).collect();
    let mut labels: HashSet<usize> = HashSet::new();
    for ins in &insns {
        if let Some(op) = &ins.op {
            for target in branch_targets(op, ins) {
                if let Ok(t) = usize::try_from(target)
                    && addrs.contains(&t)
                {
                    labels.insert(t);
                }
            }
        }
    }
    for e in &body.exceptions {
        for off in [e.from_offset, e.to_offset, e.target_offset] {
            if let Ok(t) = usize::try_from(i64::from(off))
                && addrs.contains(&t)
            {
                labels.insert(t);
            }
        }
    }
    for (idx, ins) in insns.iter().enumerate() {
        if labels.contains(&ins.addr) {
            let _ = writeln!(s, "ofs{:04x}:", ins.addr);
        }
        let cell = crate::format_bytes_cell(&body.code[ins.addr..ins.addr + ins.width]);
        let item = insn_item(abc, ins, &addrs, body.code.len());
        let _ = write!(s, "{:04x} {cell:<30} {}", ins.addr, item.render());
        if let Some(stats) = &stats {
            let st = &stats[idx];
            let _ = write!(
                s,
                " {}:{}{:+},{}",
                idx, st.stack_pos, st.delta, st.scope_pos
            );
        }
        s.push('\n');
    }
    if labels.contains(&body.code.len()) {
        let _ = writeln!(s, "ofs{:04x}:", body.code.len());
    }
    for (ei, e) in body.exceptions.iter().enumerate() {
        let label = |off: u32| label_of(i64::from(off), &addrs, body.code.len());
        let _ = writeln!(
            s,
            "; exc#{ei} from={} to={} target={} type={} var={}",
            label(e.from_offset),
            label(e.to_offset),
            label(e.target_offset),
            multiname_text(pool, e.type_name.as_u30()),
            multiname_text(pool, e.variable_name.as_u30())
        );
    }
    let _ = writeln!(s, "; tail={tail}");
    s
}

/// Render a whole ABC unit: header line, then every method body
/// in file order.
#[must_use]
pub fn render_avm2_unit(abc: &AbcFile, opts: &crate::RenderOptions) -> String {
    let mut s = format!(
        "abc {}.{} methods={} classes={} scripts={} bodies={}\n",
        abc.major_version,
        abc.minor_version,
        abc.methods.len(),
        abc.classes.len(),
        abc.scripts.len(),
        abc.method_bodies.len()
    );
    for body in &abc.method_bodies {
        s.push_str(&render_method_listing(abc, body, *opts));
    }
    s
}

/// Parse ABC payload bytes and render the AVM2 disassembly.
/// Malformed input is an `Err`, never a panic.
pub fn render_avm2_bytes(data: &[u8], opts: &crate::RenderOptions) -> Result<String, String> {
    let abc = swf::avm2::read::Reader::new(data)
        .read()
        .map_err(|e| format!("ABC parse: {e:?}"))?;
    Ok(render_avm2_unit(&abc, opts))
}
