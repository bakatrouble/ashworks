# Attributions

ashworks stands on other people's work. It is not affiliated with or
endorsed by any of the projects below. The full notices are in the
`NOTICE` file at the root of the repository.

## Apache Flex SDK

The compilers and tools are a port of the Apache Flex SDK 4.16.1 and
reproduce its behavior, message catalogs and generated-code shapes.
The localized message catalogs under `crates/flex-localization/catalog`
are copied from the SDK sources.

- Apache Flex, Copyright 2012-2017 The Apache Software Foundation
  (Apache License 2.0).
- The original code, known as Adobe Flex, is Copyright 2003-2012
  Adobe Systems Incorporated.
- The `asc` compiler contains code written by Jeff Dyer, Copyright
  Mountain View Compiler Company (1998-2003).

## FFDec (JPEXS Free Flash Decompiler)

The decompiler stack (`ffdec-lib`, the `ash-decompiler` CLI and
`ash-transplant`) is a port of the `ffdec_lib` library from the JPEXS
Free Flash Decompiler (FFDec). Because of that, these crates are
licensed LGPL-3.0-or-later, not Apache-2.0. Many files cite the Java
source they port.

## Rascal

The `flex-as2` crate (ActionScript 2 parser, resolver, intermediate
representation, AVM1 code generation and SWF emission) is derived
from Rascal 0.3.6 by Nathan Adams (github.com/Dinnerbone/rascal),
Copyright (c) 2025 Nathan Adams, used under the Apache License 2.0.
The lexer and parser are rewritten on `logos` and `chumsky`; the rest
follows Rascal closely. Per-file headers mark the derived files as
modified, and some test fixtures come from other upstream projects
(see `crates/flex-as2/tests/fixtures/README.md`).
