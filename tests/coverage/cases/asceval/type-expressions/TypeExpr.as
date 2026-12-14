package {
public class TypeExpr {
    public var v:Vector.<Vector.<int>>;
    public function run(o:Object):* {
        var t:* = Vector.<int>;
        var a:Boolean = o is Vector.<int>;
        var b:* = o as Vector.<String>;
        var c:Vector.<int> = new Vector.<int>(3, true);
        var d:* = new Vector.<int>([1, 2]).concat();
        v = new Vector.<Vector.<int>>();
        trace(t, a, b, c, d);
        return [a, b, c, d];
    }
}
}
