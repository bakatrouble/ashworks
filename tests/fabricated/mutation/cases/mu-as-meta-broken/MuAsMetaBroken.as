package {
import flash.utils.getTimer;
/* block comment */
[Bindable(
public class MuAsMetaBroken {
    public namespace NS1;
    private var rx:RegExp = /fo+(bar)?/gi;
    private var doc:XML = <root><item id="1">text</item></root>;
    [Inspectable(defaultValue="x")]
    public var name:String = "caf\u00e9";
    public function MuAsMetaBroken() { super(); }
    public function go(input:String):XMLList {
        var out:XMLList = doc..item.(@id == "1");
        try { return out; } catch (e:Error) { trace(getTimer()); return null; }
        finally { trace("done"); }
        return null;
    }
}
}
