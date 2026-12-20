# acompc — AIR component (library) compiler

Cargo binary: `ashworks-compat` (multicall; invoked as `acompc` via its link or the explicit `ashworks-compat acompc` form). This is `compc` with the AIR
configuration preset: it injects `+configname=air`, so the compiler
loads `${flexlib}/air-config.xml` instead of `flex-config.xml`. A
user-supplied configname wins, mirroring the Java launcher
(`exec compc +configname=air "$@"`).

## Synopsis

```sh
acompc [configuration options]
```

All `compc` options and requirements apply (see
[compc](compc.md)): `-output` is required, and at least one input
kind must be specified.

## Help and version

Verified behaviour of this build, same as `compc`:

- `acompc --help`, `acompc -help`, `acompc -help syntax`, and
  `acompc -help list` print only the four-line `Apache Flex compc`
  banner and exit 0.
- `acompc -version` prints the version banner and exits 0.

For the option surface, see `ashworks library --help` as described on
the [compc](compc.md) page.

## Requirements

Like [amxmlc](amxmlc.md), the `air` preset needs
`{airHome}/frameworks/libs/air/airglobal.swc` from an Adobe AIR SDK
(`AIR_HOME` environment variable, or `env.properties`). It is not
part of the Apache Flex binary SDK.

**Planned / unverified:** building a library against real AIR APIs
was not verified for this book (no AIR SDK on the verification
machine). The configuration-preset behaviour above follows the
launcher injection this binary implements.

## Example shape

```sh
export AIR_HOME=/path/to/AdobeAIRSDK
acompc --flexlib "$FLEX_HOME/frameworks" \
       -source-path . -include-classes Greeter -output airlib.swc
```
