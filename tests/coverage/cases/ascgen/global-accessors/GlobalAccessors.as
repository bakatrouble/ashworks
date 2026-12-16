package {
var _g:int = 1;
const GC:int = 7;
function get g():int { return _g; }
function set g(v:int):void { _g = v; }
public class GlobalAccessors {
    public function run():void {
        g = g + GC;
        var a:int = g;
        var b:int = _g;
        g++;
        trace(g, a, b, GC);
    }
}
}
