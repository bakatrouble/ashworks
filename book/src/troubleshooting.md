# Troubleshooting and FAQ

Every symptom below was reproduced against the built binaries;
the quoted message is the verified output shape.

**`Error: cannot write '…/out/Hello.swf': No such file or directory`**
Output directories are not created for compiled files. Create the
directory first (`mkdir -p out`), as in the
[ashworks](tools/ashworks.md) — the modern CLI project example. (`ash-decompiler --output` does
create its directory.)

**`Error: unable to open '…/frameworks/libs/air/airglobal.swc'`**
You are using the `air` preset (`amxmlc`/`acompc`/`+configname=air`)
without an AIR SDK. `airglobal.swc` ships with Adobe AIR, not with
the Apache Flex binary SDK. Set `AIR_HOME` to an AIR SDK tree
providing `frameworks/libs/air/airglobal.swc`, or compile with the
`ashworks` preset.

**`The definition of base class Sprite was not found` (asdoc)**
`asdoc` does not auto-load flexlib SWCs. Add
`-compiler.external-library-path …/playerglobal.swc` (verified
fix). The same message from `asc` means the AVM builtins import is
missing; build applications with `mxmlc` instead.

**`ashworks verify` with no files exits 2**
It prints `usage: ashworks verify <file.swf>...` to stderr. Run
`ashworks verify <file.swf>...` (or `ashworks verify --help` for the
findings format and exit codes).

**`compc --help` prints almost nothing**
Verified: this build prints only the banner for `-help`/`--help`.
Use `ashworks library --help` for the generated option list.

**Wrong `flex-config.xml` is loaded**
The `Loading configuration file …` line on stdout names the file
actually used. Check `--flexlib` first, then `$FLEX_HOME` (the
flexlib is `$FLEX_HOME/frameworks` — the segment is appended for
you), then `--configname`/`--load-config`. See
[Configuration](configuration.md).

**`ash-decompiler decompile --deobfuscate` → `unexpected argument`**
Use `--deobfuscate` or `--deobfuscate=<level>` (equals sign
required for a value); see the [ash-decompiler](tools/ash-decompiler.md) page.

**`ashworks font` refuses a TrueType font with `-4`**
DefineFont4 (CFF) needs CFF outlines. Re-run with `-3` to embed
as DefineFont3 (verified).

**`copylocale` prints per-project `Error: Directory … does not exist` but exits 0**
Its arguments are locale names, resolved under
`$FLEX_HOME/frameworks/projects/*/bundles/`. A misspelled source
locale produces those errors and copies nothing; exit 0 is the
tool's contract for handled paths.

**`ashworks-lsp --help` exits 1 silently**
It is a stdio LSP server, not a CLI: launch it from an editor/LSP
client (see [ashworks-lsp](tools/ashworks-lsp.md)).

**`fdb --help` → `Unknown command-line argument: --help`**
`fdb` is interactive; type `help` at the `(fdb)` prompt instead.
