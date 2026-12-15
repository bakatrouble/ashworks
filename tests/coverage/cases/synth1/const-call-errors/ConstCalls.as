package {
public class ConstCalls {
    private function privateMethod():void {}
    public function makeObj():ConstCalls { return this; }
    public function m(other:ConstCalls):void {
        nosuchPlainFn();
        other.nosuchMethod();
        var i:int = 1;
        i();
        other.privateMethod();
    }
    public function casts():void {
        var s:String = String(5);
        var t:String = String();
        var dt:Date = Date();
        var nc:* = new NoCtorClass(1, 2);
        var iface:* = new MyIface();
        var inst:* = new this.makeObj();
        trace(s, t, dt, nc, iface, inst);
    }
    public function needArgs(x:int, y:String):void {}
    public function callNeed():void { needArgs(); }
}
}
