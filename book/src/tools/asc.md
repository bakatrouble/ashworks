# asc — ActionScript 3 compiler for AVM+

Cargo binary: `ashworks-compat` (multicall; invoked as `asc` via its link or the explicit `ashworks-compat asc` form). This is the low-level AVM+ ActionScript
compiler (the `macromedia.asc` surface), not the Flex application
compiler — prefer [mxmlc](mxmlc.md) for building applications.

## Synopsis

Verified from `asc -h` (prints usage to stdout, exit 1):

```text
asc {-AS3|-ES|-d|-f|-h|-i|-import <filename>|-in <filename>|-m|-p}* filespec
  -AS3        AS3 class-based object model (better errors/performance)
  -ES         ECMAScript prototype object model
  -d          emit debug info
  -f          print flow graph to stdout
  -h          print the usage message
  -i          write intermediate code to .il
  -import f   make packages in file f available for import
  -in f       include file f (repeatable)
  -m          write avm+ assembly to .il
  -p          write parse tree to .p
  -md         emit metadata
  -warnings   warn on common mistakes
  -strict     undeclared access is an error
  -swf classname,width,height[,fps] = emit a SWF
  -language   output language {EN|FR|DE|IT|ES|JP|KR|CN|TW}
  -optimize   optimized abc
  -config ns::name=value, -use <namespace>, -avmtarget <n>
```

## Verified behaviour

```sh
asc -h
```

prints the banner (`ActionScript 3.0 for AVM+`, version 1.0 build
20171115) and the usage above, and exits 1.

Compiling application code needs the AVM builtins available via
`-import` (an ABC import, not a `.swc`): verified that
`asc -AS3 -swf Hello,550,400 Hello.as` on a `Sprite` subclass fails
with

```text
[Compiler] Error #1017: The definition of base class Sprite was not found.
1 error found
```

on stderr. Treat `asc` as a component for embedding, testing the
frontend, and inspecting parse/flow-graph output (`-p`, `-f`),
rather than as a standalone application builder; use `mxmlc` or
`ashworks build` for that. Note the observed exit code for the failure
above was 0 in this build — check stderr/output files, not just the
exit code, when scripting around `asc`.

**Planned / unverified:** producing a runnable SWF end-to-end with
`asc -swf` plus a builtins import was not verified for this book.
