# AS3 Genco generation

`genco-as3` builds ActionScript source with Genco tokens. It is a generator,
not a parser or validator: identifier names, modifiers, types, operators, raw
markup and other source fragments supplied by callers must be valid in their
context. Use Genco's `quoted` for AS3 string values instead of embedding
untrusted text as source.

The public modules cover the surface forms represented by the workspace AS3
parser:

- Packages and imports; classes, interfaces, inheritance, functions,
  accessors, anonymous functions, parameters, variables, constants, metadata,
  namespaces, includes and use directives.
- Blocks, expression statements, conditionals, loops, switch, try/catch/finally,
  return, throw, labels, break, continue, `with`, super calls and default XML
  namespaces.
- Calls and construction; arrays, objects, vectors, regular expressions,
  function literals, member and indexed access, operators, type tests,
  conditional and comma expressions, namespace-qualified names and E4X
  selectors, filters and literals.

The generic [`Tokens`](src/lib.rs) and `block` are escape hatches for surface
syntax not given its own helper. For example, names and parameter defaults
may already contain AS3 syntax. Helpers do not prove identifier validity,
assignability, modifier legality, XML well-formedness, or that a generated
program type-checks. `try_` requires a catch or finally, and switch callers
must supply no more than one default case.

The generators return token streams containing construct-specific Genco custom
language items (for example `ClassItem`, `BinaryItem` and `IfItem`). Items own
their operands and raw fragments and build their formatting tokens when
rendered; they can also be interpolated directly in `quote!`. They are not a
validated AS3 AST. Formatting nested streams shares the enclosing formatter
state. Each item provides a `new` constructor returning the item and a
`tokens` constructor returning a token stream wrapping it.

`helpers::BinaryItem::tokens` groups operands. Increment/decrement operands must be
assignable. Group a compound call callee explicitly; group an object or
function literal when used as a statement. E4X markup fragments are trusted;
use `helpers::XmlTextItem::tokens` for literal text with escaped braces. The separate
`genco-xml` crate provides XML text, attribute and element construction.

The integration tests feed generated programs to both AS3 parsers and check
operator families and string escaping. The AS3 parsers themselves implement
the workspace's supported subset, so their acceptance is not a proof of
complete ActionScript language conformance or runtime behavior.

## Formatting options

`FormatOptions` exposes Apache Royale's AS3 formatter settings and is the
`As3` Genco language configuration. Defaults use four-space indentation,
opening braces on the header line, and `else`/`catch`/`finally` after the
closing brace; all other applicable defaults follow Royale. Option names map
to Royale's kebab-case fields in snake_case.

Use `FormatOptions::format` or `FormatOptions::format_file` to supply both
the language options and the matching Genco indentation configuration:

```rust
# use genco::quote;
# use genco_lang_as3::{FormatOptions, helpers};
let branch = helpers::IfItem::tokens(
    &quote!(ready),
    &helpers::ReturnItem::tokens(Some(&quote!(1))),
    None,
);
let options = FormatOptions {
    insert_spaces: false,
    open_brace_new_line: true,
    ..FormatOptions::default()
};
let source = options.format_file(&branch)?;
assert!(source.starts_with("if (ready)\n{\n\treturn 1;"));
# Ok::<(), genco::fmt::Error>(())
```
