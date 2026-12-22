#!/usr/bin/env python3
"""Dissolve `impl GraphContext` blocks into free functions.

Tier-3 ast-grep-py transform (evidence in README.md):
each inherent `impl GraphContext` method becomes a free
function in its part-file taking `graph: &GraphContext`
or `&mut GraphContext` as the first parameter (receiver
-`self_parameter` node replaced in place), receiverless
assoc fns keep their name (constructors `new` /
`new_with_hooks` become `new_graph_context` /
`new_graph_context_with_hooks`), `self` in bodies is
rewired to `graph`, `self.m(a)` / `Self::m(a)` become
`m(graph, a)` / `m(a)`, and external callers
`recv.m(a)` (recv in {graph, gr, self.graph}) become
`m(recv, a)` with per-file `use` lines computed from
the method->module map. Run with --dry-run to audit
the map without writing.
"""
import sys
from pathlib import Path

from ast_grep_py import SgRoot

ROOT = Path(__file__).resolve().parents[2]
GRAPH_DIR = ROOT / "crates/ffdec-lib/src/graph/graph"
SRC = ROOT / "crates/ffdec-lib/src"
TESTS = ROOT / "crates/ffdec-lib/tests"
BIN = ROOT / "bin" / "decompiler" / "src"
DRY = "--dry-run" in sys.argv

RENAMES = {"new": "new_graph_context", "new_with_hooks": "new_graph_context_with_hooks"}
EXT_RECEIVERS = {"graph", "gr", "self.graph"}


def parse(text):
    return SgRoot(text, lang="rust").root()


def impl_blocks(root):
    out = []
    for node in root.find_all(pattern="impl GraphContext { $$$A }"):
        dl = [c for c in node.children() if c.kind() == "declaration_list"]
        if dl:
            out.append((node, dl[0]))
    return out


def fn_items(dl):
    return [c for c in dl.children() if c.kind() == "function_item"]


def vis_and_receiver(fn):
    text = fn.text()
    head = text.split("{", 1)[0]
    if "pub(crate)" in head or "pub (crate)" in head:
        vis = "pub(crate)"
    elif "pub" in head.split("fn")[0]:
        vis = "pub"
    else:
        vis = "private"
    params = fn.field("parameters")
    receiver = "none"
    if params is not None:
        for c in params.children():
            if c.kind() == "self_parameter":
                receiver = "mut" if "mut" in c.text() else "ref"
    return vis, receiver


def collect_method_map():
    methods = {}
    collisions = []
    for path in sorted(GRAPH_DIR.glob("*.rs")):
        root = parse(path.read_text())
        stem = "" if path.name == "mod.rs" else path.stem
        for _, dl in impl_blocks(root):
            for fn in fn_items(dl):
                name = fn.field("name").text()
                if name in methods:
                    collisions.append(name)
                    continue
                vis, receiver = vis_and_receiver(fn)
                methods[name] = {
                    "module": stem,
                    "file": path.name,
                    "vis": vis,
                    "receiver": receiver,
                    "free": RENAMES.get(name, name),
                }
    return methods, collisions


def apply_edits(text, edits):
    for start, end, repl in sorted(edits, reverse=True):
        text = text[:start] + repl + text[end:]
    return text


def inside_any(pos, ranges):
    return any(s <= pos < e for s, e in ranges)


def arg_texts(call):
    # `arguments` children include `(`, `,` and `)` punctuation
    # nodes (see scripts/ast-grep/README.md); keep named nodes.
    return [a.text() for a in call.get_multiple_matches("A") if a.is_named()]


def transform_fn_text(fn_text, name, info, methods, called):
    """Rewire one method body: self -> graph, self.m(..) -> m(graph, ..)."""
    root = parse(fn_text)
    edits = []
    replaced = []
    # UFCS / Self:: calls first (whole-call replacement).
    for pat in ("Self::$M($$$A)", "GraphContext::$M($$$A)"):
        for call in root.find_all(pattern=pat):
            m = call.get_match("M")
            if m is None or m.text() not in methods:
                continue
            mname = m.text()
            minfo = methods[mname]
            called.add(mname)
            args = arg_texts(call)
            rng = call.range()
            if minfo["receiver"] == "none":
                repl = f'{minfo["free"]}({", ".join(args)})'
            else:
                repl = f'{minfo["free"]}(graph, {", ".join(args)})'
            edits.append((rng.start.index, rng.end.index, repl))
            replaced.append((rng.start.index, rng.end.index))
    # self.method(args) calls.
    for call in root.find_all(pattern="$R.$M($$$A)"):
        r = call.get_match("R")
        m = call.get_match("M")
        if r is None or m is None or r.text() != "self" or m.text() not in methods:
            continue
        rng = call.range()
        if inside_any(rng.start.index, replaced):
            continue
        mname = m.text()
        minfo = methods[mname]
        called.add(mname)
        args = arg_texts(call)
        if minfo["receiver"] == "none":
            repl = f'{minfo["free"]}({", ".join(args)})'
        elif args:
            repl = f'{minfo["free"]}(graph, {", ".join(args)})'
        else:
            repl = f"{minfo['free']}(graph)"
        edits.append((rng.start.index, rng.end.index, repl))
        replaced.append((rng.start.index, rng.end.index))
    # Remaining bare `self` nodes (fields, values) -> graph.
    for node in root.find_all(pattern="self"):
        rng = node.range()
        if inside_any(rng.start.index, replaced):
            continue
        edits.append((rng.start.index, rng.end.index, "graph"))
    # Remaining `Self` type references -> GraphContext.
    for node in root.find_all(pattern="Self"):
        rng = node.range()
        if inside_any(rng.start.index, replaced):
            continue
        edits.append((rng.start.index, rng.end.index, "GraphContext"))
    return apply_edits(fn_text, edits)


def transform_graph_file(path, methods, widen):
    text = path.read_text()
    root = parse(text)
    called = set()
    edits = []
    for impl_node, dl in impl_blocks(root):
        parts = []
        for fn in fn_items(dl):
            name = fn.field("name").text()
            info = methods[name]
            # Expand to preceding doc/attr siblings inside the impl.
            start = fn.range().start.index
            siblings = dl.children()
            idx = siblings.index(fn)
            j = idx - 1
            while j >= 0 and siblings[j].kind() in ("comment", "attribute_item"):
                start = siblings[j].range().start.index
                j -= 1
            prefix = text[start : fn.range().start.index]
            fn_text = fn.text()
            # Receiver replacement inside the parameters node.
            local_edits = []
            params = fn.field("parameters")
            if params is not None:
                for c in params.children():
                    if c.kind() == "self_parameter":
                        # params offset within fn_text
                        base = params.range().start.index - fn.range().start.index
                        s = base + c.range().start.index - params.range().start.index
                        e = base + c.range().end.index - params.range().start.index
                        kind = {"ref": "&GraphContext", "mut": "&mut GraphContext"}[info["receiver"]]
                        local_edits.append((s, e, f"graph: {kind}"))
            fn_text = apply_edits(fn_text, local_edits)
            fn_text = transform_fn_text(fn_text, name, info, methods, called)
            # Rename constructors / widen visibility when needed.
            if info["free"] != name:
                fn_text = fn_text.replace(f"fn {name}(", f"fn {info['free']}(", 1)
            if name in widen and info["vis"] == "private":
                fn_text = fn_text.replace("    fn ", "    pub(crate) fn ", 1)
                fn_text = fn_text.replace("fn ", "pub(crate) fn ", 1)
            parts.append(prefix + fn_text)
        rng = impl_node.range()
        edits.append((rng.start.index, rng.end.index, "\n\n".join(parts)))
    new_text = apply_edits(text, edits)
    return new_text, called


def external_transform(path, methods, crate_prefix):
    text = path.read_text()
    root = parse(text)
    called = set()
    edits = []
    replaced = []
    for pat in ("GraphContext::$M($$$A)",):
        for call in root.find_all(pattern=pat):
            m = call.get_match("M")
            if m is None or m.text() not in methods:
                continue
            mname = m.text()
            called.add(mname)
            args = arg_texts(call)
            rng = call.range()
            repl = f'{methods[mname]["free"]}({", ".join(args)})'
            edits.append((rng.start.index, rng.end.index, repl))
            replaced.append((rng.start.index, rng.end.index))
    for call in root.find_all(pattern="$R.$M($$$A)"):
        r = call.get_match("R")
        m = call.get_match("M")
        if r is None or m is None:
            continue
        if r.text() not in EXT_RECEIVERS or m.text() not in methods:
            continue
        rng = call.range()
        if inside_any(rng.start.index, replaced):
            continue
        mname = m.text()
        minfo = methods[mname]
        called.add(mname)
        args = arg_texts(call)
        recv = r.text()
        if minfo["receiver"] == "none":
            repl = f'{minfo["free"]}({", ".join(args)})'
        elif args:
            repl = f'{minfo["free"]}({recv}, {", ".join(args)})'
        else:
            repl = f'{minfo["free"]}({recv})'
        edits.append((rng.start.index, rng.end.index, repl))
        replaced.append((rng.start.index, rng.end.index))
    if not edits:
        return text, called
    return apply_edits(text, edits), called


def import_lines(path, called, methods, same_dir, crate_prefix):
    lines = []
    own_stem = "" if path.name == "mod.rs" else path.stem
    for mname in sorted(called):
        info = methods[mname]
        free = info["free"]
        mod = info["module"]
        if same_dir and mod == own_stem:
            continue
        if same_dir:
            if mod:
                lines.append(f"use super::{mod}::{free};")
            else:
                lines.append(f"use super::{free};")
        else:
            if mod:
                lines.append(f"use {crate_prefix}::graph::graph::{mod}::{free};")
            else:
                lines.append(f"use {crate_prefix}::graph::graph::{free};")
    return lines


def insert_imports(text, lines):
    if not lines:
        return text
    root = parse(text)
    uses = [c for c in root.children() if c.kind() == "use_declaration"]
    block = "".join(line + "\n" for line in lines)
    if uses:
        pos = uses[-1].range().end.index
        return text[:pos] + "\n" + block.rstrip("\n") + text[pos:]
    return block + text


def main():
    methods, collisions = collect_method_map()
    print(f"methods: {len(methods)} collisions: {collisions}")
    priv = [n for n, i in methods.items() if i["vis"] == "private"]
    print(f"private methods ({len(priv)}): {priv}")
    recvs = {}
    for i in methods.values():
        recvs[i["receiver"]] = recvs.get(i["receiver"], 0) + 1
    print("receivers:", recvs)
    if DRY:
        return

    # Phase 1: graph/graph part-files (impl blocks -> free fns).
    widen = set()
    phase1 = {}
    for path in sorted(GRAPH_DIR.glob("*.rs")):
        new_text, called = transform_graph_file(path, methods, widen)
        phase1[path] = (new_text, called)
    # Widen private fns called from other modules (recompute).
    for path, (_, called) in phase1.items():
        stem = "" if path.name == "mod.rs" else path.stem
        for mname in called:
            if methods[mname]["module"] != stem and methods[mname]["vis"] == "private":
                widen.add(mname)
    if widen:
        print("widening private -> pub(crate):", sorted(widen))
        phase1 = {}
        for path in sorted(GRAPH_DIR.glob("*.rs")):
            phase1[path] = transform_graph_file(path, methods, widen)
    for path, (new_text, called) in phase1.items():
        new_text = insert_imports(new_text, import_lines(path, called, methods, True, "crate"))
        path.write_text(new_text)

    # Phase 2: external callers in src (outside graph/graph), tests, bin.
    graph_files = {str(p) for p in GRAPH_DIR.glob("*.rs")}
    targets = []
    for base, prefix in ((SRC, "crate"), (TESTS, "ffdec_lib"), (BIN, "ffdec_lib")):
        for path in sorted(base.rglob("*.rs")):
            if str(path) in graph_files:
                continue
            targets.append((path, prefix))
    changed = 0
    for path, prefix in targets:
        new_text, called = external_transform(path, methods, prefix)
        if called:
            new_text = insert_imports(new_text, import_lines(path, called, methods, False, prefix))
            path.write_text(new_text)
            changed += 1
    print(f"phase2 files changed: {changed}")


if __name__ == "__main__":
    main()
