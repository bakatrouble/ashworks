package {
public class CodegenValues {
    public var prop:int = 1;
    public function m(dyn:Object, arr:Array):void {
        var a:int = (prop = 5);
        var b:int = (arr[0] = 7);
        dyn.x = (dyn.y = 9);
        var c:* = (dyn["k"] = 3);
        var q:String = "urn:dyn";
        trace(dyn[q::x]);
        dyn[q::x] = 4;
        var e:int = ++prop;
        var f:int = prop++;
        var g:int = --arr[0];
        var h:int = arr[0]--;
        var closureVar:int = 1;
        var cl:Function = function():int { closureVar++; return ++closureVar; };
        trace(a, b, c, e, f, g, h, cl());
    }
}
}
