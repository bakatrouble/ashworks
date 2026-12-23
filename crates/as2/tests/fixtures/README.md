# flex-as2 test fixtures (derived Rascal material)

Everything under this directory is derived from Rascal 0.3.6
(github.com/Dinnerbone/rascal, commit
`3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`),
Copyright (c) 2025 Nathan Adams, licensed under the Apache License,
Version 2.0 (see the repository root `LICENSE` and `NOTICE`,
"Rascal" entry;).

- `samples/as2/`, `samples/as2_classes/`, `samples/as2_errors/` —
  upstream Rascal sample sources, copied verbatim. Note
  `samples/as2/regressions/README.md` upstream: those fixtures are
  "copy pasted files from various places (likely ruffle)".
- `rascal-oracle/lexer/`, `rascal-oracle/ast/` — Debug-format dumps
  of the upstream winnow lexer's token streams and parser ASTs for
  every `samples/as2/**/*.as` and `samples/as2_classes/**/*.as`
  file, generated 2026-12-19 by a temporary test in the Rascal
  clone (paths mirror the sample tree). These are the parity
  oracle for the logos+chumsky rewrite: the new lexer/parser must
  reproduce them exactly.
- `rascal-oracle/hir/` — Debug-format dumps of upstream
  `ProgramBuilder::build()` results (post-resolver, post-optimize
  HIR `Program`) for the same sample sets (classes via top-level
  `samples/as2_classes/*.as` glob, as upstream's test), generated
  the same way. `rascal-oracle/errors/` — upstream resolver error
  message lists for every `samples/as2_errors/**/*.as` file.
- `rascal-oracle/bytecode/` — Debug-format dumps of upstream
  `CompiledProgram` initializer + extra-module action streams
  for the same sample sets (generated the same way).
- `rascal-swf/*.swf` — SWF files produced by the upstream Rascal
  0.3.6 CLI for a few representative samples; the structural
  comparison oracle for our swf-0.5 emission (tag-for-tag via
  the `swf` 0.5 parser, which parses both sides).
- Upstream `samples/as2_pcode/` (`.pcode` text fixtures) is
  deliberately not ported: the port keeps only the internal
  `Action` IR (decision, design §10 Q6).
- Divergence (2026-12-23): `rascal-oracle/ast/samples/as2/inline_pcode.txt`
  and `rascal-oracle/hir/samples/as2/inline_pcode.txt` are regenerated
  from this port, not Rascal: `InlinePCode` now carries structured
  `genco-lang-avmasm` instruction items instead of the raw block
  string, so the Debug dumps differ in that one payload (all other
  samples remain byte-identical Rascal oracle).
