//! `bench-suite`: benchmark fixtures and path resolution for the
//! criterion benches in `benches/` (ASC parse, AS3 lowering, ABC emit,
//! ABC merge, SWC read, linker link, MXML parse/codegen) and the
//! end-to-end harness in `scripts/run.sh`.
//!
//! The fixture sources below are deliberately self-contained (no SDK
//! checkout, no network): every bench runs hermetically, and the SWC
//! bench additionally uses the real `framework.swc` from `$FLEX_HOME`
//! when present (see `benches/swc_read.rs`).

use std::path::PathBuf;

/// Medium ActionScript fixture: package + imports, an interface, a
/// class with metadata, typed members, accessors, control flow, a
/// closure, collection literals, and an E4X literal. Sized to exercise
/// the parser, lowering, emitter, and merger without a corpus file.
pub const AS3_MEDIUM: &str = r#"package bench.example {
import flash.display.Sprite;
import flash.events.Event;
import flash.utils.Dictionary;

public interface Named {
    function get displayName():String;
}

[Bindable]
public class Card extends Sprite implements Named {
    public static const MAX_ITEMS:int = 64;
    public var title:String = "untitled";
    public var count:int;
    private var secret:String;
    protected var items:Vector.<String>;
    public var config:XML = <item label="hi"><child n="1"/></item>;
    private var table:Dictionary = new Dictionary();
    private var callback:Function;

    public function Card(titleText:String = "card") {
        super();
        title = titleText;
        items = new Vector.<String>();
        secret = "s3cr3t";
    }

    public function get displayName():String {
        return title;
    }

    public function set displayName(value:String):void {
        title = value;
    }

    public function addItem(label:String):void {
        if (items.length >= MAX_ITEMS) {
            return;
        }
        items.push(label);
        table[label] = items.length;
        dispatchEvent(new Event(Event.CHANGE));
    }

    public function describe(prefix:String = "item"):String {
        var add = function(a:int, b:int):int {
            return a + b;
        };
        var total:int = add(items.length, count);
        var parts:Array = [prefix, title, String(total)];
        var seen:Object = { first: parts[0], n: parts.length };
        switch (seen.n) {
            case 0:
                return "empty";
            default:
                break;
        }
        try {
            for (var i:int = 0; i < items.length; i++) {
                trace(prefix, i, items[i]);
            }
        } catch (err:Error) {
            trace("failed", err.message);
            throw err;
        }
        return parts.join(":");
    }

    public function reset():void {
        items.length = 0;
        callback = null;
    }
}
}
"#;

/// Second ActionScript fixture (distinct package/class) so merge and
/// linker benches combine non-identical ABC images.
pub const AS3_SECOND: &str = r#"package bench.other {
import flash.display.DisplayObjectContainer;

public class Shell extends DisplayObjectContainer {
    public var widthPx:Number = 800;
    private var ready:Boolean = false;

    public function Shell() {
        super();
    }

    public function frame(w:Number, h:Number):String {
        widthPx = w;
        var area:Number = w * h;
        if (area <= 0) {
            ready = false;
            return "empty";
        }
        ready = true;
        return "area=" + area;
    }

    public function isReady():Boolean {
        return ready;
    }
}
}
"#;

/// Medium MXML fixture combining proven generator shapes: a Script
/// block with methods and an XML literal, states with
/// `includeIn`/`excludeFrom`, primitive and collection declarations,
/// and bound component properties.
pub const MXML_MEDIUM: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009"
               xmlns:s="library://ns.adobe.com/flex/spark"
               creationComplete="init()">
    <fx:Script><![CDATA[
        private var config:XML = <item label="hi"/>;
        private var clicks:int = 0;
        private function init():void { clicks++; }
        private function total():String { return "total " + clicks; }
    ]]></fx:Script>
    <s:states>
        <s:State name="normal"/>
        <s:State name="detail"/>
    </s:states>
    <fx:Declarations>
        <fx:int id="threshold">3</fx:int>
        <fx:Array id="users">
            <fx:String>ada</fx:String>
            <fx:String>bea</fx:String>
        </fx:Array>
        <fx:Object id="prefs">
            <fx:theme>dark</fx:theme>
            <fx:level>2</fx:level>
        </fx:Object>
        <fx:Vector type="String" id="tags" fixed="false">
            <fx:String>red</fx:String>
            <fx:String>blue</fx:String>
        </fx:Vector>
    </fx:Declarations>
    <s:TextInput id="nameInput" text="ada"/>
    <s:Button id="go" label="Go" includeIn="detail" click="init()"/>
    <s:Button id="back" label="Back" excludeFrom="normal"/>
    <s:Label id="echo" text="{nameInput.text}"/>
    <s:Label id="firstUser" text="{users[0]}"/>
    <s:Label id="status" text="{total()}"/>
    <s:Label id="cfgLabel" text="{config.@label}"/>
</s:Application>
"#;

/// Minimal valid `catalog.xml` for in-memory catalog-parse benches
/// (mirrors the shape proven in `flex-swc` unit fixtures).
pub const CATALOG_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<swc xmlns="http://www.adobe.com/flash/swccatalog/9">
  <versions>
    <swc version="1.2" />
    <flex version="4.16.1" build="20171115" minimumSupportedVersion="3.0.0" />
  </versions>
  <features>
    <feature-script-deps />
    <feature-files />
  </features>
  <components>
    <component className="mx.controls:Button" name="Button" uri="mx/controls/Button" />
  </components>
  <libraries>
    <library path="library.swf">
      <script name="mx/controls/Button" mod="1510700000000" signatureChecksum="42">
        <def id="mx.controls:Button" />
        <dep id="mx.core:UIComponent" type="i" />
        <dep id="flash.events:MouseEvent" type="s" />
      </script>
      <keep-as3-metadata>
        <metadata name="Bindable" />
      </keep-as3-metadata>
      <digests>
        <digest type="SHA-256" signed="false" value="abc123" />
      </digests>
    </library>
  </libraries>
  <files>
    <file path="docs/readme.txt" mod="1510700000000" />
  </files>
</swc>"#;

/// Binary SDK root: `$FLEX_HOME`, else the well-known local install.
#[must_use]
pub fn flex_home() -> PathBuf {
    std::env::var_os("FLEX_HOME").map_or_else(
        || PathBuf::from("/home/user/Applications/apache-flex-sdk-4.16.1-bin"),
        PathBuf::from,
    )
}

/// One library under `$FLEX_HOME/frameworks/libs/<name>`.
#[must_use]
pub fn framework_swc(name: &str) -> PathBuf {
    flex_home().join("frameworks").join("libs").join(name)
}

/// Default SWC for read benches (`framework.swc`).
#[must_use]
pub fn default_swc() -> PathBuf {
    framework_swc("framework.swc")
}

/// Source path inside the repo-local SDK source tree
/// (`apache-flex-sdk-4.16.1-src/<rel>`), used for optional file-based
/// bench inputs when the checkout is present.
#[must_use]
pub fn sdk_src(rel: &str) -> PathBuf {
    manifest_dir()
        .join("..")
        .join("..")
        .join("apache-flex-sdk-4.16.1-src")
        .join(rel)
}

/// Package dir at run time (`CARGO_MANIFEST_DIR` is set by cargo
/// test/nextest for the test binary; never bake it at compile time,
/// so reflink-copied target dirs reuse binaries without stale
/// checkout paths). Fallback for direct binary execution: nearest
/// cwd ancestor holding a `Cargo.toml`.
fn manifest_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return std::path::PathBuf::from(dir);
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    loop {
        if dir.join("Cargo.toml").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "CARGO_MANIFEST_DIR unset and no Cargo.toml above cwd; run via cargo test/nextest"
        );
    }
}
