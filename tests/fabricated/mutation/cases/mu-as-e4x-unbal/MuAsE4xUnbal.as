package {
import flash.utils.getTimer;
/* block comment */
[Bindable]
public class MuAsE4xUnbal {
    public namespace NS1;
    private var rx:RegExp = /fo+(bar)?/gi;
    private var doc:XML = <root><item>text</a>;
    [Inspectable(defaultValue="x")]
    public var name:String = "caf\u00e9";
    public function MuAsE4xUnbal() { super(); }
    public function go(input:String):XMLList {
        var out:XMLList = doc..item.(@id == "1");
        try { return out; } catch (e:Error) { trace(getTimer()); return null; }
        finally { trace("done"); }
        return null;
    }
}
}
