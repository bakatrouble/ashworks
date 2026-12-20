# amxmlc — AIR application compiler

Cargo binary: `ashworks-compat` (multicall; invoked as `amxmlc` via its link or the explicit `ashworks-compat amxmlc` form). This is `mxmlc` with the AIR
configuration preset: it injects `+configname=air`, so the compiler
loads `${flexlib}/air-config.xml` instead of `flex-config.xml`. A
user-supplied configname later in the command line wins.

## Synopsis

```sh
amxmlc [configuration options] [default arguments]
```

All `mxmlc` options apply (see [mxmlc](mxmlc.md)); the only
difference is the preset. The Java launcher does exactly
`exec mxmlc +configname=air "$@"`, and this binary mirrors that
injection.

## Help

Verified against the built binary: `amxmlc --help`,
`amxmlc -help syntax`, and `amxmlc -help list` print the same help
text as `mxmlc` (exit 0).

## Requirements

The `air` preset references `{airHome}/frameworks/libs/air/airglobal.swc`
as an external (compile-against) library. That file ships with the
Adobe AIR SDK, not with the Apache Flex binary SDK: a Flex-only
install has `airframework.swc` / `airspark.swc` under `libs/air/`
but no `airglobal.swc` (verified by listing the bin SDK). Set
`AIR_HOME` to an AIR SDK installation (or a tree providing
`frameworks/libs/air/airglobal.swc`) before compiling AIR targets;
`{airHome}` expands from `env.properties`, then the `AIR_HOME`
environment variable.

**Planned / unverified:** compiling a program that uses real AIR
APIs (`flash.filesystem.File`, windowed applications, …) requires a
real AIR SDK and was not verified for this book; neither was running
the output (that needs an AIR runtime). Packaging into `.air` or
native installers is the separate Adobe `adt` tool and is out of
scope — the Flex compilers only ever produced the SWF.

## Example shape

```sh
export AIR_HOME=/path/to/AdobeAIRSDK
amxmlc --flexlib "$FLEX_HOME/frameworks" -output HelloAir.swf Hello.as
```

Verified with a Flex-only SDK (no `airglobal.swc`): the preset loads
(`Loading configuration file …/frameworks/air-config.xml`), then the
compile fails with exit 1:

```text
…/frameworks/air-config.xml(64): Error: unable to open '…/frameworks/libs/air/airglobal.swc'
```

That error is the expected result until `AIR_HOME` points at a tree
that provides `airglobal.swc`.
