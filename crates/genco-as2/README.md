# AS2 Genco generation

`genco-as2` builds ActionScript 2.0 source (and the AS1 timeline-script
subset of it) with Genco tokens. It is a generator, not a parser or
validator: identifier names, modifiers, types, operators and other source
fragments supplied by callers must be valid in their context. Use Genco's
`quoted` for string values instead of embedding untrusted text as source.

The public modules mirror `genco-as3` (`root`, `declarations`,
`expressions`, `statements`) and cover the surface FFDec emits for
AVM1/AS1/AS2 actions; see `docs/workflow/genco-as2.md` for the full census,
the formatting-option adaptations, and the AS1 subset decision:

- AS2 classes (`class`, `interface`, intrinsic classes) and dynamic
  prototype-style classes (`_global.Foo = function() {}`,
  `Foo.prototype.m = function() {}`), functions (including
  `function get`/`function set`), `var` declarations.
- `#initclip`/`#endinitclip`, `#strict`, and `#include` directives.
- Blocks, conditionals, loops (`for`, `for in`, `for each in`, `while`,
  `do`/`while`), `switch`, `try`/`catch`/`finally`, `tellTarget`,
  `ifFrameLoaded`, `with`, labels, `break`/`continue`, `return`, `throw`.
- Calls and construction, arrays, objects, member/index access, binary,
  prefix/postfix, conditional and comma expressions, assignments
  (including compound forms), `delete`, and the `undefined`/`null`
  literal items.

AS1 output is the restricted subset without class/prototype syntax:
timeline scripts built from the statement/expression items plus
`CallItem` timeline verbs (`gotoAndStop`, `tellTarget` targets as quoted
paths, `fscommand`, `getURL`, ...). No separate AS1 emitter surface exists;
see the census doc.

Helpers do not prove identifier validity, assignability, or that a
generated program type-checks. Group a compound call callee explicitly;
group an object or function literal when used as a statement.

`FormatOptions` carries the `genco-as3` options that have an AS2-relevant
effect, with the same Royale-derived names and defaults (including the
spaced type-colon default). AS3-only options are omitted, not carried
inert: `insert_space_meta_attributes`, `indent_package_contents`, and
`max_preserve_new_lines` do not exist here (see the census doc); the
`#initclip` body always indents by the standard block rule. Use
`FormatOptions::format` / `format_file` to supply both the language options
and the matching Genco indentation configuration.

The integration tests feed generated fragments to the AS3 parser
(`asc-frontend`) where the AS2 subset parses there, and assert emitted
text shape otherwise; each such test says so.
