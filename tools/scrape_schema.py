#!/usr/bin/env python3
"""Regenerate crates/flex-config/src/strict/schema.generated.rs.

Scrapes the Apache Flex 4.16.1 Java config classes the way
ConfigurationBuffer.loadCache does at runtime
(ConfigurationBuffer.java:517-580): walk the CommandLineConfiguration
reflection tree (cfg* autoconfig setters -> vars, get*Configuration()
-> child configs recursed by return type), resolve each setter's
get*Info() ConfigurationInfo constructor arguments, and apply
ConfigurationInfo.setSetterMethod derivation
(ConfigurationInfo.java:257-310): list setters are infinite Str lists,
simple setters take their parameter types, multi-arg setters take
one arg per parameter. Type tokens map Boolean->Bool, int->Int,
long->Long, everything string-like->Str (the strict walker maps
unknown tokens to Str, strict/support.rs Kind::from_schema).

Usage:
  tools/scrape_schema.py             # rewrite the checked-in file
  tools/scrape_schema.py --check     # exit 1 if the file drifted
  tools/scrape_schema.py --sdk-src DIR --output FILE

The SDK sources default to <repo>/apache-flex-sdk-4.16.1-src/modules/
compiler/src/java (the gitignored symlink), override with --sdk-src
or $FLEX_SDK_JAVA_SRC. Generation fails loudly (exit 2) on shapes it
cannot derive instead of silently guessing.

Regeneration emits one-line entries and formats them with rustfmt
(wrapping + trailing-comment alignment are rustfmt's, matching how
the checked-in file was produced; byte-identical output verified).
Setter discovery is comment-faithful (blanked text), matching Java
reflection: setters inside Java block comments are NOT live vars.
Two checked-in entries come from such commented-out setters
(compiler.local-fonts-snapshot, generated-output); removing them
would silently change the accepted config surface, so they are
carried as explicit baseline exceptions in
scrape_schema_exceptions.json: generation re-inserts them verbatim,
and --check reports them as known discrepancies on every run
instead of hiding them. getArgName overrides without ctor argnames
are evaluated for argnum 0..=10 (runtime-shared-library-path shape;
see ARGNAME_EVAL_BOUND).
"""

import argparse
import difflib
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile

HEADER = """\
// Generated from Apache Flex 4.16.1 Java config classes by tools/scrape_schema.py.
// CommandLineConfiguration (mxmlc) reflection tree: cfg setters -> vars,
// getXxxConfiguration() -> child configs. Count/names/types from getXxxInfo()
// and setter signatures (ConfigurationBuffer.getVarArgCount/getVarArgName,
// ConfigurationInfo.getArgCount/getArgName/getArgType). DO NOT EDIT.
"""

ROOT_CLASS = "CommandLineConfiguration"

TYPE_TOKENS = {
    "boolean": "Bool",
    "Boolean": "Bool",
    "int": "Int",
    "Integer": "Int",
    "long": "Long",
    "Long": "Long",
    "String": "Str",
    "File": "Str",
}
LIST_TYPES = {"List", "String[]"}
SIMPLE_TYPES = set(TYPE_TOKENS) | LIST_TYPES


class ScrapeError(Exception):
    """Unrecognized Java shape; generation aborts rather than guessing."""


def c2h(camel):
    """ConfigurationBuffer.c2h (ConfigurationBuffer.java:383-398)."""
    out = []
    for i, c in enumerate(camel):
        if c.isupper():
            if i != 0:
                out.append("-")
            out.append(c.lower())
        else:
            out.append(c)
    return "".join(out)


def split_top_level(text, sep=","):
    parts, depth, current, in_str = [], 0, [], False
    i = 0
    while i < len(text):
        c = text[i]
        if in_str:
            current.append(c)
            if c == "\\" and i + 1 < len(text):
                current.append(text[i + 1])
                i += 1
            elif c == '"':
                in_str = False
        elif c == '"':
            in_str = True
            current.append(c)
        elif c in "(<[{":
            depth += 1
            current.append(c)
        elif c in ")>]}":
            depth -= 1
            current.append(c)
        elif c == sep and depth == 0:
            parts.append("".join(current).strip())
            current = []
        else:
            current.append(c)
        i += 1
    if "".join(current).strip():
        parts.append("".join(current).strip())
    return [p for p in parts if p]


def matching(text, start, open_ch, close_ch):
    """Index of the close char matching the open char at `start`."""
    depth, in_str, i = 0, False, start
    while i < len(text):
        c = text[i]
        if in_str:
            if c == "\\":
                i += 1
            elif c == '"':
                in_str = False
        elif c == '"':
            in_str = True
        elif c == open_ch:
            depth += 1
        elif c == close_ch:
            depth -= 1
            if depth == 0:
                return i
        i += 1
    raise ScrapeError(f"unbalanced {open_ch!r} at offset {start}")


def string_literals(text):
    return re.findall(r'"((?:[^"\\]|\\.)*)"', text)


# --- getArgName override evaluation -------------------------------------
# Two get*Info() bodies in the tree override getArgName(int) instead of
# naming args in the ctor (Configuration.java:1500,
# RuntimeSharedLibrarySettingsConfiguration.java:283). The checked-in
# schema lists, for the one such var without ctor argnames
# (runtime-shared-library-path), the evaluated names for argnum
# 0..=10. This tiny interpreter covers the if/assignment arithmetic
# shape of those overrides and fails loudly on anything else.

ARGNAME_EVAL_BOUND = 11


def _tokenize_java(text):
    tokens, i = [], 0
    while i < len(text):
        c = text[i]
        if c.isspace():
            i += 1
        elif c == '"':
            j = i + 1
            chars = []
            while j < len(text) and text[j] != '"':
                if text[j] == "\\" and j + 1 < len(text):
                    chars.append(text[j + 1])
                    j += 2
                else:
                    chars.append(text[j])
                    j += 1
            tokens.append(("str", "".join(chars)))
            i = j + 1
        elif c.isdigit():
            j = i
            while j < len(text) and text[j].isdigit():
                j += 1
            tokens.append(("int", int(text[i:j])))
            i = j
        elif c.isalpha() or c == "_":
            j = i
            while j < len(text) and (text[j].isalnum() or text[j] == "_"):
                j += 1
            tokens.append(("id", text[i:j]))
            i = j
        elif text[i : i + 2] in ("==", "!="):
            tokens.append(("sym", text[i : i + 2]))
            i += 2
        elif c in "(){};=+-%*/":
            tokens.append(("sym", c))
            i += 1
        else:
            raise ScrapeError(f"getArgName override: unsupported character {c!r}")
    tokens.append(("eof", None))
    return tokens


class _ArgNameEval:
    def __init__(self, tokens):
        self.tokens = tokens
        self.pos = 0

    def peek(self):
        return self.tokens[self.pos]

    def take(self, kind=None, value=None):
        tok = self.tokens[self.pos]
        if kind is not None and tok[0] != kind:
            raise ScrapeError(f"getArgName override: expected {kind}, got {tok}")
        if value is not None and tok[1] != value:
            raise ScrapeError(f"getArgName override: expected {value!r}, got {tok}")
        self.pos += 1
        return tok

    def expr(self, env):
        value = self.additive(env)
        if self.peek()[1] in ("==", "!="):
            op = self.take()[1]
            rhs = self.additive(env)
            return value == rhs if op == "==" else value != rhs
        return value

    def additive(self, env):
        value = self.term(env)
        while self.peek()[1] in ("+", "-"):
            op = self.take()[1]
            rhs = self.term(env)
            value = value + rhs if op == "+" else value - rhs
        return value

    def term(self, env):
        value = self.factor(env)
        while self.peek()[1] in ("*", "/", "%"):
            op = self.take()[1]
            rhs = self.factor(env)
            value = {"*": value * rhs, "/": value // rhs, "%": value % rhs}[op]
        return value

    def factor(self, env):
        kind, value = self.peek()
        if value == "(":
            self.take()
            result = self.expr(env)
            self.take("sym", ")")
            return result
        if value == "-":
            self.take()
            return -self.factor(env)
        self.take()
        if kind == "int":
            return value
        if kind == "id" and value in env:
            return env[value]
        raise ScrapeError(f"getArgName override: unsupported operand {value!r}")

    def statement(self, env, result, active=True):
        kind, value = self.peek()
        if value == "{":
            self.take()
            while self.peek()[1] != "}":
                self.statement(env, result, active)
            self.take("sym", "}")
        elif value == "if":
            self.take()
            self.take("sym", "(")
            cond = self.expr(env)
            self.take("sym", ")")
            self.statement(env, result, active and bool(cond))
            if self.peek() == ("id", "else"):
                self.take()
                self.statement(env, result, active and not cond)
        elif value == "return":
            self.take()
            if self.peek() == ("id", "argName"):
                self.take()  # result already holds the assigned name
            elif self.peek()[0] == "str":
                val = self.take()[1]
                if active:
                    result[0] = val
            else:
                val = self.expr(env)
                if active:
                    result[0] = val
            self.take("sym", ";")
        elif value == "argnum":
            self.take()
            self.take("sym", "=")
            val = self.expr(env)
            if active:
                env["argnum"] = val
            self.take("sym", ";")
        elif value == "argName":
            self.take()
            self.take("sym", "=")
            if self.peek()[0] == "str":
                val = self.take()[1]
            else:
                val = self.expr(env)
            if active:
                result[0] = val
            self.take("sym", ";")
        elif value == "String":
            # declaration: String argName = null;
            self.take()
            self.take("id", "argName")
            self.take("sym", "=")
            if self.peek() == ("id", "null"):
                self.take()
                if active:
                    result[0] = None
            elif self.peek()[0] == "str":
                val = self.take()[1]
                if active:
                    result[0] = val
            else:
                raise ScrapeError("getArgName override: unsupported initializer")
            self.take("sym", ";")
        else:
            raise ScrapeError(f"getArgName override: unsupported statement near {value!r}")


def eval_argname_override(body_text):
    """Evaluated getArgName(0..=10) names from an override method body."""
    tokens = _tokenize_java(body_text)
    names = []
    for argnum in range(ARGNAME_EVAL_BOUND):
        parser = _ArgNameEval(tokens)
        parser.take("id", "public")
        parser.take("id", "String")
        parser.take("id", "getArgName")
        parser.take("sym", "(")
        parser.take("id", "int")
        parser.take("id", "argnum")
        parser.take("sym", ")")
        env = {"argnum": argnum}
        result = [None]
        parser.statement(env, result)
        if not isinstance(result[0], str):
            raise ScrapeError("getArgName override: no string result")
        names.append(result[0])
    return names


def blank_comments_strings(text):
    """Blank comments/string/char contents (offsets/newlines preserved).

    Brace and paren matching runs on the result so braces inside
    comments or literals cannot unbalance it; literal values are
    read back from the original text at the same offsets.
    """
    out = list(text)
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        nxt = text[i + 1] if i + 1 < n else ""
        if c == "/" and nxt == "/":
            while i < n and text[i] != "\n":
                out[i] = " "
                i += 1
        elif c == "/" and nxt == "*":
            end = text.find("*/", i + 2)
            end = n if end < 0 else end + 2
            for j in range(i, end):
                if text[j] != "\n":
                    out[j] = " "
            i = end
        elif c in "\"'":
            quote = c
            i += 1
            while i < n:
                if text[i] == "\\":
                    out[i] = " "
                    if i + 1 < n and text[i + 1] != "\n":
                        out[i + 1] = " "
                    i += 2
                    continue
                if text[i] == quote:
                    break
                if text[i] != "\n":
                    out[i] = " "
                i += 1
            i += 1
        else:
            i += 1
    return "".join(out)


def class_ranges(text):
    """(simple_name, parent, body_open, body_close) per class declaration."""
    ranges = []
    for m in re.finditer(r"\bclass\s+(\w+)\b([^{]*)\{", text):
        try:
            close = matching(text, m.end() - 1, "{", "}")
        except ScrapeError:
            continue
        parent_match = re.search(r"\bextends\s+([\w.]+)", m.group(2))
        parent = parent_match.group(1).rsplit(".", 1)[-1] if parent_match else None
        ranges.append((m.group(1), parent, m.end() - 1, close))
    return ranges


class JavaClass:
    """One class node (top-level or inner) scoped to its body range."""

    def __init__(self, relpath, text, clean, simple_name, parent, body_open, body_close, all_ranges):
        self.relpath = relpath
        self.text = text
        self.clean = clean
        self.simple_name = simple_name
        self.parent = parent
        self.body_open = body_open
        self.body_close = body_close
        nested = [
            (start, end)
            for _name, _parent, start, end in all_ranges
            if body_open < start and end < body_close
        ]
        self.methods = [
            method
            for method in self._parse_methods()
            if not any(start <= method["offset"] <= end for start, end in nested)
        ]

    def _parse_methods(self):
        methods = []
        pattern = re.compile(
            r"(public|protected)\s+(static\s+)?"
            r"([\w\[\]<>.]+(?:\s*<[^;{}]*>)?)\s+"
            r"(cfg\w+|get\w+)\s*\((.*?)\)\s*(?:throws[^{;]*)?\{",
            re.S,
        )
        # Blanked text: discovery is comment-faithful, matching
        # Java reflection semantics (commented-out setters are not
        # compiled, hence never registered). The two commented-out
        # setters in the checked-in schema are carried as explicit
        # baseline exceptions (scrape_schema_exceptions.json),
        # not rediscovered here — see load_exceptions().
        for m in pattern.finditer(self.clean, self.body_open, self.body_close):
            params = []
            for raw in split_top_level(m.group(5)):
                tokens = raw.split()
                if len(tokens) < 2:
                    continue
                ptype = " ".join(tokens[:-1]).removeprefix("final ").strip()
                params.append(ptype)
            methods.append(
                {
                    "name": m.group(4),
                    "return": m.group(3).strip(),
                    "static": bool(m.group(2)),
                    "params": params,
                    "line": self.clean.count("\n", 0, m.start()) + 1,
                    "offset": m.start(),
                    "body_start": m.end() - 1,
                }
            )
        return methods

    def scoped_text(self):
        return self.text[self.body_open : self.body_close + 1]

    def info_ctor_args(self, method):
        """Parsed `new [Advanced]ConfigurationInfo(...)` args of a get*Info body."""
        start = matching(self.text, method["body_start"], "{", "}")
        body = self.text[method["body_start"] : start + 1]
        m = re.search(r"new\s+(?:Advanced)?ConfigurationInfo\s*\(", body)
        if not m:
            raise ScrapeError(
                f"{self.relpath}:{method['line']} {method['name']}: "
                "no ConfigurationInfo construction in get*Info body"
            )
        open_paren = method["body_start"] + m.end() - 1
        close_paren = matching(self.text, open_paren, "(", ")")
        args_text = self.text[open_paren + 1 : close_paren]
        args = split_top_level(args_text)
        count, names = None, None
        for arg in args:
            if re.fullmatch(r"-?\d+", arg):
                count = int(arg)
            elif arg.startswith('"'):
                names = [string_literals(arg)[0]]
            elif "String[]" in arg:
                names = string_literals(arg)
            else:
                raise ScrapeError(
                    f"{self.relpath}:{method['line']} {method['name']}: "
                    f"unrecognized ConfigurationInfo arg {arg!r}"
                )
        if names is not None and count is None:
            count = len(names)
        if names is None:
            override = re.search(r"public\s+String\s+getArgName\s*\(", body)
            if override:
                brace = body.find("{", override.end())
                close = matching(body, brace, "{", "}")
                names = eval_argname_override(body[override.start() : close + 1])
        return count, names


class ClassIndex:
    """Simple-name -> JavaClass over the SDK tree (top-level + inner)."""

    def __init__(self, java_root):
        self.java_root = java_root
        self.nodes = {}
        self.parsed = {}
        for path in sorted(java_root.rglob("*.java")):
            rel = str(path.relative_to(java_root))
            text = path.read_text(errors="replace")
            clean = blank_comments_strings(text)
            ranges = class_ranges(clean)
            for name, parent, start, end in ranges:
                is_top = pathlib.Path(rel).stem == name
                # Top-level classes win; prefer flex2/ paths on collisions.
                current = self.nodes.get(name)
                if current is None or (is_top and not current[3]):
                    self.nodes[name] = (rel, text, clean, ranges, is_top, parent, start, end)
            self._remember_text(rel, text, ranges)

    def _remember_text(self, rel, text, ranges):
        self.parsed[rel] = (text, ranges)

    def get(self, simple_name):
        node = self.parsed.get(simple_name)
        if node is not None:
            return node
        entry = self.nodes.get(simple_name)
        if entry is None:
            raise ScrapeError(f"config class {simple_name} not found under {self.java_root}")
        rel, text, clean, ranges, _is_top, parent, start, end = entry
        cls = JavaClass(rel, text, clean, simple_name, parent, start, end, ranges)
        self.parsed[simple_name] = cls
        return cls

    def hierarchy(self, simple_name):
        chain, seen, current = [], set(), simple_name
        while current and current not in seen:
            seen.add(current)
            try:
                cls = self.get(current)
            except ScrapeError:
                if chain:
                    break  # external parent (e.g. java.util.Properties)
                raise
            chain.append(cls)
            current = cls.parent
        return chain

    def members(self, simple_name):
        """Most-derived-first methods by name (reflection getMethods view)."""
        merged = {}
        for cls in self.hierarchy(simple_name):
            for method in cls.methods:
                merged.setdefault(method["name"], (cls, method))
        return merged

    def find_info(self, declaring_simple_name, info_name):
        """get*Info on the declaring class hierarchy; (cls, method) or None."""
        for cls in self.hierarchy(declaring_simple_name):
            for method in cls.methods:
                if method["name"] == info_name and method["static"]:
                    return cls, method
        return None


def type_token(ptype):
    base = ptype.split("<", 1)[0].strip()
    token = TYPE_TOKENS.get(base)
    if token is None:
        raise ScrapeError(f"unsupported parameter type {ptype!r}")
    return token


def is_list_type(ptype):
    return ptype.split("<", 1)[0].strip() in LIST_TYPES or ptype == "String[]"


def value_object_fields(index, ptype):
    """Public fields of a value-object class (ConfigurationInfo.java:281-296)."""
    cls = index.get(ptype.rsplit(".", 1)[-1])
    fields = []
    for m in re.finditer(
        r"public\s+(?:final\s+)?([\w\[\]<>.]+)\s+(\w+)\s*(?:=[^;]*)?;",
        cls.scoped_text(),
    ):
        fields.append((m.group(2), m.group(1)))
    if not fields:
        raise ScrapeError(f"value-object class {ptype} has no public fields in {cls.relpath}")
    return fields


def derive_entry(index, cls, method, info):
    """(count, arg_names, arg_types) per ConfigurationInfo.setSetterMethod."""
    params = method["params"][1:]  # drop ConfigurationValue
    info_count, info_names = info if info else (None, None)
    where = f"{cls.relpath}:{method['line']} {method['name']}"
    if len(params) == 1 and is_list_type(params[0]):
        count = info_count if info_count is not None else -1
        names = info_names if info_names is not None else ["Str"]
        return count, names, ["Str"]
    if len(params) == 1 and params[0].split("<", 1)[0].strip() not in SIMPLE_TYPES:
        fields = value_object_fields(index, params[0])
        names = [c2h(name) for name, _t in fields]
        types = [type_token(t) for _n, t in fields]
        return len(fields), names, types
    types = [type_token(t) for t in params]
    count = len(types)
    if info_count is not None and info_count != count:
        raise ScrapeError(f"{where}: get*Info argcount {info_count} != setter params {count}")
    names = info_names if info_names is not None else list(types)
    return count, names, types


def walk(index, simple_name, basename, entries, children, seen):
    """loadCache walk; returns the subtree member count (0 = not a child)."""
    key = (simple_name, basename)
    if key in seen:
        return 0
    seen.add(key)
    count = 0
    for name, (cls, method) in index.members(simple_name).items():
        if name.startswith("cfg") and len(method["params"]) > 1 \
                and method["params"][0] == "ConfigurationValue":
            leaf = c2h(name[3:])
            fullname = f"{basename}.{leaf}" if basename else leaf
            info_method_name = "get" + name[3:] + "Info"
            found = index.find_info(cls.simple_name, info_method_name)
            info = None
            info_comment = ""
            if found is not None:
                info_cls, info_m = found
                if not info_m["static"]:
                    raise ScrapeError(
                        f"{info_cls.relpath}:{info_m['line']} {info_method_name} is not static"
                    )
                info = info_cls.info_ctor_args(info_m)
                info_comment = f" (getInfo {info_cls.relpath}:{info_m['line']})"
            arg_count, arg_names, arg_types = derive_entry(index, cls, method, info)
            entries[fullname] = (
                arg_count,
                arg_names,
                arg_types,
                f"// {cls.relpath}:{method['line']}{info_comment}",
            )
            count += 1
        elif name.startswith("get") and name.endswith("Configuration"):
            leaf = c2h(name[3:-len("Configuration")])
            fullname = f"{basename}.{leaf}" if basename else leaf
            child_count = walk(
                index, method["return"].rsplit(".", 1)[-1], fullname,
                entries, children, seen,
            )
            if child_count > 0:
                children[fullname] = f"{cls.relpath}:{method['line']}"
                count += 1
    return count


def rust_str(text):
    return json.dumps(text)


def format_entry(name, count, names, types, comment):
    rendered_names = ", ".join(rust_str(n) for n in names)
    rendered_types = ", ".join(rust_str(t) for t in types)
    one_line = f'    ({rust_str(name)}, {count}, &[{rendered_names}], &[{rendered_types}]),'
    return f"{one_line} {comment}"


def format_child(name, location):
    return f"    ({rust_str(name)}, {rust_str(location)}),"


def format_with_rustfmt(text):
    """Format via rustfmt (owns wrapping + trailing-comment alignment,
    exactly as for the checked-in file). Fails loudly without it."""
    tmp = tempfile.NamedTemporaryFile("w", suffix=".rs", delete=False)
    try:
        tmp.write(text)
        tmp.close()
        try:
            proc = subprocess.run(
                ["rustfmt", "--edition", "2021", tmp.name],
                capture_output=True, text=True, timeout=120,
            )
        except FileNotFoundError:
            raise ScrapeError(
                "rustfmt not found on PATH (rustup component add rustfmt); "
                "regeneration requires it"
            ) from None
        if proc.returncode != 0:
            raise ScrapeError(f"rustfmt failed: {proc.stderr.strip()}")
        return pathlib.Path(tmp.name).read_text(errors="replace")
    finally:
        pathlib.Path(tmp.name).unlink(missing_ok=True)


def collect_entries(java_root):
    """Live (comment-faithful) schema data: (entries, children)."""
    index = ClassIndex(java_root)
    entries, children = {}, {}
    walk(index, ROOT_CLASS, "", entries, children, set())
    return entries, children


def load_exceptions(path):
    """Baseline exceptions: name -> (count, names, types, comment, reason)."""
    try:
        data = json.loads(pathlib.Path(path).read_text(errors="replace"))
    except (OSError, json.JSONDecodeError) as error:
        raise ScrapeError(f"cannot load exceptions {path}: {error}") from error
    variables = data.get("variables")
    if not isinstance(variables, dict):
        raise ScrapeError(f"{path}: missing top-level 'variables' object")
    loaded = {}
    for name, spec in variables.items():
        try:
            loaded[name] = (
                int(spec["arg_count"]),
                [str(item) for item in spec["arg_names"]],
                [str(item) for item in spec["arg_types"]],
                str(spec["comment"]),
                str(spec["reason"]),
            )
        except (KeyError, TypeError, ValueError) as error:
            raise ScrapeError(f"{path}: malformed exception for {name!r}: {error}") from error
    return loaded


def merge_exceptions(entries, exceptions):
    """Re-insert baseline exceptions; fail if one became live-derivable."""
    merged = dict(entries)
    for name, (count, names, types, comment, _reason) in exceptions.items():
        if name in merged:
            raise ScrapeError(
                f"baseline exception {name!r} is now derivable from live Java; "
                "remove it from the exceptions manifest"
            )
        merged[name] = (count, names, types, comment)
    return merged


def render_entries(entries, children):
    lines = [HEADER.rstrip("\n"), "pub(crate) const SCHEMA: &[(&str, i32, &[&str], &[&str])] = &["]
    for name in sorted(entries):
        count, names, types, comment = entries[name]
        lines.append(format_entry(name, count, names, types, comment))
    lines.append("];")
    lines.append("")
    lines.append("pub(crate) const CHILD_CONFIGS: &[(&str, &str)] = &[")
    for name in sorted(children):
        lines.append(format_child(name, children[name]))
    lines.append("];")
    return "\n".join(lines) + "\n"


def parse_schema_entries(text):
    """Data-level parse of a formatted schema file.

    Returns (entries, children): entries maps name ->
    (count, names-tuple, types-tuple, comment); children maps
    name -> location string. Used to diff checked-in vs live
    data for the transparent discrepancy report.
    """
    schema_part = text.split("pub(crate) const SCHEMA", 1)[1].split("];", 1)[0]
    child_part = text.split("pub(crate) const CHILD_CONFIGS", 1)[1].split("];", 1)[0]
    entries = {}
    entry_re = re.compile(
        r'\(\s*"((?:[^"\\]|\\.)*)",\s*(-?\d+),\s*&\[([^\]]*)\],\s*'
        r"&\[([^\]]*)\]\s*,?\s*\)\s*,\s*(//[^\n]*)",
        re.S,
    )
    for name, count, names, types, comment in entry_re.findall(schema_part):
        entries[name] = (
            int(count),
            tuple(string_literals(names)),
            tuple(string_literals(types)),
            comment.strip(),
        )
    children = {}
    for name, location in re.findall(r'\(\s*"([^"]+)",\s*"([^"]+)"\s*,?\s*\)', child_part):
        children[name] = location
    return entries, children


def discrepancy_report(live_entries, checked_entries, exceptions):
    """(problems, retained) comparing live scrape vs checked-in data.

    retained: exception names present in checked-in but not live,
    with tuples exactly matching the manifest. problems: every
    other divergence (must be empty for --check to pass).
    """
    live_entries = {
        name: (count, tuple(names), tuple(types), comment)
        for name, (count, names, types, comment) in live_entries.items()
    }
    problems = []
    retained = []
    checked_only = sorted(set(checked_entries) - set(live_entries))
    for name in checked_only:
        if name not in exceptions:
            problems.append(f"checked-in entry {name!r} is not live-derivable and not in the exceptions manifest")
            continue
        count, names, types, comment, _reason = exceptions[name]
        expected = (count, tuple(names), tuple(types), comment)
        if checked_entries[name] == expected:
            retained.append(name)
        else:
            problems.append(
                f"baseline exception {name!r} does not match the manifest: "
                f"checked-in={checked_entries[name]!r} manifest={expected!r}"
            )
    for name in sorted(exceptions):
        if name not in checked_only and name not in live_entries:
            problems.append(f"baseline exception {name!r} is missing from the checked-in schema")
    for name in sorted(set(live_entries) - set(checked_entries)):
        problems.append(f"live entry {name!r} is missing from the checked-in schema (regenerate)")
    for name in sorted(set(live_entries) & set(checked_entries)):
        if live_entries[name] != checked_entries[name]:
            problems.append(f"entry {name!r} differs: live={live_entries[name]!r} checked-in={checked_entries[name]!r}")
    return problems, retained


def generate(java_root, exceptions=None):
    entries, children = collect_entries(java_root)
    if exceptions:
        entries = merge_exceptions(entries, exceptions)
    return render_entries(entries, children)


def default_sdk_src(repo_root):
    env_src = os.environ.get("FLEX_SDK_JAVA_SRC")
    candidates = []
    if env_src:
        candidates.append(pathlib.Path(env_src))
    candidates.append(repo_root / "apache-flex-sdk-4.16.1-src/modules/compiler/src/java")
    for candidate in candidates:
        if candidate.is_dir():
            return candidate
    return candidates[-1]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk-src", type=pathlib.Path, help="Java source root (flex2/...)")
    parser.add_argument("--output", type=pathlib.Path, help="output .rs (default: checked-in file)")
    parser.add_argument("--exceptions", type=pathlib.Path, help="baseline exceptions JSON (default: tools/scrape_schema_exceptions.json)")
    parser.add_argument("--check", action="store_true", help="exit 1 on unexplained drift vs checked-in file")
    args = parser.parse_args(argv)
    repo_root = pathlib.Path(__file__).resolve().parent.parent
    output = args.output or repo_root / "crates/flex-config/src/strict/schema.generated.rs"
    exceptions_path = args.exceptions or (pathlib.Path(__file__).resolve().parent / "scrape_schema_exceptions.json")
    sdk_src = args.sdk_src or default_sdk_src(repo_root)
    if not sdk_src.is_dir():
        print(f"error: Java sources not found at {sdk_src} (pass --sdk-src)", file=sys.stderr)
        return 2
    try:
        exceptions = load_exceptions(exceptions_path) if pathlib.Path(exceptions_path).exists() else {}
        live_entries, live_children = collect_entries(sdk_src)
        merged = merge_exceptions(live_entries, exceptions)
        generated = format_with_rustfmt(render_entries(merged, live_children))
    except ScrapeError as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    if args.check:
        current = output.read_text(errors="replace") if output.exists() else ""
        problems = []
        retained = []
        try:
            checked_entries, checked_children = parse_schema_entries(current)
            problems, retained = discrepancy_report(live_entries, checked_entries, exceptions)
            if checked_children != live_children:
                problems.append(
                    f"child configs differ: live={sorted(live_children)} checked-in={sorted(checked_children)}"
                )
        except (IndexError, ValueError) as error:
            problems.append(f"cannot parse checked-in schema: {error}")
        for name in retained:
            print(f"baseline exception retained (not Java-live): {name} — {exceptions[name][4]}")
        if current == generated and not problems:
            print(f"ok: {output} matches regenerated schema ({len(retained)} baseline exception(s) disclosed above)")
            return 0
        if current != generated:
            diff = difflib.unified_diff(
                current.splitlines(keepends=True),
                generated.splitlines(keepends=True),
                fromfile=str(output),
                tofile="regenerated",
            )
            sys.stdout.writelines(list(diff)[:200])
        for problem in problems:
            print(f"error: {problem}", file=sys.stderr)
        print("error: schema drift — regenerate with tools/scrape_schema.py", file=sys.stderr)
        return 1
    output.write_text(generated)
    print(f"wrote {output} from {sdk_src} ({len(exceptions)} baseline exception(s) merged)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
