# asdoc — ASDoc documentation generator

Cargo binary: `ashworks-compat` (multicall; invoked as `asdoc` via its link or the explicit `ashworks-compat asdoc` form). Generates HTML API documentation from AS3
sources, using the Java configuration interface (`-doc-sources=…`,
exiting via `-help`/`-version` before config loading).

## Help and version

Verified (exit 0):

```sh
asdoc -help syntax   # usage: asdoc has no default variable; bare args rejected
asdoc -help list     # basic configuration variables
asdoc -version       # Version 4.16.1 build 20171115
```

`-help list` (verified) includes `-doc-classes`, `-doc-namespaces`,
`-doc-sources`, `-exclude-classes`, `-exclude-sources`,
`-examples-path`, `-footer`, `-left-frameset-width`, `-lenient`,
`-load-config`, `-main-title`, `-output`, `-package-description-file`,
`-templates-path`, `-window-title`, plus the inherited
`-compiler.source-path`, `-compiler.library-path`, and
`-compiler.external-library-path` variables.

## Verified example

```sh
asdoc +flexlib="$FLEX_HOME/frameworks" \
      -doc-sources Greeter.as -output asdoc-out
```

(`Greeter.as` is the framework-free class from the
[Quickstart](../quickstart.md).) Executed against the built binary:
exit 0, with

```text
Loading configuration file …/frameworks/flex-config.xml
Documentation was created in <absolute output path>/
```

The output directory (verified contents) contains `index.html`,
`class-summary.html`, `package-summary.html`, `package-detail.html`,
one HTML page per documented class (`Greeter.html`),
`toplevel.xml`, and `asdoc-model.json`. `-output` defaults to
`asdoc-output`; `-templates-path` defaults from the flexlib
(`<flexlib>/asdoc/templates`).

## Caveat: framework types

`asdoc` does not auto-load the flexlib framework SWCs. Verified:
documenting a `Sprite` subclass (`Hello.as` from the Quickstart)
fails with `The definition of base class Sprite was not found`
(exit 1). Pass `-compiler.external-library-path` (for example the
playerglobal SWC) or `-compiler.library-path` for framework
libraries when documenting code that references them:

```sh
asdoc +flexlib="$FLEX_HOME/frameworks" \
      -doc-sources Hello.as \
      -compiler.external-library-path "$FLEX_HOME/frameworks/libs/player/27.0/playerglobal.swc" \
      -output asdoc-out
```

Verified: with the `-compiler.external-library-path` form above the
same `Hello.as` documents successfully (exit 0,
`Documentation was created in …/asdoc-out3/`, with `Hello.html`
among the outputs).
