# Quickstart

You need the tools built (see [Install and build](install.md)) and a
Flex framework directory. In the examples below, `mxmlc` means the
`ashworks-compat` multicall binary invoked as `mxmlc` (through its
`mxmlc` link — see `ashworks-compat install-links` — or explicitly
as `ashworks-compat mxmlc`), and `compc` likewise; `FLEX_HOME` is the
root of a Flex SDK 4.16.1 installation, so the framework directory
is `$FLEX_HOME/frameworks`.

## 1. Hello world in ActionScript 3

Create `Hello.as`:

```as3
package {
    import flash.display.Sprite;
    public class Hello extends Sprite {
        public function Hello() { trace("hello"); }
    }
}
```

Compile it:

```sh
mxmlc --flexlib "$FLEX_HOME/frameworks" -output Hello.swf Hello.as
```

Verified output (paths and byte count are from the run machine):

```text
Loading configuration file /path/to/apache-flex-sdk-4.16.1-bin/frameworks/flex-config.xml
/tmp/.../Hello.swf (550 bytes)
```

Exit code is 0 on success. The `Loading configuration file …` line
reports which `flex-config.xml` was loaded; the second line reports
the output path and its size.

Inspect the result:

```sh
swf-inspect dump Hello.swf
abc-verify Hello.swf
ffdec check Hello.swf
```

Verified outputs include `tags: 10` and one ABC unit from
`swf-inspect dump`, `findings: 0` from `abc-verify`, and
`check: ok file=Hello.swf bytes=550 bodies=3 failures=0 warnings=0`
from `ffdec check` (byte counts vary by build).

## 2. An MXML application

Create `Main.mxml`:

```xml
<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"
               xmlns:s="library://ns.adobe.com/flex/spark">
    <s:Label text="Hello from MXML"/>
</s:Application>
```

Compile it the same way:

```sh
mxmlc --flexlib "$FLEX_HOME/frameworks" -output Main.swf Main.mxml
```

Verified: exit 0, and the output is the same two-line shape as
above (`Loading configuration file …`, then the `.swf` path and its
size). MXML pulls in the Spark framework, so this output is much
larger than the plain AS3 hello world.

## 3. A library (SWC)

Create `Greeter.as`:

```as3
package {
    public class Greeter {
        public static function greeting():String { return "hi"; }
    }
}
```

Build a component library with `compc`:

```sh
compc --flexlib "$FLEX_HOME/frameworks" \
      -source-path . -include-classes Greeter -output lib.swc
```

Verified: exit 0, `Loading configuration file …`, then the
`lib.swc` path and size. `-source-path` says where sources live and
`-include-classes` names the classes to compile into the library.

## 4. The modern `flex` command

`flex build` runs the same compile pipeline as `mxmlc`:

```sh
flex build --flexlib "$FLEX_HOME/frameworks" --output HelloFlex.swf Hello.as
flex check --flexlib "$FLEX_HOME/frameworks" Hello.as
flex library --flexlib "$FLEX_HOME/frameworks" \
             --source-path . --include-classes Greeter --output lib2.swc
```

Verified: `flex build` and `flex library` print the same
`Loading configuration file …` + output-path lines and exit 0;
`flex check` prints only the `Loading configuration file …` line,
writes no output, and exits 0. See [flex](tools/flex.md) for
`flex.toml` projects, `dump-config`, `convert-config`, and shell
completions.
