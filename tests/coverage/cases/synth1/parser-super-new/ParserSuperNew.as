package {
class SNBase {
    public function SNBase():void {}
    public var bp:int = 1;
}
public class ParserSuperNew extends SNBase {
    public function ParserSuperNew():void { super(); }
    public function m(dyn:Object, a:int, b:int):void {
        super;
    }
    public function m2():void {
        super(1, 2).bp;
        trace(v);
    }
    public function m3():void {
        var nb:* = new (SNBase)();
        var nc:* = new SNBase;
        trace(nb, nc);
    }
    public function m4(dyn:Object):void {
        var x:int = 1;
        lbl: var lx:int = 1;
        ++(x, a);
        delete (x, dyn.x);
        delete dyn.f();
        ++5;
        trace(lx);
    }
}
}
