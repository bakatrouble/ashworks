package {
public class UnaryOps {
    public function ops(a:int):void {
        var r:int;
        r = -a;
        r = +a;
        r = ~a;
        r = a++;
        r = ++a;
        r = a--;
        r = --a;
        var bo:Boolean = !a;
        var t:String = typeof a;
        var v:* = void a;
        var o:Object = { x: 1 };
        var d:Boolean = delete o.x;
        trace(r, bo, t, v, d);
    }
}
}
